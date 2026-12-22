use super::*;
use crate::test_helpers::{
    S3Stub, create_test_document, create_test_user, offline_s3, test_app_state, with_s3,
};
use ambre_core::PublicKey;
use ambre_core::id::Snapshot;
use ambre_protocol::messages::{
    Ciphertext, CommitmentTag, DeltaAuthor, Nonce, Seq, Signature, Update,
};
use ambre_protocol::public_data::UpdatePublicData;
use rustis::commands::{GenericCommands, ListCommands};

/// A writer of a fresh document, over a state whose object store is `stub`.
pub(super) async fn writer(
    pool: sqlx::PgPool,
    stub: &S3Stub,
    key: &ed25519_dalek::SigningKey,
) -> (Arc<AppState>, WsConnectionState, Id<Document>) {
    let state = with_s3(
        &*test_app_state(pool.clone()).await,
        offline_s3(Some(&stub.endpoint)),
    );
    let owner = create_test_user(&pool, "writer@ambre.app").await;
    let doc_id = create_test_document(&pool, owner, "prose").await;
    let conn = WsConnectionState {
        user_id: owner,
        signing_pubkey: FixedBytes::<PublicKey>::from_array(key.verifying_key().to_bytes()),
        doc_subscriptions: HashSet::from([doc_id]),
        doc_access_verified_at: HashMap::from([(doc_id, Instant::now())]),
        doc_write: HashMap::from([(doc_id, DocWrite::Allowed)]),
        last_replay_at: HashMap::new(),
        msg_bucket: TokenBucket::of(1000, 1000),
        clock_fences: ClockFences::default(),
        doc_channels: HashMap::new(),
        stored_counts: crate::storage_cap::StoredCounts::default(),
        push_device: None,
    };
    (state, conn, doc_id)
}

/// Delta `clock` of `doc_id`, `len` bytes of ciphertext, signed by `key`.
pub(super) fn signed_update(
    key: &ed25519_dalek::SigningKey,
    doc_id: Id<Document>,
    clock: u64,
    len: usize,
) -> Update {
    use ed25519_dalek::Signer;
    let public_data = UpdatePublicData {
        document_id: doc_id,
        pub_key: FixedBytes::<PublicKey>::from_array(key.verifying_key().to_bytes()),
        key_id: FixedBytes::<ambre_core::KeyId>::from_array([0u8; 16]),
        snapshot_id: Id::<Snapshot>::from_bytes([0u8; 16]),
        clock: Seq::<DeltaAuthor>::new(clock),
        log_head: ambre_protocol::LogHead::EMPTY,
        log_entry: None,
    };
    let ciphertext = vec![u8::try_from(clock % 256).unwrap(); len];
    let nonce = FixedBytes::<Nonce>::from_array([5u8; 24]);
    let commitment_tag = FixedBytes::<CommitmentTag>::from_array([6u8; 32]);
    let mut signed = Vec::new();
    push_framed(&mut signed, nonce.as_slice());
    push_framed(&mut signed, &ciphertext);
    push_framed(&mut signed, &postcard::to_allocvec(&public_data).unwrap());
    push_framed(&mut signed, commitment_tag.as_slice());
    Update {
        ciphertext: ambre_core::Payload::<Ciphertext>::new(ciphertext),
        nonce,
        public_data,
        commitment_tag,
        signature: FixedBytes::<Signature>::from_array(key.sign(&signed).to_bytes()),
    }
}

/// The frames a full replay of `doc_id` sends, as they leave the relay.
pub(super) async fn replay(
    state: &Arc<AppState>,
    conn: &mut WsConnectionState,
    doc_id: Id<Document>,
) -> Vec<Vec<u8>> {
    conn.last_replay_at.clear();
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);
    handle_request_missing(
        state,
        conn,
        doc_id,
        ambre_protocol::messages::Seq::<ambre_protocol::messages::Relay>::new(0),
        &tx,
    )
    .await;
    std::iter::from_fn(|| rx.try_recv().ok())
        .map(|frame| frame.expose_bytes().to_vec())
        .collect()
}

