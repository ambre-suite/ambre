use super::*;
use ambre_core::{Sec, TimeSpan};

async fn connect_redis() -> rustis::client::Client {
    // These tests run only under `--features db`, where the backing Redis is
    // expected up (`just services-up`). A missing connection is a broken test
    // environment, not a reason to silently pass, so fail loudly.
    crate::test_helpers::connect_test_redis()
        .await
        .expect("db-tier tests require a reachable Redis (REDIS_URL / just services-up)")
}

#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn flush_lock_is_mutually_exclusive() {
    let redis = connect_redis().await;
    let lock_key = DocKey::<FlushLock>::of(&Id::<Document>::mint());
    let _ = redis.del([lock_key.as_str()]).await;
    let (tok_a, tok_b) = (LockToken::fresh(), LockToken::fresh());

    // First caller acquires; a concurrent instance cannot while it is held.
    assert!(
        try_acquire_flush_lock(&redis, &lock_key, &tok_a, TimeSpan::<Sec>::new(60))
            .await
            .unwrap()
    );
    assert!(
        !try_acquire_flush_lock(&redis, &lock_key, &tok_b, TimeSpan::<Sec>::new(60))
            .await
            .unwrap()
    );

    // A non-owner (wrong token) must not be able to release it.
    release_flush_lock(&redis, &lock_key, &tok_b).await.unwrap();
    assert!(
        !try_acquire_flush_lock(&redis, &lock_key, &tok_b, TimeSpan::<Sec>::new(60))
            .await
            .unwrap()
    );

    // The real owner releases; the lock is now free again.
    release_flush_lock(&redis, &lock_key, &tok_a).await.unwrap();
    assert!(
        try_acquire_flush_lock(&redis, &lock_key, &tok_b, TimeSpan::<Sec>::new(60))
            .await
            .unwrap()
    );

    let _ = redis.del([lock_key.as_str()]).await;
}

/// `SRV-080`: one author's frame sent at once over sixteen connections, all
/// at the same clock. The check and the number are one step, so one call is
/// numbered, the others are refused, and the counter moves by one.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn one_clock_sent_at_once_is_numbered_once() {
    let doc = Id::<Document>::mint();
    let ab = FixedBytes::<PublicKey>::from_array([0xab; 32]);
    let mut clients = Vec::new();
    for _ in 0..16 {
        clients.push(connect_redis().await);
    }
    let calls = clients
        .iter()
        .map(|redis| verify_clock_and_assign_seq(redis, &doc, &ab, Seq::<DeltaAuthor>::new(1)));
    let results = futures_util::future::join_all(calls).await;

    let numbered: Vec<ambre_core::Seq<ambre_core::Relay>> = results
        .iter()
        .filter_map(|r| r.as_ref().ok())
        .copied()
        .collect();
    assert_eq!(
        numbered,
        [ambre_core::Seq::<ambre_core::Relay>::new(1)],
        "results {results:?}"
    );
    let refused = results
        .iter()
        .filter(|r| {
            matches!(
                r,
                Err(AppError::ClockMismatch {
                    expected,
                    got
                }) if expected.get() == 2 && got.get() == 1
            )
        })
        .count();
    assert_eq!(refused, 15);
    let redis = connect_redis().await;
    let seq: u64 = redis.get(format!("doc:{{{doc}}}:seq")).await.unwrap();
    assert_eq!(seq, 1);
    assert_eq!(
        verify_clock_and_assign_seq(&redis, &doc, &ab, Seq::<DeltaAuthor>::new(2))
            .await
            .unwrap(),
        ambre_core::Seq::<ambre_core::Relay>::new(2)
    );
    let _ = redis
        .del([
            format!("doc:{{{doc}}}:seq"),
            format!("doc:{{{doc}}}:clocks"),
        ])
        .await;
}

