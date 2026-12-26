use super::*;

// --- PUSH-017 ---

/// A 404 or a 410 drops the subscription, a success sends, and any other
/// answer keeps it for the next message (`PUSH-017`).
#[test]
fn a_gone_answer_drops_the_subscription_and_another_failure_keeps_it() {
    assert_eq!(Delivery::of(HttpStatus::new(201)), Delivery::Sent);
    assert_eq!(Delivery::of(HttpStatus::new(404)), Delivery::Gone);
    assert_eq!(Delivery::of(HttpStatus::new(410)), Delivery::Gone);
    for status in [400, 401, 403, 413, 429, 500, 503] {
        assert_eq!(
            Delivery::of(HttpStatus::new(status)),
            Delivery::Failed,
            "{status}"
        );
    }
}

/// A mention is urgent for the member it names alone, and the topic of a
/// channel is its 32 hex digits.
#[test]
fn a_mention_is_urgent_for_its_member_and_a_topic_names_its_channel() {
    let bob = Id::<User>::from_bytes([2; 16]);
    let carol = Id::<User>::from_bytes([3; 16]);
    let route = PushRoute::Members(vec![bob]);
    assert_eq!(Urgency::of(&bob, Some(&route)), Urgency::High);
    assert_eq!(Urgency::of(&carol, Some(&route)), Urgency::Normal);
    assert_eq!(
        Urgency::of(&carol, Some(&PushRoute::Channel)),
        Urgency::High
    );
    assert_eq!(Urgency::of(&bob, None), Urgency::Normal);
    let topic = topic_of(&Id::<Channel>::from_bytes([0xab; 16]));
    assert_eq!(topic.len(), 32);
    assert!(topic.bytes().all(|b| b.is_ascii_hexdigit()));
}

// --- PUSH-027 ---

/// A push carries no body and names no channel in clear: its topic is
/// opaque hex, and the service learns nothing it could show (`PUSH-027`).
#[test]
fn a_push_carries_no_body() {
    let key = VapidKey::generate().expect("randomness");
    let subject = VapidSubject::parse("mailto:ops@example.org").expect("a subject");
    let services = PushServices::standard();
    let (pusher, _queue) = Pusher::start(key, subject, services.clone()).expect("a client");
    let endpoint = services
        .admit("https://fcm.googleapis.com/fcm/send/abc")
        .expect("a listed service");
    let topic = topic_of(&Id::<Channel>::from_bytes([0xab; 16]));
    let request = pusher
        .request(&endpoint, &topic, Urgency::Normal)
        .build()
        .expect("a request");
    assert!(request.body().is_none(), "a push carried a body");
    let headers = request.headers();
    assert_eq!(
        headers.get("Content-Length").map(|v| v.as_bytes()),
        Some(&b"0"[..])
    );
    assert!(headers.get("Content-Encoding").is_none());
    assert!(headers.get("Authorization").is_some());
}

// --- PUSH-016 ---

/// A full queue drops the job at once: the caller never waits for room
/// (`PUSH-016`).
#[tokio::test]
async fn a_full_queue_drops_the_job_without_waiting() {
    let key = VapidKey::generate().expect("randomness");
    let subject = VapidSubject::parse("mailto:ops@example.org").expect("a subject");
    let (pusher, mut queue) =
        Pusher::start(key, subject, PushServices::standard()).expect("a client");
    let state = PushState::On(Arc::new(pusher));
    let job = FanOut {
        channel: Id::from_bytes([1; 16]),
        sender: Id::from_bytes([2; 16]),
        route: None,
    };
    for _ in 0..=QUEUE_CAPACITY {
        state.enqueue(job.clone());
    }
    let mut held = 0;
    while queue.try_recv().is_ok() {
        held += 1;
    }
    assert_eq!(held, QUEUE_CAPACITY);
    PushState::Off.enqueue(job);
}

