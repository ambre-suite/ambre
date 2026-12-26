use super::*;
use crate::test_helpers::{create_test_document, create_test_user};

/// A channel of `owner`, with each of `members` a member of its `meta`.
async fn channel_of(pool: &PgPool, owner: Id<User>, members: &[Id<User>]) -> Id<Channel> {
    let channel = Id::<Channel>::mint();
    sqlx::query("INSERT INTO channels (id) VALUES ($1)")
        .bind(id_to_uuid(channel))
        .execute(pool)
        .await
        .expect("a channel");
    let meta = create_test_document(pool, owner, "murmure").await;
    sqlx::query(
        "INSERT INTO channel_documents (document_id, channel_id, kind) VALUES ($1, $2, 'meta')",
    )
    .bind(id_to_uuid(meta))
    .bind(id_to_uuid(channel))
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

fn endpoint(n: usize) -> String {
    format!("https://fcm.googleapis.com/fcm/send/{n}")
}

// --- PUSH-003, PUSH-004 ---

/// A subscription is stored under its caller, a browser signing in to
/// another account moves it, and the oldest past the cap goes
/// (`PUSH-003, PUSH-004`).
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_subscription_is_kept_under_its_caller_and_the_oldest_past_the_cap_goes(pool: PgPool) {
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let bob = create_test_user(&pool, "bob@ambre.app").await;

    let first = subscribe_device(&pool, &alice, None, &endpoint(0))
        .await
        .unwrap();
    assert!(owns_subscription(&pool, &alice, &first).await.unwrap());
    assert!(!owns_subscription(&pool, &bob, &first).await.unwrap());

    let moved = subscribe_device(&pool, &bob, None, &endpoint(0))
        .await
        .unwrap();
    assert_eq!(moved, first, "the endpoint keeps its row");
    assert!(owns_subscription(&pool, &bob, &first).await.unwrap());
    assert!(!owns_subscription(&pool, &alice, &first).await.unwrap());

    let cap = usize::try_from(SUBSCRIPTIONS_PER_ACCOUNT).unwrap();
    let mut ids = Vec::new();
    for n in 1..=cap + 1 {
        ids.push(
            subscribe_device(&pool, &alice, None, &endpoint(n))
                .await
                .unwrap(),
        );
    }
    assert!(!owns_subscription(&pool, &alice, &ids[0]).await.unwrap());
    for id in &ids[1..] {
        assert!(owns_subscription(&pool, &alice, id).await.unwrap());
    }
}

// --- PUSH-007 ---

/// A sign-out removes the subscription of its device, and never another
/// account's (`PUSH-007`).
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn signing_out_removes_the_subscription_of_the_device_alone(pool: PgPool) {
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let bob = create_test_user(&pool, "bob@ambre.app").await;
    let own = subscribe_device(&pool, &alice, None, &endpoint(1))
        .await
        .unwrap();
    let other = subscribe_device(&pool, &bob, None, &endpoint(2))
        .await
        .unwrap();

    assert!(!unsubscribe_device(&pool, &alice, &other).await.unwrap());
    assert!(unsubscribe_device(&pool, &alice, &own).await.unwrap());
    assert!(!owns_subscription(&pool, &alice, &own).await.unwrap());
    assert!(owns_subscription(&pool, &bob, &other).await.unwrap());
}

// --- PUSH-010, PUSH-011 ---

/// The targets of a message are the devices of the other members, each with
/// the level that member set on that channel alone (`PUSH-011`,
/// `PUSH-010`).
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_targets_are_the_devices_of_the_other_members_with_their_own_level(pool: PgPool) {
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let bob = create_test_user(&pool, "bob@ambre.app").await;
    let carol = create_test_user(&pool, "carol@ambre.app").await;
    let stranger = create_test_user(&pool, "dave@ambre.app").await;
    let channel = channel_of(&pool, alice, &[bob, carol]).await;
    let other = channel_of(&pool, alice, &[bob]).await;
    for (n, user) in [alice, bob, carol, stranger].iter().enumerate() {
        subscribe_device(&pool, user, None, &endpoint(n))
            .await
            .unwrap();
    }
    set_push_level(&pool, &bob, &channel, NotifyLevel::Nothing)
        .await
        .unwrap();
    set_push_level(&pool, &bob, &other, NotifyLevel::Mentions)
        .await
        .unwrap();
    set_push_level(&pool, &bob, &channel, NotifyLevel::Mentions)
        .await
        .unwrap();

    let (members, mut targets) = push_targets(&pool, &channel, &alice).await.unwrap();
    assert_eq!(members.get(), 3);
    targets.sort_by_key(|t| t.endpoint.clone());
    let seen: Vec<_> = targets.iter().map(|t| (t.member, t.level)).collect();
    assert_eq!(
        seen,
        vec![(bob, Some(NotifyLevel::Mentions)), (carol, None)],
        "the sender and a stranger are no target"
    );

    set_push_level(&pool, &bob, &other, NotifyLevel::Nothing)
        .await
        .unwrap();
    let (_, targets) = push_targets(&pool, &channel, &alice).await.unwrap();
    let bob_level = targets.iter().find(|t| t.member == bob).map(|t| t.level);
    assert_eq!(bob_level, Some(Some(NotifyLevel::Mentions)));
}

// --- PUSH-017 ---

/// A refused subscription is dropped (`PUSH-017`).
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_dropped_subscription_wakes_its_device_no_more(pool: PgPool) {
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let bob = create_test_user(&pool, "bob@ambre.app").await;
    let channel = channel_of(&pool, alice, &[bob]).await;
    let gone = subscribe_device(&pool, &bob, None, &endpoint(1))
        .await
        .unwrap();
    drop_subscription(&pool, &gone).await.unwrap();
    let (_, targets) = push_targets(&pool, &channel, &alice).await.unwrap();
    assert!(targets.is_empty());
}

/// `ZK-016`: the relay keeps the endpoint and session of each device, and the level each
/// member set on a channel, and no column more. No table of the schema keeps
/// the members or the channel a message names.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_push_tables_hold_the_endpoint_and_the_level_alone(pool: PgPool) {
    let columns: Vec<(String, String)> = sqlx::query_as(
        "SELECT table_name::text, column_name::text FROM information_schema.columns \
         WHERE table_schema = current_schema() AND table_name LIKE 'push%' \
         ORDER BY table_name, column_name",
    )
    .fetch_all(&pool)
    .await
    .expect("query");
    let held: Vec<(&str, &str)> = columns
        .iter()
        .map(|(table, column)| (table.as_str(), column.as_str()))
        .collect();
    assert_eq!(
        held,
        [
            ("push_levels", "channel_id"),
            ("push_levels", "level"),
            ("push_levels", "user_id"),
            ("push_subscriptions", "created_at"),
            ("push_subscriptions", "endpoint"),
            ("push_subscriptions", "id"),
            ("push_subscriptions", "session_id"),
            ("push_subscriptions", "user_id"),
        ]
    );
    let routes: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text || '.' || column_name::text FROM information_schema.columns \
         WHERE table_schema = current_schema() \
         AND (column_name LIKE '%mention%' OR column_name LIKE '%route%' \
              OR column_name LIKE '%named%')",
    )
    .fetch_all(&pool)
    .await
    .expect("query");
    assert!(routes.is_empty(), "a table keeps a route: {routes:?}");
}