#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn dirty_set_marks_on_append_and_clears_only_when_drained() {
    use rustis::commands::SetCommands;
    let redis = connect_redis().await;
    let doc = Id::<Document>::mint();
    let pending_key = PendingKey::of(&doc);
    let _ = redis.del([pending_key.as_str()]).await;
    // Start from a clean marker for this doc's key.
    let _: Result<usize, _> = redis
        .srem(FlushDirtySet.as_str(), [pending_key.as_str()])
        .await;

    // Appending a delta marks the pending list dirty.
    let queued = append_pending_delta(
        &redis,
        &doc,
        ambre_core::Seq::<ambre_core::Relay>::new(1),
        &ambre_core::ObjectKey::from("s3-x"),
        &StoredPayload::new(vec![1, 2, 3]),
    )
    .await
    .unwrap();
    assert!(matches!(queued, Queued::Marked), "the store takes the mark");
    let members = dirty_pending_keys(&redis).await.unwrap();
    assert!(
        members.contains(&pending_key),
        "append must mark the pending key dirty"
    );

    // A non-empty list must NOT be cleared (an acknowledged delta is pending).
    clear_pending_dirty_if_empty(&redis, &pending_key)
        .await
        .unwrap();
    let still: bool = redis
        .sismember(FlushDirtySet.as_str(), pending_key.as_str())
        .await
        .unwrap();
    assert!(still, "a non-empty pending list must keep its dirty marker");

    // Once drained, the marker clears.
    let _ = redis.del([pending_key.as_str()]).await;
    clear_pending_dirty_if_empty(&redis, &pending_key)
        .await
        .unwrap();
    let gone: bool = redis
        .sismember(FlushDirtySet.as_str(), pending_key.as_str())
        .await
        .unwrap();
    assert!(!gone, "a drained pending list must clear its dirty marker");

    let _ = redis
        .srem(FlushDirtySet.as_str(), [pending_key.as_str()])
        .await;
}

/// `SRV-253`: three operations pair a list of one document with the dirty
/// set. Each runs on a cluster, which refuses a script over two slots:
///
/// * the append marks the list;
/// * the clear keeps the mark of a list that holds an entry;
/// * the purge drops the list and its mark.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn the_dirty_set_and_a_document_never_share_a_script() {
    use rustis::commands::SetCommands;
    let redis = connect_redis().await;
    let marked = |key: PendingKey| {
        let redis = redis.clone();
        async move {
            redis
                .sismember(FlushDirtySet.as_str(), key.as_str())
                .await
                .expect("sismember")
        }
    };
    let doc = Id::<Document>::mint();
    let pending = PendingKey::of(&doc);
    for seq in 1..=2 {
        let queued = append_pending_delta(
            &redis,
            &doc,
            ambre_core::Seq::<ambre_core::Relay>::new(seq),
            &ambre_core::ObjectKey::from("s3-x"),
            &StoredPayload::new(vec![1, 2, 3]),
        )
        .await
        .expect("an append runs on any store");
        assert!(matches!(queued, Queued::Marked), "the store takes the mark");
    }
    assert!(marked(pending.clone()).await, "the append marks the list");

    clear_pending_dirty_if_empty(&redis, &pending)
        .await
        .expect("a clear runs on any store");
    assert!(
        marked(pending.clone()).await,
        "a list with entries keeps its mark"
    );

    purge_document_state(&redis, &doc, TimeSpan::<Sec>::new(60))
        .await
        .expect("a purge runs on any store");
    assert!(!marked(pending.clone()).await, "the purge drops the mark");
    let length: usize = redis.llen(pending.as_str()).await.expect("llen");
    assert_eq!(length, 0, "the purge drops the list");
    let _ = redis.del([DocKey::<Gone>::of(&doc).as_str()]).await;
    let _: Result<usize, _> = redis.srem(FlushDirtySet.as_str(), [pending.as_str()]).await;
}

/// `SRV-254`: each broadcast of the relay reaches a sharded subscriber of
/// its topic. A classic publish reaches none: a cluster does not copy it
/// to the shard channels, and neither does one server.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn each_broadcast_reaches_a_sharded_subscriber_of_its_topic() {
    use futures_util::StreamExt;
    let redis = connect_redis().await;
    let document = Id::<Document>::mint();
    let user = Id::<User>::mint();
    let channel = Id::<Channel>::mint();
    let call = Id::<ambre_core::id::Call>::mint();
    let listener = connect_redis().await;
    let topics = [
        crate::ws::Topic::document(&document),
        crate::ws::Topic::user(&user),
        crate::ws::Topic::channel(&channel),
        crate::ws::Topic::call(&call),
    ];
    let mut stream = listener
        .ssubscribe(topics[0].as_str())
        .await
        .expect("ssubscribe");
    for topic in &topics[1..] {
        stream.ssubscribe(topic.as_str()).await.expect("ssubscribe");
    }

    let frame = StoredPayload::new(b"frame".to_vec());
    doc_broadcast(&redis, &document, &frame).await.expect("doc");
    user_broadcast(&redis, &user, &frame).await.expect("user");
    thread_activity(&redis, &channel, &document)
        .await
        .expect("channel");
    call_signal(
        &redis,
        &call,
        &ambre_protocol::signaling::CallServerMsg::Lost,
    )
    .await
    .expect("call");

    let mut heard = std::collections::BTreeSet::new();
    while heard.len() < topics.len() {
        let Ok(Some(Ok(message))) =
            tokio::time::timeout(std::time::Duration::from_secs(5), stream.next()).await
        else {
            break;
        };
        heard.insert(message.channel_str().expect("a text topic").to_owned());
    }
    let expected: std::collections::BTreeSet<_> =
        topics.iter().map(|t| t.as_str().to_owned()).collect();
    assert_eq!(heard, expected, "a broadcast missed its sharded subscriber");
}

