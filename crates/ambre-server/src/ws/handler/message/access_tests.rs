use super::*;
use crate::test_helpers::{create_test_document, create_test_user};
use ambre_core::PublicKey;
use ambre_core::id::Snapshot;
use ambre_protocol::messages::{
    Ciphertext, CommitmentTag, DeltaAuthor, Nonce, Seq, Signature, Update,
};
use ambre_protocol::public_data::UpdatePublicData;
use ambre_protocol::ws::{WsServerMsg, decode_server_msg};
use rustis::commands::{GenericCommands, HashCommands, ListCommands};

async fn state_on(pool: sqlx::PgPool) -> Arc<AppState> {
    let redis = crate::test_helpers::connect_test_redis()
        .await
        .expect("need Redis for tests");
    let pubsub = crate::ws::PubSubHub::spawn(redis.clone());
    Arc::new(AppState {
        db: pool,
        redis,
        pubsub,
        s3: aws_sdk_s3::Client::from_conf(aws_sdk_s3::Config::builder().build()),
        s3_bucket: crate::s3::StoreText::<crate::s3::BucketName>::new("test-bucket".to_owned()),
        config: Arc::new(crate::state::Config::default()),
        jwt: Arc::new(crate::jwt::JwtKeys::from_seed(
            &crate::jwt::JwtSeed::from_array([7u8; 32]),
        )),
        oidc_clients: Arc::new(HashMap::new()),
        push: crate::push::PushState::Off,
    })
}

/// A connection of `user_id`, subscribed to `doc_id` as a writer, whose
/// membership was verified `age` ago.
fn conn_of(
    user_id: Id<User>,
    key: FixedBytes<PublicKey>,
    doc_id: Id<Document>,
    age: Duration,
) -> WsConnectionState {
    let verified = Instant::now()
        .checked_sub(age)
        .expect("a monotonic clock past the age");
    WsConnectionState {
        user_id,
        signing_pubkey: key,
        doc_subscriptions: HashSet::from([doc_id]),
        doc_access_verified_at: HashMap::from([(doc_id, verified)]),
        doc_write: HashMap::from([(doc_id, DocWrite::Allowed)]),
        last_replay_at: HashMap::new(),
        msg_bucket: TokenBucket::of(1000, 1000),
        clock_fences: ClockFences::default(),
        doc_channels: HashMap::new(),
        stored_counts: crate::storage_cap::StoredCounts::default(),
        push_device: None,
    }
}

fn update_for(pub_key: FixedBytes<PublicKey>, doc_id: Id<Document>) -> Update {
    Update {
        ciphertext: ambre_core::Payload::<Ciphertext>::new(vec![1, 2, 3]),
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

fn replies(rx: &mut mpsc::Receiver<StoredPayload>) -> Vec<WsServerMsg> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .map(|wire| {
            decode_server_msg(&ambre_core::Payload::new(wire.expose_bytes().to_vec())).unwrap()
        })
        .collect()
}

/// A document with its owner and one editor, the editor's id returned.
pub(super) async fn shared_document(pool: &sqlx::PgPool) -> (Id<Document>, Id<User>) {
    let owner = create_test_user(pool, "owner@ambre.app").await;
    let editor = create_test_user(pool, "editor@ambre.app").await;
    let doc_id = create_test_document(pool, owner, "toile").await;
    db::add_document_member(
        pool,
        &doc_id,
        &db::NewMember {
            user_id: &editor,
            role: ambre_core::Role::Editor,
            doc_key_enc: &ambre_core::Encoded::new([5u8; 32].to_vec()),
            invited_by: &owner,
        },
        &[],
    )
    .await
    .unwrap();
    (doc_id, editor)
}

/// `SRV-042`: a frame for a document this connection never subscribed to is
/// refused before any store is read or written, on all three paths.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_frame_for_an_unsubscribed_document_is_refused(pool: sqlx::PgPool) {
    let state = state_on(pool.clone()).await;
    let (doc_id, editor) = shared_document(&pool).await;
    let signing_key = ed25519_dalek::SigningKey::from_bytes(&[31u8; 32]);
    let key = FixedBytes::<PublicKey>::from_array(signing_key.verifying_key().to_bytes());
    let mut conn = conn_of(editor, key, doc_id, Duration::ZERO);
    conn.doc_subscriptions.clear();
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);

    handle_update(&state, &mut conn, update_for(key, doc_id), &tx).await;
    assert!(matches!(
        replies(&mut rx).as_slice(),
        [WsServerMsg::DeltaRefused {
            code: RefusalCode::Forbidden,
            ..
        }]
    ));
    let eph = super::ephemeral_binding_tests::signed_ephemeral(&signing_key, &key, doc_id, vec![1]);
    handle_ephemeral(&state, &mut conn, eph).await;
    handle_request_missing(
        &state,
        &mut conn,
        doc_id,
        ambre_protocol::messages::Seq::<ambre_protocol::messages::Relay>::new(0),
        &tx,
    )
    .await;
    assert!(replies(&mut rx).is_empty(), "a replay for it sends nothing");

    let presence: HashMap<String, String> = state
        .redis
        .hgetall(format!("doc:{{{doc_id}}}:presence"))
        .await
        .unwrap();
    let pending: usize = state
        .redis
        .llen(format!("doc:{{{doc_id}}}:pending"))
        .await
        .unwrap();
    assert!(presence.is_empty() && pending == 0);
}

