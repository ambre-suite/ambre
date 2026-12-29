use super::*;
use ambre_core::PublicKey;
use ambre_core::id::Snapshot;
use ambre_protocol::messages::{
    Ciphertext, CommitmentTag, DeltaAuthor, Nonce, Seq, Signature, Update,
};
use ambre_protocol::public_data::UpdatePublicData;
use rustis::commands::{GenericCommands, ListCommands};

async fn test_state(delta_max_bytes: u64) -> Option<Arc<AppState>> {
    let db = sqlx::postgres::PgPoolOptions::new()
        .connect_lazy("postgres://localhost/ambre")
        .ok()?;
    test_state_on(db, delta_max_bytes).await
}

/// As [`test_state`], on a database a test filled.
async fn test_state_on(db: sqlx::PgPool, delta_max_bytes: u64) -> Option<Arc<AppState>> {
    let redis = crate::test_helpers::connect_test_redis().await.ok()?;
    let s3 = aws_sdk_s3::Client::from_conf(aws_sdk_s3::Config::builder().build());
    let pubsub = crate::ws::PubSubHub::spawn(redis.clone());
    let config = crate::state::Config {
        delta_max_size: ambre_core::Count::<ambre_core::Octets>::new(delta_max_bytes),
        ..Default::default()
    };
    Some(Arc::new(AppState {
        db,
        redis,
        pubsub,
        s3,
        s3_bucket: crate::s3::StoreText::<crate::s3::BucketName>::new("test-bucket".to_owned()),
        config: Arc::new(config),
        jwt: Arc::new(crate::jwt::JwtKeys::from_seed(
            &crate::jwt::JwtSeed::from_array([7u8; 32]),
        )),
        oidc_clients: Arc::new(std::collections::HashMap::new()),
        push: crate::push::PushState::Off,
    }))
}

fn conn_with(session_key: FixedBytes<PublicKey>, doc_id: Id<Document>) -> WsConnectionState {
    let mut doc_subscriptions = HashSet::new();
    doc_subscriptions.insert(doc_id);
    WsConnectionState {
        user_id: Id::<User>::mint(),
        signing_pubkey: session_key,
        doc_subscriptions,
        // Seed the membership cache as freshly verified. These unit tests then
        // exercise their own concern (author-key binding / size cap) without
        // the `membership_still_valid` recheck reaching for a real Postgres.
        doc_access_verified_at: HashMap::from([(doc_id, Instant::now())]),
        // A writer role, so the size-cap / author-key tests exercise their own
        // concern rather than tripping the read-only gate.
        doc_write: HashMap::from([(doc_id, DocWrite::Allowed)]),
        last_replay_at: HashMap::new(),
        // A wide bucket so these tests exercise their own concern, not the
        // rate limit (which the loop enforces, covered by its own test).
        msg_bucket: TokenBucket::of(1000, 1000),
        clock_fences: ClockFences::default(),
        doc_channels: HashMap::new(),
        stored_counts: crate::storage_cap::StoredCounts::default(),
        push_device: None,
    }
}

fn update_with(pub_key: FixedBytes<PublicKey>, doc_id: Id<Document>, cipher_len: usize) -> Update {
    Update {
        ciphertext: ambre_core::Payload::<Ciphertext>::new(vec![0u8; cipher_len]),
        nonce: FixedBytes::<Nonce>::from_array([0u8; 24]),
        public_data: UpdatePublicData {
            document_id: doc_id,
            pub_key,
            key_id: FixedBytes::<ambre_core::KeyId>::from_array([0u8; 16]),
            snapshot_id: Id::<Snapshot>::from_bytes([0u8; 16]),
            clock: Seq::<DeltaAuthor>::new(1),
            log_head: ambre_protocol::LogHead::EMPTY,
            log_entry: None,
        },
        commitment_tag: FixedBytes::<CommitmentTag>::from_array([0u8; 32]),
        signature: FixedBytes::<Signature>::from_array([0u8; 64]),
    }
}

/// `SRV-183`, `SRV-185`: each refusal of the write path answers its code,
/// its document and the delta it refused, and carries nothing else to leak.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn each_write_refusal_names_its_delta_and_its_code() {
    let Some(state) = test_state(1024).await else {
        return;
    };
    let doc_id = Id::<Document>::mint();
    let session_key = FixedBytes::<PublicKey>::from_array([1u8; 32]);
    let mut empty = update_with(session_key, doc_id, 16);
    empty.ciphertext = ambre_core::Payload::<Ciphertext>::new(Vec::new());
    let cases = [
        (empty, RefusalCode::BadRequest),
        (
            update_with(FixedBytes::<PublicKey>::from_array([2u8; 32]), doc_id, 16),
            RefusalCode::Forbidden,
        ),
        (
            update_with(session_key, doc_id, 16),
            RefusalCode::InvalidSignature,
        ),
    ];
    for (fill, (mut update, expected)) in (1u8..).zip(cases) {
        update.signature = FixedBytes::<Signature>::from_array([fill; 64]);
        let mut conn = conn_with(session_key, doc_id);
        let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);
        handle_update(&state, &mut conn, update, &tx).await;
        let reply = rx.try_recv().expect("a refusal");
        let decoded = ambre_protocol::ws::decode_server_msg(&ambre_core::Payload::new(
            reply.expose_bytes().to_vec(),
        ))
        .unwrap();
        assert!(
            matches!(
                decoded,
                WsServerMsg::DeltaRefused { document_id, signature, code }
                    if document_id == doc_id && signature == FixedBytes::<Signature>::from_array([fill; 64]) && code == expected
            ),
            "expected {expected}, got {decoded:?}"
        );
        assert!(rx.try_recv().is_err(), "one answer per refusal");
    }
}

