use super::*;
use crate::test_helpers::test_app_state;
use ambre_core::PublicKey;
use ambre_core::id::Snapshot;
use ambre_protocol::messages::{
    Ciphertext, CommitmentTag, DeltaAuthor, Nonce, Seq, Signature, Update,
};
use ambre_protocol::public_data::UpdatePublicData;
use rustis::commands::{GenericCommands, ListCommands};

fn uuid_of<E: ambre_core::id::Entity<Repr = ambre_core::Uuid>>(id: Id<E>) -> uuid::Uuid {
    uuid::Uuid::from_bytes(*id.uuid().as_bytes())
}

fn conn_of(user_id: Id<User>, session_key: FixedBytes<PublicKey>) -> WsConnectionState {
    WsConnectionState {
        user_id,
        signing_pubkey: session_key,
        doc_subscriptions: HashSet::new(),
        doc_access_verified_at: HashMap::new(),
        doc_write: HashMap::new(),
        last_replay_at: HashMap::new(),
        msg_bucket: TokenBucket::of(1000, 1000),
        clock_fences: ClockFences::default(),
        doc_channels: HashMap::new(),
        stored_counts: crate::storage_cap::StoredCounts::default(),
        push_device: None,
    }
}

/// A channel of `owner` with its `meta` and one segment, and `member`
/// granted `role` on `meta`. Returns the segment.
async fn segment_of_channel(
    pool: &sqlx::PgPool,
    owner: Id<User>,
    member: Option<(Id<User>, ambre_core::Role)>,
) -> Id<Document> {
    let channel = Id::<Channel>::mint();
    sqlx::query("INSERT INTO channels (id) VALUES ($1)")
        .bind(uuid_of(channel))
        .execute(pool)
        .await
        .expect("channel");
    let meta = crate::test_helpers::create_test_document(pool, owner, "murmure").await;
    let segment = crate::test_helpers::create_test_document(pool, owner, "murmure").await;
    for (document, kind, segment_state) in [
        (meta, ambre_core::ChannelDocumentKind::Meta, None),
        (
            segment,
            ambre_core::ChannelDocumentKind::Segment,
            Some("active"),
        ),
    ] {
        sqlx::query(
            "INSERT INTO channel_documents (document_id, channel_id, kind, state) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(uuid_of(document))
        .bind(uuid_of(channel))
        .bind(kind.as_str())
        .bind(segment_state)
        .execute(pool)
        .await
        .expect("group");
    }
    if let Some((member, role)) = member {
        db::add_document_member(
            pool,
            &meta,
            &db::NewMember {
                user_id: &member,
                role,
                doc_key_enc: &ambre_core::Encoded::new([6u8; 32].to_vec()),
                invited_by: &owner,
            },
            &[],
        )
        .await
        .expect("member");
    }
    segment
}

fn update_on(pub_key: FixedBytes<PublicKey>, doc_id: Id<Document>) -> Update {
    Update {
        ciphertext: ambre_core::Payload::<Ciphertext>::new(vec![0u8; 16]),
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

/// The code of a refusal, of a wire message or of a delta.
fn error_code(frame: &StoredPayload) -> Option<RefusalCode> {
    match ambre_protocol::ws::decode_server_msg(&ambre_core::Payload::new(
        frame.expose_bytes().to_vec(),
    ))
    .ok()?
    {
        WsServerMsg::Error { code, .. } | WsServerMsg::DeltaRefused { code, .. } => Some(code),
        _ => None,
    }
}

/// `SRV-047`: a caller who is no member of the channel is refused a
/// subscription to its segment, and holds none.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_segment_refuses_a_caller_outside_its_channel(pool: sqlx::PgPool) {
    let owner = crate::test_helpers::create_test_user(&pool, "owner@test.dev").await;
    let eve = crate::test_helpers::create_test_user(&pool, "eve@test.dev").await;
    let segment = segment_of_channel(&pool, owner, None).await;
    let state = test_app_state(pool).await;
    let mut conn = conn_of(eve, FixedBytes::<PublicKey>::from_array([2u8; 32]));
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);

    handle_subscribe(&state, &mut conn, segment, &tx).await;

    assert_eq!(
        error_code(&rx.try_recv().expect("a reply")),
        Some(RefusalCode::Forbidden)
    );
    assert!(!conn.doc_subscriptions.contains(&segment));
}

/// `SRV-047`: a member of the channel subscribes to its segment through
/// the member row of `meta`, with the write capability of that row.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_member_of_the_channel_subscribes_to_its_segment(pool: sqlx::PgPool) {
    let owner = crate::test_helpers::create_test_user(&pool, "owner@test.dev").await;
    let bob = crate::test_helpers::create_test_user(&pool, "bob@test.dev").await;
    let segment = segment_of_channel(&pool, owner, Some((bob, ambre_core::Role::Editor))).await;
    let state = test_app_state(pool).await;
    let mut conn = conn_of(bob, FixedBytes::<PublicKey>::from_array([3u8; 32]));
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);

    handle_subscribe(&state, &mut conn, segment, &tx).await;

    let reply = rx.try_recv().expect("a reply");
    let ack = ambre_protocol::ws::decode_server_msg(&ambre_core::Payload::new(
        reply.expose_bytes().to_vec(),
    ));
    assert!(matches!(ack, Ok(WsServerMsg::Subscribed { document_id }) if document_id == segment));
    assert_eq!(conn.doc_write.get(&segment), Some(&DocWrite::Allowed));
}