#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn pending_map_roundtrips_seq_to_wire() {
    let redis = connect_redis().await;
    let doc = Id::<Document>::mint();
    let key = format!("doc:{{{doc}}}:pending");
    let _ = redis.del([key.as_str()]).await;

    let queued = append_pending_delta(
        &redis,
        &doc,
        ambre_core::Seq::<ambre_core::Relay>::new(7),
        &ambre_core::ObjectKey::from("s3-a"),
        &StoredPayload::new(vec![1, 2, 3]),
    )
    .await
    .unwrap();

    assert!(matches!(queued, Queued::Marked), "the store takes the mark");
    let queued = append_pending_delta(
        &redis,
        &doc,
        ambre_core::Seq::<ambre_core::Relay>::new(8),
        &ambre_core::ObjectKey::from("s3-b"),
        &StoredPayload::new(vec![4, 5]),
    )
    .await
    .unwrap();
    assert!(matches!(queued, Queued::Marked), "the store takes the mark");

    let map = get_pending_deltas_map(&redis, &doc).await.unwrap();
    assert_eq!(map.len(), 2);
    assert_eq!(
        map.get(&ambre_core::Seq::<ambre_core::Relay>::new(7))
            .map(StoredPayload::expose_bytes),
        Some(&[1u8, 2, 3][..])
    );
    assert_eq!(
        map.get(&ambre_core::Seq::<ambre_core::Relay>::new(8))
            .map(StoredPayload::expose_bytes),
        Some(&[4u8, 5][..])
    );

    let _ = redis.del([key.as_str()]).await;
}

/// PRESENCE-014: a peer who stops watching is removed from the presence
/// hash now, rather than left to the field's TTL.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn presence_field_is_dropped_on_departure() {
    let redis = connect_redis().await;
    let doc = Id::<Document>::mint();
    let key = format!("doc:{{{doc}}}:presence");
    let pk = &FixedBytes::<PublicKey>::from_array([0x0b; 32]);
    let _ = redis.del([key.as_str()]).await;

    doc_presence_update(
        &redis,
        &doc,
        pk,
        &super::tests::sample(),
        TimeSpan::<Sec>::new(15),
    )
    .await
    .unwrap();
    let present: bool = redis.hexists(&key, pk.to_hex()).await.unwrap();
    assert!(present, "the sample is in the hash");

    doc_presence_remove(&redis, &doc, pk).await.unwrap();
    let present: bool = redis.hexists(&key, pk.to_hex()).await.unwrap();
    assert!(!present, "the departure removed the field");

    // Removing a field nobody wrote is not an error: a connection that never
    // sent presence still announces its departure.
    doc_presence_remove(
        &redis,
        &doc,
        &FixedBytes::<PublicKey>::from_array([0x99; 32]),
    )
    .await
    .unwrap();

    let _ = redis.del([key.as_str()]).await;
}

#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn oidc_state_roundtrips() {
    let redis = connect_redis().await;
    let csrf =
        ambre_core::Credential::<ambre_core::OidcState>::new(uuid::Uuid::new_v4().to_string());
    let kept = OidcAuthState {
        pkce_verifier_secret: ambre_core::Confidential::<OidcSecret>::new(
            "verifier-xyz".to_owned(),
        ),
        nonce: openidconnect::Nonce::new("nonce-abc".to_owned()),
    };
    oidc_state_set(&redis, &csrf, ambre_core::OidcProvider::Google, &kept)
        .await
        .expect("oidc state set");
    let taken = oidc_state_take(&redis, &csrf, ambre_core::OidcProvider::Google)
        .await
        .expect("oidc state take");
    assert_eq!(
        taken.pkce_verifier_secret.present_stored(str::to_owned),
        "verifier-xyz"
    );
    assert_eq!(taken.nonce.secret(), "nonce-abc");
}