#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn oversized_delta_writes_no_pending() {
    let Some(state) = test_state(8).await else {
        return;
    };
    let doc_id = Id::<Document>::mint();
    let session_key = FixedBytes::<PublicKey>::from_array([1u8; 32]);
    let pending_key = format!("doc:{{{doc_id}}}:pending");
    let _ = state.redis.del([&pending_key]).await;

    let mut conn = conn_with(session_key, doc_id);
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);

    // 9 bytes > the 8-byte cap: rejected before any durable write.
    handle_update(&state, &mut conn, update_with(session_key, doc_id, 9), &tx).await;

    let pending_len: usize = state.redis.llen(&pending_key).await.unwrap();
    assert_eq!(
        pending_len, 0,
        "an oversized delta must not be pushed to the pending list"
    );
    // The client is told why (413), so it can move the blob to the media path.
    let reply = rx.try_recv().expect("a 413 error reply must be sent");
    let decoded = ambre_protocol::ws::decode_server_msg(&ambre_core::Payload::new(
        reply.expose_bytes().to_vec(),
    ))
    .unwrap();
    assert!(matches!(
        decoded,
        ambre_protocol::ws::WsServerMsg::DeltaRefused {
            code: RefusalCode::PayloadTooLarge,
            document_id: d,
            ..
        } if d == doc_id
    ));

    let _ = state.redis.del([&pending_key]).await;
}

/// A read-only (`viewer`) member must not be able to author a delta over the
/// WS write path. It is rejected with 403 before any durable write, so the
/// pending list stays empty. Without the role gate a viewer could push
/// sequenced, persisted, broadcast updates, despite REST write paths refusing
/// them. A viewer is a legitimately invited member holding the doc key and
/// its own signing key.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs a database; run with --features db"
)]
async fn viewer_role_delta_writes_no_pending(pool: sqlx::PgPool) {
    let (doc_id, viewer) = super::access_tests::shared_document(&pool).await;
    crate::db::update_document_member_role(&pool, &doc_id, &viewer, ambre_core::Role::Viewer, None)
        .await
        .expect("the role changes");
    let state = test_state_on(pool, 1024).await.expect("redis is up");
    let session_key = FixedBytes::<PublicKey>::from_array([1u8; 32]);
    let pending_key = format!("doc:{{{doc_id}}}:pending");
    let _ = state.redis.del([&pending_key]).await;

    // Fresh membership, but a read-only role: the write permission is cached
    // read-only, exactly as `handle_subscribe` would set it for a `viewer`.
    let mut conn = conn_with(session_key, doc_id);
    conn.user_id = viewer;
    conn.doc_write.insert(doc_id, DocWrite::ReadOnly);
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);

    handle_update(&state, &mut conn, update_with(session_key, doc_id, 16), &tx).await;

    let pending_len: usize = state.redis.llen(&pending_key).await.unwrap();
    assert_eq!(
        pending_len, 0,
        "a viewer's delta must not be pushed to the pending list"
    );
    let reply = rx.try_recv().expect("a 403 error reply must be sent");
    let decoded = ambre_protocol::ws::decode_server_msg(&ambre_core::Payload::new(
        reply.expose_bytes().to_vec(),
    ))
    .unwrap();
    assert!(matches!(
        decoded,
        ambre_protocol::ws::WsServerMsg::DeltaRefused {
            code: RefusalCode::Forbidden,
            ..
        }
    ));

    let _ = state.redis.del([&pending_key]).await;
}

/// F5 on an existing document: the client's downloaded snapshot already
/// covers every delta, so its post-open `RequestMissing{after_seq: covered}`
/// finds no newer rows in the durable index. The server must STILL answer
/// with an (empty) `MissingUpdates` -- the client gates its
/// hydration-complete signal (dismissing the loading overlay) on receiving
/// one. A silent return left the overlay spinning forever.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn empty_replay_still_sends_missing_updates(pool: sqlx::PgPool) {
    let Ok(redis) = crate::test_helpers::connect_test_redis().await else {
        return;
    };
    let pubsub = crate::ws::PubSubHub::spawn(redis.clone());
    let s3 = aws_sdk_s3::Client::from_conf(aws_sdk_s3::Config::builder().build());
    let state = Arc::new(AppState {
        db: pool,
        redis,
        pubsub,
        s3,
        s3_bucket: crate::s3::StoreText::<crate::s3::BucketName>::new("test-bucket".to_owned()),
        config: Arc::new(crate::state::Config::default()),
        jwt: Arc::new(crate::jwt::JwtKeys::from_seed(
            &crate::jwt::JwtSeed::from_array([7u8; 32]),
        )),
        oidc_clients: Arc::new(std::collections::HashMap::new()),
        push: crate::push::PushState::Off,
    });
    let doc_id = Id::<Document>::mint();
    let session_key = FixedBytes::<PublicKey>::from_array([1u8; 32]);

    // A fresh doc_id with no rows in the durable index: the very first page
    // of the replay is empty.
    let mut conn = conn_with(session_key, doc_id);
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);

    handle_request_missing(
        &state,
        &mut conn,
        doc_id,
        ambre_protocol::messages::Seq::<ambre_protocol::messages::Relay>::new(0),
        &tx,
    )
    .await;

    let reply = rx
        .try_recv()
        .expect("an empty replay must still send a MissingUpdates to release the client");
    let decoded = ambre_protocol::ws::decode_server_msg(&ambre_core::Payload::new(
        reply.expose_bytes().to_vec(),
    ))
    .unwrap();
    match decoded {
        ambre_protocol::ws::WsServerMsg::MissingUpdates { updates, .. } => {
            assert!(updates.is_empty(), "no deltas to replay for a fresh doc");
        }
        other => panic!("expected an empty MissingUpdates, got {other:?}"),
    }
}