/// `SRV-148`, `SRV-149`: a small delta is stored in its index row and takes
/// no other path. A delta past the inline size keeps an object of its own,
/// which its row names, and takes no pending entry.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_small_delta_lives_in_its_row_and_a_large_one_in_its_own_object(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[41u8; 32]);
    let (state, mut conn, doc_id) = writer(pool, &stub, &key).await;
    let (tx, _rx) = mpsc::channel::<StoredPayload>(8);
    let pending_key = format!("doc:{{{doc_id}}}:pending");

    handle_update(&state, &mut conn, signed_update(&key, doc_id, 1, 16), &tx).await;
    let rows = db::get_updates_after(
        &state.db,
        &doc_id,
        ambre_core::Seq::<ambre_core::Relay>::new(0),
        ambre_core::Bounded::<crate::db::QueryLimit>::of::<10>(),
    )
    .await
    .unwrap();
    assert!(matches!(rows.as_slice(), [r] if r.wire.is_some() && r.s3_key.is_none()));
    let pending: usize = state.redis.llen(pending_key.as_str()).await.unwrap();
    assert_eq!(pending, 0, "an inline delta takes no pending entry");

    let large = crate::hot_tail::INLINE_DELTA_MAX_SIZE
        .saturating_len()
        .to_usize()
        + 1024;
    handle_update(
        &state,
        &mut conn,
        signed_update(&key, doc_id, 2, large),
        &tx,
    )
    .await;
    let rows = db::get_updates_after(
        &state.db,
        &doc_id,
        ambre_core::Seq::<ambre_core::Relay>::new(1),
        ambre_core::Bounded::<crate::db::QueryLimit>::of::<10>(),
    )
    .await
    .unwrap();
    let named = match rows.as_slice() {
        [r] if r.wire.is_none() => r.s3_key.clone(),
        other => panic!(
            "expected one row naming an object, got {} rows",
            other.len()
        ),
    };
    let named = named.expect("the row names its object");
    assert!(stub.object(named.as_str()).is_some(), "the object exists");
    let pending: usize = state.redis.llen(pending_key.as_str()).await.unwrap();
    assert_eq!(pending, 0, "a large delta takes no pending entry");
}

/// `SRV-037`, `SRV-169`: two sessions of one key race for clock 1. The
/// loser hears a refusal naming its delta. Its clock-2 delta, sent behind
/// it, fits the clock the winner left and is still dropped. After the
/// answer, the delta sealed again at clock 2 lands.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_delta_behind_a_refused_clock_waits_for_the_answer(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[43u8; 32]);
    let (state, mut first, doc_id) = writer(pool, &stub, &key).await;
    let mut second = WsConnectionState {
        user_id: first.user_id,
        signing_pubkey: first.signing_pubkey,
        doc_subscriptions: HashSet::from([doc_id]),
        doc_access_verified_at: HashMap::from([(doc_id, Instant::now())]),
        doc_write: HashMap::from([(doc_id, DocWrite::Allowed)]),
        last_replay_at: HashMap::new(),
        msg_bucket: TokenBucket::of(1000, 1000),
        clock_fences: ClockFences::default(),
        doc_channels: HashMap::new(),
        stored_counts: crate::storage_cap::StoredCounts::default(),
        push_device: None,
    };
    let (tx, _rx) = mpsc::channel::<StoredPayload>(8);
    let (second_tx, mut second_rx) = mpsc::channel::<StoredPayload>(8);
    let stored = |state: Arc<AppState>| async move {
        db::get_updates_after(
            &state.db,
            &doc_id,
            ambre_core::Seq::<ambre_core::Relay>::new(0),
            ambre_core::Bounded::<crate::db::QueryLimit>::of::<10>(),
        )
        .await
        .unwrap()
        .len()
    };

    handle_update(&state, &mut first, signed_update(&key, doc_id, 1, 16), &tx).await;
    let lost = signed_update(&key, doc_id, 1, 20);
    let lost_signature = lost.signature;
    handle_update(&state, &mut second, lost, &second_tx).await;
    let refusal = ambre_protocol::ws::decode_server_msg(&ambre_core::Payload::new(
        second_rx.try_recv().unwrap().expose_bytes().to_vec(),
    ))
    .unwrap();
    let WsServerMsg::ClockRefused {
        clock,
        expected,
        signature,
        ..
    } = refusal
    else {
        panic!("expected a clock refusal, got {refusal:?}");
    };
    assert_eq!((clock.get(), expected.get()), (1, 2));
    assert_eq!(signature, lost_signature);

    let behind = signed_update(&key, doc_id, 2, 20);
    handle_update(&state, &mut second, behind, &second_tx).await;
    assert!(
        second_rx.try_recv().is_err(),
        "a fenced delta is dropped unanswered"
    );
    assert_eq!(stored(state.clone()).await, 1, "clock 2 is still free");

    second.clock_fences.answer(doc_id, &lost_signature);
    let again = signed_update(&key, doc_id, 2, 24);
    handle_update(&state, &mut second, again, &second_tx).await;
    assert_eq!(stored(state.clone()).await, 2, "the answer lifts the fence");
    let pending_key = format!("doc:{{{doc_id}}}:pending");
    let _: usize = state.redis.del(pending_key).await.unwrap();
}