/// `SRV-048`: a wire message on a segment passes the write gate of any document.
/// A viewer of the channel is refused a delta before any durable write.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_viewer_of_the_channel_writes_no_delta_on_its_segment(pool: sqlx::PgPool) {
    let owner = crate::test_helpers::create_test_user(&pool, "owner@test.dev").await;
    let bob = crate::test_helpers::create_test_user(&pool, "bob@test.dev").await;
    let segment = segment_of_channel(&pool, owner, Some((bob, ambre_core::Role::Viewer))).await;
    let state = test_app_state(pool).await;
    let session_key = FixedBytes::<PublicKey>::from_array([4u8; 32]);
    let mut conn = conn_of(bob, session_key);
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);
    handle_subscribe(&state, &mut conn, segment, &tx).await;
    let _ = rx.try_recv();
    let pending_key = format!("doc:{{{segment}}}:pending");

    handle_update(&state, &mut conn, update_on(session_key, segment), &tx).await;

    assert_eq!(
        error_code(&rx.try_recv().expect("a reply")),
        Some(RefusalCode::Forbidden)
    );
    let pending: usize = state.redis.llen(&pending_key).await.expect("llen");
    assert_eq!(pending, 0, "a viewer's delta must not be pushed");
    let _ = state.redis.del([&pending_key]).await;
}

/// `SRV-161`, `SRV-162`: a delta on a thread document publishes one
/// signal on the topic of its channel. The signal is the thread's
/// identifier and nothing else. A delta on a segment publishes none.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_delta_on_a_thread_signals_its_channel_and_names_it_alone(pool: sqlx::PgPool) {
    use futures_util::StreamExt;
    use rustis::commands::PubSubCommands;
    let owner = crate::test_helpers::create_test_user(&pool, "owner@test.dev").await;
    let segment = segment_of_channel(&pool, owner, None).await;
    let channel = db::channel_of_document(&pool, &segment)
        .await
        .expect("read")
        .expect("a channel");
    let thread = crate::test_helpers::create_test_document(&pool, owner, "murmure").await;
    db::register_thread(
        &pool,
        &channel,
        Id::<ambre_core::id::Message>::mint(),
        thread,
    )
    .await
    .expect("registered");
    let state = test_app_state(pool).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[61u8; 32]);
    let mut conn = conn_of(
        owner,
        FixedBytes::<PublicKey>::from_array(key.verifying_key().to_bytes()),
    );
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(16);
    for document in [thread, segment] {
        handle_subscribe(&state, &mut conn, document, &tx).await;
    }
    while rx.try_recv().is_ok() {}
    // A connection of its own: a subscriber sharing the relay's client
    // would desynchronise its replies (see `PubSubHub`).
    let subscriber = crate::test_helpers::connect_test_redis()
        .await
        .expect("redis");
    let mut stream = subscriber
        .ssubscribe(format!("channel:{{{channel}}}"))
        .await
        .expect("a subscription");
    let wait = std::time::Duration::from_millis(500);

    let update = super::hot_tail_tests::signed_update(&key, thread, 1, 16);
    handle_update(&state, &mut conn, update, &tx).await;

    let msg = tokio::time::timeout(wait, stream.next())
        .await
        .expect("a signal")
        .expect("an open stream")
        .expect("a message");
    let alone = ambre_protocol::ws::encode_server_msg(&WsServerMsg::ThreadActivity {
        document_id: thread,
    });
    assert_eq!(msg.payload(), alone.as_bytes());

    let update = super::hot_tail_tests::signed_update(&key, segment, 1, 16);
    handle_update(&state, &mut conn, update, &tx).await;
    assert!(
        tokio::time::timeout(wait, stream.next()).await.is_err(),
        "a segment delta signals nothing"
    );
    for document in [thread, segment] {
        let _: Result<usize, _> = state
            .redis
            .del(crate::redis_keys::DocumentStateKeys::of(&document).texts())
            .await;
    }
}