/// `SRV-043`: a member removed while connected is served until the cached
/// check ages past the thirty-second mark, and refused on the next frame.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_member_removed_mid_session_is_no_longer_served(pool: sqlx::PgPool) {
    assert!(MEMBERSHIP_RECHECK_TTL <= Duration::from_secs(30));
    let state = state_on(pool.clone()).await;
    let (doc_id, editor) = shared_document(&pool).await;
    let key = FixedBytes::<PublicKey>::from_array([32u8; 32]);
    db::remove_document_member(
        &pool,
        &doc_id,
        &editor,
        &db::RemovalEntries::default(),
        ambre_core::Instant::<ambre_core::UnixSec>::new(0),
    )
    .await
    .unwrap();
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);

    let mut conn = conn_of(editor, key, doc_id, MEMBERSHIP_RECHECK_TTL);
    handle_update(&state, &mut conn, update_for(key, doc_id), &tx).await;
    match replies(&mut rx).as_slice() {
        [
            WsServerMsg::DeltaRefused {
                code: RefusalCode::Forbidden,
                document_id: d,
                ..
            },
        ] => {
            assert_eq!(*d, doc_id);
        }
        other => panic!("expected a revocation, got {other:?}"),
    }
    assert!(
        !conn.doc_subscriptions.contains(&doc_id),
        "the subscription is dropped"
    );
    let pending: usize = state
        .redis
        .llen(format!("doc:{{{doc_id}}}:pending"))
        .await
        .unwrap();
    assert_eq!(pending, 0);
}

/// `SRV-043`, audit `N9`: a member removed while connected, who sends nothing,
/// stops receiving the broadcasts of the document once the sweep runs. A member
/// who stays keeps its route.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_silent_member_removed_stops_receiving_the_broadcast(pool: sqlx::PgPool) {
    let state = state_on(pool.clone()).await;
    let (doc_id, editor) = shared_document(&pool).await;
    let key = FixedBytes::<PublicKey>::from_array([34u8; 32]);
    let mut conn = conn_of(editor, key, doc_id, Duration::ZERO);
    let connection = ConnectionId::new();
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);
    state
        .pubsub
        .subscribe(Topic::document(&doc_id), connection.clone(), tx)
        .await
        .expect("the hub routes the topic");
    let broadcast = || async {
        redis_ops::doc_broadcast(&state.redis, &doc_id, &StoredPayload::new(b"f".to_vec()))
            .await
            .expect("publish");
    };

    sweep_revoked(&state, &mut conn, &connection).await;
    broadcast().await;
    assert!(
        tokio::time::timeout(Duration::from_millis(500), rx.recv())
            .await
            .ok()
            .flatten()
            .is_some(),
        "a member keeps the broadcast"
    );

    db::remove_document_member(
        &pool,
        &doc_id,
        &editor,
        &db::RemovalEntries::default(),
        ambre_core::Instant::<ambre_core::UnixSec>::new(0),
    )
    .await
    .unwrap();
    sweep_revoked(&state, &mut conn, &connection).await;
    assert!(!conn.doc_subscriptions.contains(&doc_id));
    broadcast().await;
    assert!(
        tokio::time::timeout(Duration::from_millis(500), rx.recv())
            .await
            .ok()
            .flatten()
            .is_none(),
        "a removed member still hears the document"
    );
}