/// `SRV-153`, `SRV-155`: a replay across a move sends the same frames as
/// before it, and reads the batch object once.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_replay_reads_the_rows_and_each_batch_once(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[42u8; 32]);
    let (state, mut conn, doc_id) = writer(pool, &stub, &key).await;
    let (tx, _rx) = mpsc::channel::<StoredPayload>(8);
    for clock in 1..=6 {
        handle_update(
            &state,
            &mut conn,
            signed_update(&key, doc_id, clock, 16),
            &tx,
        )
        .await;
    }
    let before = replay(&state, &mut conn, doc_id).await;
    assert_eq!(before.len(), 1, "one page");

    assert_eq!(
        crate::hot_tail::move_to_batch(&state, &doc_id, Some(ambre_core::Count::new(2)))
            .await
            .unwrap()
            .get(),
        4
    );
    let batch = crate::hot_tail::batch_key(
        &state.config.s3_env_prefix,
        &doc_id,
        ambre_core::Seq::<ambre_core::Relay>::new(1),
        ambre_core::Seq::<ambre_core::Relay>::new(4),
    );
    assert_eq!(replay(&state, &mut conn, doc_id).await, before);
    assert_eq!(
        stub.gets(batch.as_str()),
        1,
        "the batch is read once for its four deltas"
    );
}

/// `SRV-380`: a delta the cap refuses is named on the socket by the code
/// of the cap, and takes no number and no row. The delta before it was
/// counted by the length of its stored envelope (`SRV-383`).
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_delta_past_the_cap_is_refused_on_the_socket_by_its_code(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[43u8; 32]);
    let (mut state, mut conn, doc_id) = writer(pool, &stub, &key).await;
    let config = crate::state::Config {
        storage_cap: crate::storage_cap::StorageCap::Bytes(
            ambre_core::Count::<ambre_core::Octets>::new(400),
        ),
        ..(*state.config).clone()
    };
    Arc::get_mut(&mut state).expect("one owner").config = Arc::new(config);
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);

    handle_update(&state, &mut conn, signed_update(&key, doc_id, 1, 16), &tx).await;
    let stored = db::stored_bytes_of_owner(&state.db, &doc_id).await.unwrap();
    assert!(!stored.is_zero(), "the stored envelope counts");

    let past = signed_update(&key, doc_id, 2, 400);
    let signature = past.signature;
    while rx.try_recv().is_ok() {}
    handle_update(&state, &mut conn, past, &tx).await;
    let answers: Vec<WsServerMsg> = std::iter::from_fn(|| rx.try_recv().ok())
        .map(|wire| {
            ambre_protocol::ws::decode_server_msg(&ambre_core::Payload::new(
                wire.expose_bytes().to_vec(),
            ))
            .unwrap()
        })
        .collect();
    assert!(
        matches!(
            answers.as_slice(),
            [WsServerMsg::DeltaRefused { code: RefusalCode::StorageFull, signature: s, .. }]
                if *s == signature
        ),
        "{answers:?}"
    );
    let rows = db::get_updates_after(
        &state.db,
        &doc_id,
        ambre_core::Seq::<ambre_core::Relay>::new(0),
        ambre_core::Bounded::<crate::db::QueryLimit>::of::<10>(),
    )
    .await
    .unwrap();
    assert_eq!(rows.len(), 1, "the refused delta takes no row");
    assert_eq!(
        db::stored_bytes_of_owner(&state.db, &doc_id).await.unwrap(),
        stored
    );
}