/// `SRV-407`, audit `W614`: a state opened with one provider is refused to
/// the callback of another, and once taken it is gone for every caller.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn a_sign_in_state_holds_one_provider_and_one_take() {
    let redis = connect_redis().await;
    let state = || OidcAuthState {
        pkce_verifier_secret: ambre_core::Confidential::<OidcSecret>::new("v".to_owned()),
        nonce: openidconnect::Nonce::new("n".to_owned()),
    };
    let csrf =
        ambre_core::Credential::<ambre_core::OidcState>::new(uuid::Uuid::new_v4().to_string());
    oidc_state_set(&redis, &csrf, ambre_core::OidcProvider::Google, &state())
        .await
        .unwrap();
    assert!(matches!(
        oidc_state_take(&redis, &csrf, ambre_core::OidcProvider::Oidc).await,
        Err(AppError::SessionExpired)
    ));

    let csrf =
        ambre_core::Credential::<ambre_core::OidcState>::new(uuid::Uuid::new_v4().to_string());
    oidc_state_set(&redis, &csrf, ambre_core::OidcProvider::Oidc, &state())
        .await
        .unwrap();
    let (first, second) = tokio::join!(
        oidc_state_take(&redis, &csrf, ambre_core::OidcProvider::Oidc),
        oidc_state_take(&redis, &csrf, ambre_core::OidcProvider::Oidc),
    );
    assert_eq!(
        [first.is_ok(), second.is_ok()]
            .iter()
            .filter(|ok| **ok)
            .count(),
        1,
        "two callbacks under one state both passed the take"
    );
}

#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn presence_field_self_expires() {
    let redis = connect_redis().await;
    let doc = Id::<Document>::mint();
    let key = format!("doc:{{{doc}}}:presence");
    let pk = &FixedBytes::<PublicKey>::from_array([0xef; 32]);
    let _ = redis.del([key.as_str()]).await;

    doc_presence_update(
        &redis,
        &doc,
        pk,
        &super::tests::sample(),
        TimeSpan::<Sec>::new(15),
    )
    .await
    .unwrap();

    //HTTL returns the remaining per-field TTL; a positive value proves the
    // field will self-prune instead of leaking forever.
    let ttl: Vec<i64> = redis
        .eval::<Vec<i64>>(
            "return redis.call('HTTL', KEYS[1], 'FIELDS', 1, ARGV[1])",
            [key.as_str()],
            [pk],
        )
        .await
        .unwrap();
    assert_eq!(ttl.len(), 1);
    assert!(
        ttl[0] > 0 && ttl[0] <= 15,
        "expected a positive ttl, got {ttl:?}"
    );

    let _ = redis.del([key.as_str()]).await;
}

// Reproduces the CLOCK_MISMATCH bug after a Redis reset. With a cold clock
// state, reseeding it to the durable per-author high-water mark N must let the
// author's next update at clock N+1 validate. It must not be rejected against a
// phantom current=0.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn seed_clock_state_unblocks_the_next_update_after_a_redis_reset() {
    let redis = connect_redis().await;
    let doc = Id::<Document>::mint();
    let clocks_key = format!("doc:{{{doc}}}:clocks");
    let seq_key = format!("doc:{{{doc}}}:seq");
    let author = &FixedBytes::<PublicKey>::from_array([0xef; 32]);
    // Cold Redis (as after a restart): neither key exists.
    let _ = redis.del([clocks_key.as_str(), seq_key.as_str()]).await;
    assert!(clock_state_is_cold(&redis, &doc).await.unwrap());

    // The durable index says this author reached clock 5, global seq 5.
    seed_clock_state(
        &redis,
        &doc,
        ambre_core::Seq::<ambre_core::Relay>::new(5),
        &[(*author, Seq::<DeltaAuthor>::new(5))],
    )
    .await
    .expect("seed");

    // No longer cold, and the author's next update (clock 6) validates.
    assert!(!clock_state_is_cold(&redis, &doc).await.unwrap());
    let seq = verify_clock_and_assign_seq(&redis, &doc, author, Seq::<DeltaAuthor>::new(6))
        .await
        .expect("clock 6 should validate against a rehydrated current=5");
    assert_eq!(
        seq,
        ambre_core::Seq::<ambre_core::Relay>::new(6),
        "seq counter must continue past the durable max"
    );

    // A stale clock (already consumed) is still rejected.
    assert!(
        verify_clock_and_assign_seq(&redis, &doc, author, Seq::<DeltaAuthor>::new(6))
            .await
            .is_err()
    );

    let _ = redis.del([clocks_key.as_str(), seq_key.as_str()]).await;
}