/// `SRV-454`: a document put in the trash leaves the socket that watched it,
/// though its member sends nothing. A subscription then reads the code of the
/// trash, and a stranger still reads the refusal of an absent document.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_document_in_the_trash_leaves_every_socket(pool: sqlx::PgPool) {
    let state = state_on(pool.clone()).await;
    let (doc_id, editor) = shared_document(&pool).await;
    let key = FixedBytes::<PublicKey>::from_array([36u8; 32]);
    let mut conn = conn_of(editor, key, doc_id, Duration::ZERO);
    db::trash_document(&pool, &doc_id, None).await.unwrap();

    sweep_revoked(&state, &mut conn, &ConnectionId::new()).await;

    assert!(!conn.doc_subscriptions.contains(&doc_id));
    let stranger = crate::test_helpers::create_test_user(&pool, "stranger@ambre.app").await;
    for (who, expected) in [
        (editor, RefusalCode::InTrash),
        (stranger, RefusalCode::Forbidden),
    ] {
        let refused = crate::ws::handler::access::verify_document_access(&pool, doc_id, who)
            .await
            .expect_err("no access");
        assert!(matches!(
            subscribe_refusal(doc_id, &refused),
            WsServerMsg::Error { code, .. } if code == expected
        ));
    }
}

/// `SRV-301`, audit `P39`: a removed member whose own frame is refused
/// loses the hub route with the subscription. It hears no later
/// broadcast, though the sweep never sees the document again.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_refused_frame_drops_the_route_with_the_subscription(pool: sqlx::PgPool) {
    let state = state_on(pool.clone()).await;
    let (doc_id, editor) = shared_document(&pool).await;
    let key = FixedBytes::<PublicKey>::from_array([35u8; 32]);
    let mut conn = conn_of(editor, key, doc_id, MEMBERSHIP_RECHECK_TTL);
    let connection = ConnectionId::new();
    let (route, mut heard) = mpsc::channel::<StoredPayload>(8);
    state
        .pubsub
        .subscribe(Topic::document(&doc_id), connection.clone(), route)
        .await
        .expect("the hub routes the topic");
    db::remove_document_member(
        &pool,
        &doc_id,
        &editor,
        &db::RemovalEntries::default(),
        ambre_core::Instant::<ambre_core::UnixSec>::new(0),
    )
    .await
    .unwrap();

    let (tx, _rx) = mpsc::channel::<StoredPayload>(8);
    handle_update(&state, &mut conn, update_for(key, doc_id), &tx).await;
    assert!(!conn.doc_subscriptions.contains(&doc_id));
    drop_lost_routes(&state, &mut conn, doc_id, &connection).await;
    sweep_revoked(&state, &mut conn, &connection).await;
    redis_ops::doc_broadcast(&state.redis, &doc_id, &StoredPayload::new(b"f".to_vec()))
        .await
        .expect("publish");
    assert!(
        tokio::time::timeout(Duration::from_millis(500), heard.recv())
            .await
            .ok()
            .flatten()
            .is_none(),
        "a removed member still hears the document"
    );
}

/// `SRV-085`: a replay asked after the membership was removed is refused
/// and answered with nothing, not even an empty page.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_replay_after_a_removal_is_answered_with_nothing(pool: sqlx::PgPool) {
    let state = state_on(pool.clone()).await;
    let (doc_id, editor) = shared_document(&pool).await;
    let key = FixedBytes::<PublicKey>::from_array([33u8; 32]);
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);

    let mut kept = conn_of(editor, key, doc_id, MEMBERSHIP_RECHECK_TTL);
    handle_request_missing(
        &state,
        &mut kept,
        doc_id,
        ambre_protocol::messages::Seq::<ambre_protocol::messages::Relay>::new(0),
        &tx,
    )
    .await;
    assert!(
        matches!(
            replies(&mut rx).as_slice(),
            [WsServerMsg::MissingUpdates { .. }]
        ),
        "a member is answered"
    );

    db::remove_document_member(
        &pool,
        &doc_id,
        &editor,
        &db::RemovalEntries::default(),
        ambre_core::Instant::<ambre_core::UnixSec>::new(0),
    )
    .await
    .unwrap();
    let mut removed = conn_of(editor, key, doc_id, MEMBERSHIP_RECHECK_TTL);
    handle_request_missing(
        &state,
        &mut removed,
        doc_id,
        ambre_protocol::messages::Seq::<ambre_protocol::messages::Relay>::new(0),
        &tx,
    )
    .await;
    assert!(replies(&mut rx).is_empty());
    assert!(!removed.doc_subscriptions.contains(&doc_id));
}