/// A channel of `owner`, with each of `members` a member of its `meta`.
async fn channel_of(pool: &sqlx::PgPool, owner: Id<User>, members: &[Id<User>]) -> Id<Channel> {
    let channel = Id::<Channel>::mint();
    sqlx::query("INSERT INTO channels (id) VALUES ($1)")
        .bind(crate::db::id_to_uuid(channel))
        .execute(pool)
        .await
        .expect("a channel");
    let meta = crate::test_helpers::create_test_document(pool, owner, "murmure").await;
    sqlx::query(
        "INSERT INTO channel_documents (document_id, channel_id, kind) VALUES ($1, $2, 'meta')",
    )
    .bind(crate::db::id_to_uuid(meta))
    .bind(crate::db::id_to_uuid(channel))
    .execute(pool)
    .await
    .expect("a meta document");
    for member in members {
        crate::db::add_document_member(
            pool,
            &meta,
            &crate::db::NewMember {
                user_id: member,
                role: ambre_core::Role::Editor,
                doc_key_enc: &ambre_core::Encoded::new(vec![6; 32]),
                invited_by: &owner,
            },
            &[],
        )
        .await
        .expect("a member");
    }
    channel
}

// --- PUSH-014, PUSH-015 ---

/// A message wakes the offline device of each member whose level admits it:
/// all on any message, mentions when named. A member at off, a member at
/// mentions left unnamed, and a device with an open socket are skipped
/// (`PUSH-014`, `PUSH-015`).
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_message_wakes_the_offline_devices_whose_level_admits_it(pool: sqlx::PgPool) {
    use crate::test_helpers::create_test_user;
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let bob = create_test_user(&pool, "bob@ambre.app").await;
    let carol = create_test_user(&pool, "carol@ambre.app").await;
    let dave = create_test_user(&pool, "dave@ambre.app").await;
    let erin = create_test_user(&pool, "erin@ambre.app").await;
    let channel = channel_of(&pool, alice, &[bob, carol, dave, erin]).await;
    let mut device = std::collections::HashMap::new();
    for (n, user) in [alice, bob, carol, dave, erin].iter().enumerate() {
        let endpoint = format!("https://fcm.googleapis.com/fcm/send/{n}");
        let id = crate::db::subscribe_device(&pool, user, None, &endpoint)
            .await
            .unwrap();
        device.insert(*user, id);
    }
    crate::db::set_push_level(&pool, &carol, &channel, NotifyLevel::Mentions)
        .await
        .unwrap();
    crate::db::set_push_level(&pool, &dave, &channel, NotifyLevel::Nothing)
        .await
        .unwrap();
    let state = crate::test_helpers::test_app_state(pool).await;
    // Erin holds a tab open: that device notifies on its own.
    let tab = crate::ws::ConnectionId::named("erin-tab");
    crate::redis_ops::device_online(&state.redis, &device[&erin], &tab)
        .await
        .unwrap();

    let woken = |route: Option<PushRoute>| {
        let state = Arc::clone(&state);
        async move {
            let job = FanOut {
                channel,
                sender: alice,
                route,
            };
            let mut found: Vec<_> = devices_to_wake(&state, &job)
                .await
                .unwrap()
                .into_iter()
                .map(|(target, urgency)| (target.member, urgency))
                .collect();
            found.sort_by_key(|(member, _)| *member.as_bytes());
            found
        }
    };
    let sorted = |mut list: Vec<(Id<User>, Urgency)>| {
        list.sort_by_key(|(member, _)| *member.as_bytes());
        list
    };
    assert_eq!(woken(None).await, vec![(bob, Urgency::Normal)]);
    assert_eq!(
        woken(Some(PushRoute::Members(vec![carol, dave]))).await,
        sorted(vec![(bob, Urgency::Normal), (carol, Urgency::High)])
    );
    crate::redis_ops::device_offline(&state.redis, &device[&erin], &tab)
        .await
        .unwrap();
    assert_eq!(
        woken(Some(PushRoute::Channel)).await,
        sorted(vec![
            (bob, Urgency::High),
            (carol, Urgency::High),
            (erin, Urgency::High)
        ])
    );
}