async fn seed_refresh(redis: &Client) -> Credential<RefreshToken> {
    let token = Credential::<RefreshToken>::new(uuid::Uuid::new_v4().to_string());
    let data = RefreshData {
        user_id: Id::<User>::mint(),
        signing_pubkey: Some(FixedBytes::<PublicKey>::from_array([3u8; 32])),
    };
    refresh_create(redis, &token, &data, TimeSpan::<Sec>::new(60))
        .await
        .expect("refresh create");
    token
}

/// `SRV-291`: a refresh record and a sign-in state carry their lifetime
/// from the one script that writes them, with every field readable back.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn a_record_is_written_with_its_lifetime() {
    let redis = connect_redis().await;
    let token = seed_refresh(&redis).await;
    let ttl: i64 = crate::secrets::token::refresh_key(&token, |key| redis.ttl(key))
        .await
        .unwrap();
    assert!((1..=60).contains(&ttl), "the record expires: {ttl}");
    let data = refresh_get(&redis, &token).await.unwrap().expect("record");
    assert_eq!(
        data.signing_pubkey,
        Some(FixedBytes::<PublicKey>::from_array([3u8; 32]))
    );

    let csrf =
        ambre_core::Credential::<ambre_core::OidcState>::new(uuid::Uuid::new_v4().to_string());
    let kept = OidcAuthState {
        pkce_verifier_secret: ambre_core::Confidential::<OidcSecret>::new("v".to_owned()),
        nonce: openidconnect::Nonce::new("n".to_owned()),
    };
    oidc_state_set(&redis, &csrf, ambre_core::OidcProvider::Google, &kept)
        .await
        .unwrap();
    let ttl: i64 = crate::secrets::token::oidc_state_key(&csrf, |key| redis.ttl(key))
        .await
        .unwrap();
    assert!((1..=600).contains(&ttl), "the sign-in state expires: {ttl}");
    let _ = refresh_delete(&redis, &token).await;
    let _ = oidc_state_take(&redis, &csrf, ambre_core::OidcProvider::Google).await;
}

/// Reproduces the rotation race: two requests bearing the same token both
/// read the record before either deletes it. Only the caller whose `DEL`
/// actually removed the key may claim it; the other is a replay.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn only_one_racing_caller_claims_a_refresh_token() {
    let redis = connect_redis().await;
    let token = seed_refresh(&redis).await;

    // Both callers observe the record: this is the interleaving that makes an
    // unchecked delete unsafe.
    assert!(refresh_get(&redis, &token).await.expect("get a").is_some());
    assert!(refresh_get(&redis, &token).await.expect("get b").is_some());

    assert!(refresh_claim(&redis, &token).await.expect("claim a"));
    assert!(
        !refresh_claim(&redis, &token).await.expect("claim b"),
        "a token already claimed by a concurrent request must not be claimable again"
    );
}

/// End to end on the rotation path: the second presentation of a token that
/// was already consumed yields nothing, so the handler answers 401.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn refresh_consume_rejects_a_replayed_token() {
    let redis = connect_redis().await;
    let token = seed_refresh(&redis).await;

    assert!(
        refresh_consume(&redis, &token)
            .await
            .expect("first")
            .is_some()
    );
    assert!(
        refresh_consume(&redis, &token)
            .await
            .expect("replay")
            .is_none()
    );
}

// --- PUSH-008, PUSH-018 ---

/// A socket that names its device holds it online until it closes. A second
/// socket keeps it online past the close of the first (`PUSH-008`,
/// `PUSH-018`).
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn a_device_stays_online_while_one_of_its_sockets_is_open() {
    let redis = connect_redis().await;
    let device = Id::<ambre_core::id::PushSubscription>::mint();
    let (a, b) = (
        crate::ws::ConnectionId::named("socket-a"),
        crate::ws::ConnectionId::named("socket-b"),
    );
    assert!(!device_is_online(&redis, &device).await.unwrap());
    device_online(&redis, &device, &a).await.unwrap();
    device_online(&redis, &device, &b).await.unwrap();
    assert!(device_is_online(&redis, &device).await.unwrap());
    device_offline(&redis, &device, &a).await.unwrap();
    assert!(device_is_online(&redis, &device).await.unwrap());
    device_offline(&redis, &device, &b).await.unwrap();
    assert!(!device_is_online(&redis, &device).await.unwrap());
}