/// `SRV-494`: the author or the confirmer of the served snapshot is a member
/// no more. A writer who resumes the document at or past it is asked for the
/// next one, once. A client that holds less is not asked, nor
/// is a viewer, nor anyone while both are members.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_client_that_resumes_replaces_the_snapshot_of_a_past_member(pool: sqlx::PgPool) {
    use ambre_core::Role;
    let state = state_on(pool.clone()).await;
    let owner = create_test_user(&pool, "owner@ambre.app").await;
    let editor = create_test_user(&pool, "editor@ambre.app").await;
    let gone = [9u8; 32];
    for (author_stays, confirmer, role, after, asked) in [
        (true, None, Role::Editor, 6, false),
        (true, Some(true), Role::Editor, 6, false),
        (false, None, Role::Editor, 6, true),
        (false, Some(true), Role::Editor, 7, true),
        (true, Some(false), Role::Editor, 6, true),
        (false, None, Role::Editor, 5, false),
        (false, None, Role::Viewer, 6, false),
    ] {
        let doc_id = create_test_document(&pool, owner, "toile").await;
        db::add_document_member(
            &pool,
            &doc_id,
            &db::NewMember {
                user_id: &editor,
                role,
                doc_key_enc: &ambre_core::Encoded::new([5u8; 32].to_vec()),
                invited_by: &owner,
            },
            &[],
        )
        .await
        .unwrap();
        let key: Vec<u8> = sqlx::query_scalar("SELECT signing_pubkey FROM users WHERE id = $1")
            .bind(uuid::Uuid::from_bytes(*editor.as_bytes()))
            .fetch_one(&pool)
            .await
            .unwrap();
        let key_of = |stays: bool| if stays { key.clone() } else { gone.to_vec() };
        sqlx::query(
            "INSERT INTO snapshots (document_id, author_pubkey, s3_key, covered_seq, status, \
             confirmer_pubkey, confirm_signature) VALUES ($1, $2, 'k', 6, $3, $4, $5)",
        )
        .bind(uuid::Uuid::from_bytes(*doc_id.as_bytes()))
        .bind(key_of(author_stays))
        .bind(if confirmer.is_some() {
            "confirmed"
        } else {
            "self"
        })
        .bind(confirmer.map(key_of))
        .bind(confirmer.map(|_| vec![0u8; 64]))
        .execute(&pool)
        .await
        .unwrap();
        let resume = async || {
            let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);
            let own = FixedBytes::<PublicKey>::from_slice(&key).unwrap();
            let mut conn = conn_of(editor, own, doc_id, MEMBERSHIP_RECHECK_TTL);
            let after =
                ambre_protocol::messages::Seq::<ambre_protocol::messages::Relay>::new(after);
            handle_request_missing(&state, &mut conn, doc_id, after, &tx).await;
            let sent = replies(&mut rx);
            assert!(matches!(
                sent.first(),
                Some(WsServerMsg::MissingUpdates { .. })
            ));
            matches!(sent.get(1), Some(WsServerMsg::SnapshotRequired { .. }))
        };
        let case = format!("{author_stays} {confirmer:?} {role:?} {after}");
        assert_eq!(resume().await, asked, "{case}");
        assert!(!resume().await, "{case}: one ask stands");
    }
}

