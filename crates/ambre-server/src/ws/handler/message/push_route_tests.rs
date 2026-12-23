use super::*;
use crate::test_helpers::test_app_state;
use ambre_core::{PublicKey, PushRoute};

/// A state whose push worker is this test: the queue's receiving end.
fn with_push(base: &AppState) -> (Arc<AppState>, mpsc::Receiver<crate::push::FanOut>) {
    let key = crate::push::vapid::VapidKey::generate().expect("randomness");
    let subject =
        crate::push::vapid::VapidSubject::parse("mailto:ops@example.org").expect("subject");
    let (pusher, queue) = crate::push::Pusher::start(
        key,
        subject,
        crate::push::endpoint::PushServices::standard(),
    )
    .expect("a client");
    let state = AppState {
        push: crate::push::PushState::On(Arc::new(pusher)),
        ..base.clone()
    };
    (Arc::new(state), queue)
}

fn conn_of(user_id: Id<User>, key: &ed25519_dalek::SigningKey) -> WsConnectionState {
    WsConnectionState {
        user_id,
        signing_pubkey: FixedBytes::<PublicKey>::from_array(key.verifying_key().to_bytes()),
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

/// A channel of `owner` with its `meta` and one segment. Returns both.
async fn channel_with_segment(pool: &sqlx::PgPool, owner: Id<User>) -> (Id<Channel>, Id<Document>) {
    let channel = Id::<Channel>::mint();
    sqlx::query("INSERT INTO channels (id) VALUES ($1)")
        .bind(db::id_to_uuid(channel))
        .execute(pool)
        .await
        .expect("channel");
    let meta = crate::test_helpers::create_test_document(pool, owner, "murmure").await;
    let segment = crate::test_helpers::create_test_document(pool, owner, "murmure").await;
    for (document, kind, state) in [(meta, "meta", None), (segment, "segment", Some("active"))] {
        sqlx::query(
            "INSERT INTO channel_documents (document_id, channel_id, kind, state) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(db::id_to_uuid(document))
        .bind(db::id_to_uuid(channel))
        .bind(kind)
        .bind(state)
        .execute(pool)
        .await
        .expect("a channel document");
    }
    (channel, segment)
}

// --- PUSH-012, PUSH-013 ---

/// A new message of a segment hands the worker its channel, its sender and
/// the members it names. An update that adds no message, and a message of a
/// document outside any channel, hand it nothing (`PUSH-012, PUSH-013`).
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_new_message_hands_the_worker_its_route_and_an_edit_hands_it_nothing(pool: sqlx::PgPool) {
    let owner = crate::test_helpers::create_test_user(&pool, "owner@test.dev").await;
    let bob = crate::test_helpers::create_test_user(&pool, "bob@test.dev").await;
    let (channel, segment) = channel_with_segment(&pool, owner).await;
    let prose = crate::test_helpers::create_test_document(&pool, owner, "prose").await;
    let (state, mut queue) = with_push(&*test_app_state(pool).await);
    let key = ed25519_dalek::SigningKey::from_bytes(&[71u8; 32]);
    let mut conn = conn_of(owner, &key);
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(64);
    for document in [segment, prose] {
        handle_subscribe(&state, &mut conn, document, &tx).await;
    }
    while rx.try_recv().is_ok() {}

    let route = PushRoute::Members(vec![bob]);
    let update = super::hot_tail_tests::signed_update(&key, segment, 1, 16);
    handle_routed_update(
        &state,
        &mut conn,
        update,
        Posting::Message(Some(route.clone())),
        &tx,
    )
    .await;
    assert_eq!(
        queue.try_recv().ok(),
        Some(crate::push::FanOut {
            channel,
            sender: owner,
            route: Some(route),
        })
    );

    let update = super::hot_tail_tests::signed_update(&key, segment, 2, 16);
    handle_update(&state, &mut conn, update, &tx).await;
    let update = super::hot_tail_tests::signed_update(&key, prose, 1, 16);
    handle_routed_update(&state, &mut conn, update, Posting::Message(None), &tx).await;
    assert!(
        queue.try_recv().is_err(),
        "an edit and a document outside a channel wake nobody"
    );
}
