use super::*;

fn conn_of(user_id: Id<User>) -> WsConnectionState {
    WsConnectionState {
        user_id,
        signing_pubkey: FixedBytes::<PublicKey>::from_array([9; 32]),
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

// --- PUSH-008, PUSH-009 ---

/// A socket that names its own subscription holds that device online; one
/// that names another account's holds nothing (`PUSH-008, PUSH-009`).
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_socket_naming_its_own_device_holds_it_online(pool: sqlx::PgPool) {
    let alice = crate::test_helpers::create_test_user(&pool, "alice@ambre.app").await;
    let bob = crate::test_helpers::create_test_user(&pool, "bob@ambre.app").await;
    let own = db::subscribe_device(&pool, &alice, None, "https://fcm.googleapis.com/fcm/send/a")
        .await
        .unwrap();
    let foreign = db::subscribe_device(&pool, &bob, None, "https://fcm.googleapis.com/fcm/send/b")
        .await
        .unwrap();
    let state = crate::test_helpers::test_app_state(pool).await;

    let mut conn = conn_of(alice);
    name_device(&state, &mut conn, foreign, &ConnectionId::named("a-1")).await;
    assert_eq!(conn.push_device, None);
    assert!(
        !redis_ops::device_is_online(&state.redis, &foreign)
            .await
            .unwrap()
    );

    name_device(&state, &mut conn, own, &ConnectionId::named("a-1")).await;
    assert_eq!(conn.push_device, Some(own));
    assert!(
        redis_ops::device_is_online(&state.redis, &own)
            .await
            .unwrap()
    );
}