/// `SRV-089`: a presence sample is recorded, and takes no sequence number,
/// no clock and no place in the pending list or the delta index.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_presence_frame_leaves_the_history_untouched(pool: sqlx::PgPool) {
    let state = state_on(pool.clone()).await;
    let (doc_id, editor) = shared_document(&pool).await;
    let signing_key = ed25519_dalek::SigningKey::from_bytes(&[34u8; 32]);
    let key = FixedBytes::<PublicKey>::from_array(signing_key.verifying_key().to_bytes());
    let mut conn = conn_of(editor, key, doc_id, Duration::ZERO);

    let eph = super::ephemeral_binding_tests::signed_ephemeral(&signing_key, &key, doc_id, vec![7]);
    handle_ephemeral(&state, &mut conn, eph).await;

    let presence: HashMap<String, String> = state
        .redis
        .hgetall(format!("doc:{{{doc_id}}}:presence"))
        .await
        .unwrap();
    assert!(
        presence.contains_key(&key.to_hex()),
        "the frame was recorded"
    );
    let history: usize = state
        .redis
        .exists([
            format!("doc:{{{doc_id}}}:seq"),
            format!("doc:{{{doc_id}}}:clocks"),
            format!("doc:{{{doc_id}}}:pending"),
        ])
        .await
        .unwrap();
    assert_eq!(history, 0, "no number, no clock, no pending entry");
    assert!(
        db::get_updates_after(
            &pool,
            &doc_id,
            ambre_core::Seq::<ambre_core::Relay>::new(0),
            ambre_core::Bounded::<crate::db::QueryLimit>::of::<10>()
        )
        .await
        .unwrap()
        .is_empty()
    );
    let _ = state.redis.del(format!("doc:{{{doc_id}}}:presence")).await;
}

/// `SRV-488`: a reader made an editor writes at once. The relay had marked the
/// socket read-only a moment ago, and it reads the row again before it refuses.
/// A member who is still a reader is refused, and stays subscribed.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs a database; run with --features db"
)]
async fn a_reader_made_an_editor_writes_at_once(pool: sqlx::PgPool) {
    let state = state_on(pool.clone()).await;
    let (doc_id, editor) = shared_document(&pool).await;
    let key = FixedBytes::<PublicKey>::from_array([5u8; 32]);
    let mut conn = conn_of(editor, key, doc_id, Duration::ZERO);
    let mut written = async |role: ambre_core::Role| {
        db::update_document_member_role(&pool, &doc_id, &editor, role, None)
            .await
            .expect("the role changes");
        conn.doc_write.insert(doc_id, DocWrite::ReadOnly);
        conn.doc_access_verified_at.insert(doc_id, Instant::now());
        let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);
        handle_update(&state, &mut conn, update_for(key, doc_id), &tx).await;
        assert!(conn.doc_subscriptions.contains(&doc_id));
        let reply = rx.try_recv().expect("the update is not signed");
        match ambre_protocol::ws::decode_server_msg(&ambre_core::Payload::new(
            reply.expose_bytes().to_vec(),
        )) {
            Ok(ambre_protocol::ws::WsServerMsg::DeltaRefused { code, .. }) => code,
            other => panic!("the relay answered {other:?}"),
        }
    };
    assert_eq!(
        written(ambre_core::Role::Viewer).await,
        RefusalCode::Forbidden
    );
    // Past the role gate, the forged signature of this update is refused.
    assert_eq!(
        written(ambre_core::Role::Editor).await,
        RefusalCode::InvalidSignature
    );
}

/// `SRV-505`, `SRV-186`: a store that does not answer says nothing of a
/// membership. The delta fails by the fault of the relay, so its author sends
/// it again, and the socket still watches the document.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs a database; run with --features db"
)]
async fn a_membership_the_store_did_not_read_is_no_removal(pool: sqlx::PgPool) {
    let state = state_on(pool.clone()).await;
    let (doc_id, editor) = shared_document(&pool).await;
    let key = FixedBytes::<PublicKey>::from_array([5u8; 32]);
    let mut conn = conn_of(editor, key, doc_id, MEMBERSHIP_RECHECK_TTL * 2);
    pool.close().await;
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);
    handle_update(&state, &mut conn, update_for(key, doc_id), &tx).await;
    let reply = rx.try_recv().expect("the author hears of it");
    let answer = decode_server_msg(&ambre_core::Payload::new(reply.expose_bytes().to_vec()));
    assert!(
        matches!(
            answer,
            Ok(WsServerMsg::DeltaRefused {
                code: RefusalCode::InternalError,
                ..
            })
        ),
        "the relay answered {answer:?}"
    );
    assert!(conn.doc_subscriptions.contains(&doc_id));
    assert!(conn.clock_fences.holds(&doc_id));

    // What left behind it is dropped, so the author sends both again in order.
    let mut later = update_for(key, doc_id);
    later.signature = FixedBytes::<Signature>::from_array([9; 64]);
    handle_update(&state, &mut conn, later, &tx).await;
    assert!(rx.try_recv().is_err(), "a second answer moves the fence");
}
