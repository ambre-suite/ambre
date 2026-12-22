use super::*;
use ambre_core::PublicKey;
use ambre_core::{Sec, TimeSpan};
use ambre_protocol::messages::{
    Ciphertext, CommitmentTag, Ephemeral, Ephemerals, Nonce, Seq, Signature,
};
use ambre_protocol::public_data::EphemeralPublicData;
use rustis::commands::{GenericCommands, HashCommands};

async fn test_state() -> Option<Arc<AppState>> {
    let redis = crate::test_helpers::connect_test_redis().await.ok()?;
    let s3 = aws_sdk_s3::Client::from_conf(aws_sdk_s3::Config::builder().build());
    let pubsub = crate::ws::PubSubHub::spawn(redis.clone());
    // The ephemeral path never touches Postgres, so a lazy pool (never
    // connected) is enough to satisfy the AppState shape.
    let db = sqlx::postgres::PgPoolOptions::new()
        .connect_lazy("postgres://localhost/ambre")
        .ok()?;
    Some(Arc::new(AppState {
        db,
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

/// An unsigned ephemeral (all-zero signature) under `pub_key`. Used only for
/// the forged-author-key path, which is dropped by the identity check before
/// the signature is ever examined.
fn unsigned_ephemeral(pub_key: FixedBytes<PublicKey>, doc_id: Id<Document>) -> Ephemeral {
    Ephemeral {
        ciphertext: ambre_core::Payload::<Ciphertext>::new(vec![1, 2, 3]),
        nonce: FixedBytes::<Nonce>::from_array([0u8; 24]),
        public_data: EphemeralPublicData {
            document_id: doc_id,
            pub_key,
            key_id: FixedBytes::<ambre_core::KeyId>::from_array([0u8; 16]),
            counter: Seq::<Ephemerals>::new(1),
            log_head: ambre_protocol::LogHead::EMPTY,
            log_entry: None,
        },
        commitment_tag: FixedBytes::<CommitmentTag>::from_array([0u8; 32]),
        signature: FixedBytes::<Signature>::from_array([0u8; 64]),
    }
}

/// A properly signed ephemeral: the transcript matches
/// `verify_ephemeral_signature`, so the relay accepts and records it.
pub(super) fn signed_ephemeral(
    signing_key: &ed25519_dalek::SigningKey,
    pub_key: &FixedBytes<PublicKey>,
    doc_id: Id<Document>,
    ciphertext: Vec<u8>,
) -> Ephemeral {
    use ed25519_dalek::Signer;
    let public_data = EphemeralPublicData {
        document_id: doc_id,
        pub_key: *pub_key,
        key_id: FixedBytes::<ambre_core::KeyId>::from_array([0u8; 16]),
        counter: Seq::<Ephemerals>::new(1),
        log_head: ambre_protocol::LogHead::EMPTY,
        log_entry: None,
    };
    let nonce = FixedBytes::<Nonce>::from_array([5u8; 24]);
    let commitment_tag = FixedBytes::<CommitmentTag>::from_array([6u8; 32]);
    let public_data_bytes = postcard::to_allocvec(&public_data).unwrap();
    let mut signed_data = Vec::new();
    push_framed(&mut signed_data, nonce.as_slice());
    push_framed(&mut signed_data, &ciphertext);
    push_framed(&mut signed_data, &public_data_bytes);
    push_framed(&mut signed_data, commitment_tag.as_slice());
    let sig = signing_key.sign(&signed_data);
    Ephemeral {
        ciphertext: ambre_core::Payload::<Ciphertext>::new(ciphertext),
        nonce,
        public_data,
        commitment_tag,
        signature: FixedBytes::<Signature>::from_array(sig.to_bytes()),
    }
}

#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn forged_author_key_writes_no_presence() {
    let Some(state) = test_state().await else {
        return;
    };
    let doc_id = Id::<Document>::mint();
    let signing_key = ed25519_dalek::SigningKey::from_bytes(&[21u8; 32]);
    let session_key = FixedBytes::<PublicKey>::from_array(signing_key.verifying_key().to_bytes());
    let forged_key = FixedBytes::<PublicKey>::from_array([2u8; 32]);
    let presence_key = format!("doc:{{{doc_id}}}:presence");
    let _ = state.redis.del([&presence_key]).await;

    let mut conn = conn_with(session_key, doc_id);

    // A forged author key must be dropped before any Redis write.
    handle_ephemeral(&state, &mut conn, unsigned_ephemeral(forged_key, doc_id)).await;
    let after_forged: std::collections::HashMap<String, String> =
        state.redis.hgetall(&presence_key).await.unwrap();
    assert!(
        after_forged.is_empty(),
        "forged author key must not write a presence entry"
    );

    // The session's own key with a valid signature is accepted and recorded.
    handle_ephemeral(
        &state,
        &mut conn,
        signed_ephemeral(&signing_key, &session_key, doc_id, vec![1, 2, 3]),
    )
    .await;
    let after_valid: std::collections::HashMap<String, String> =
        state.redis.hgetall(&presence_key).await.unwrap();
    assert_eq!(
        after_valid.len(),
        1,
        "the session key must record exactly one presence entry"
    );
    assert!(after_valid.contains_key(&session_key.to_hex()));

    let _ = state.redis.del([&presence_key]).await;
}

/// `SRV-050`: the presence entry is the frame's ciphertext, byte for byte.
/// The relay decodes, trims and adds nothing.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn a_presence_entry_is_the_ciphertext_as_received() {
    use base64::Engine;
    let Some(state) = test_state().await else {
        return;
    };
    let doc_id = Id::<Document>::mint();
    let signing_key = ed25519_dalek::SigningKey::from_bytes(&[23u8; 32]);
    let session_key = FixedBytes::<PublicKey>::from_array(signing_key.verifying_key().to_bytes());
    let presence_key = format!("doc:{{{doc_id}}}:presence");
    let _ = state.redis.del([&presence_key]).await;
    let mut conn = conn_with(session_key, doc_id);

    let sealed: Vec<u8> = (0..=255u8).rev().collect();
    let eph = signed_ephemeral(&signing_key, &session_key, doc_id, sealed.clone());
    handle_ephemeral(&state, &mut conn, eph).await;
    let entries: std::collections::HashMap<String, String> =
        state.redis.hgetall(&presence_key).await.unwrap();
    let stored = base64::engine::general_purpose::URL_SAFE
        .decode(&entries[&session_key.to_hex()])
        .unwrap();
    assert_eq!(stored, sealed);

    let _ = state.redis.del([&presence_key]).await;
}

/// An ephemeral carrying the correct author key but an invalid signature must
/// be dropped before any presence write. The relay must not broadcast an
/// unauthenticated blob.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn bad_signature_writes_no_presence() {
    let Some(state) = test_state().await else {
        return;
    };
    let doc_id = Id::<Document>::mint();
    let signing_key = ed25519_dalek::SigningKey::from_bytes(&[22u8; 32]);
    let session_key = FixedBytes::<PublicKey>::from_array(signing_key.verifying_key().to_bytes());
    let presence_key = format!("doc:{{{doc_id}}}:presence");
    let _ = state.redis.del([&presence_key]).await;

    let mut conn = conn_with(session_key, doc_id);

    // Correct author key, but tamper the ciphertext after signing.
    let mut eph = signed_ephemeral(&signing_key, &session_key, doc_id, vec![1, 2, 3]);
    eph.ciphertext = ambre_core::Payload::<Ciphertext>::new(vec![9, 9, 9]);
    handle_ephemeral(&state, &mut conn, eph).await;

    let after: std::collections::HashMap<String, String> =
        state.redis.hgetall(&presence_key).await.unwrap();
    assert!(
        after.is_empty(),
        "an invalid signature must not write a presence entry"
    );

    let _ = state.redis.del([&presence_key]).await;
}

/// An oversized ephemeral ciphertext must be dropped before any presence
/// write, mirroring the delta size cap on the durable path.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn oversized_ephemeral_writes_no_presence() {
    let Some(mut state) = test_state().await else {
        return;
    };
    // Tighten the cap so the test payload is unambiguously oversized.
    Arc::get_mut(&mut state).unwrap().config = Arc::new(crate::state::Config {
        ephemeral_max_size: ambre_core::Count::<ambre_core::Octets>::new(8),
        ..Default::default()
    });
    let doc_id = Id::<Document>::mint();
    let signing_key = ed25519_dalek::SigningKey::from_bytes(&[23u8; 32]);
    let session_key = FixedBytes::<PublicKey>::from_array(signing_key.verifying_key().to_bytes());
    let presence_key = format!("doc:{{{doc_id}}}:presence");
    let _ = state.redis.del([&presence_key]).await;

    let mut conn = conn_with(session_key, doc_id);
    // 9 bytes > the 8-byte cap: dropped before the signature check even runs.
    let eph = signed_ephemeral(&signing_key, &session_key, doc_id, vec![0u8; 9]);
    handle_ephemeral(&state, &mut conn, eph).await;

    let after: std::collections::HashMap<String, String> =
        state.redis.hgetall(&presence_key).await.unwrap();
    assert!(
        after.is_empty(),
        "an oversized ephemeral must not write a presence entry"
    );

    let _ = state.redis.del([&presence_key]).await;
}

/// PRESENCE-015: one user signs both their sessions with one key. The first
/// to close announces nothing and keeps the presence entry; the last
/// announces the departure.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn a_departure_waits_for_the_last_session_of_its_key() {
    let Some(state) = test_state().await else {
        return;
    };
    let doc_id = Id::<Document>::mint();
    let key = FixedBytes::<PublicKey>::from_array([31u8; 32]);
    let key_hex = key.to_hex();
    let presence_key = format!("doc:{{{doc_id}}}:presence");
    let (tx, mut rx) = mpsc::channel(8);
    state
        .pubsub
        .subscribe(
            crate::ws::Topic::document(&doc_id),
            crate::ws::ConnectionId::named("watcher"),
            tx,
        )
        .await
        .unwrap();
    for _ in 0..2 {
        redis_ops::doc_session_open(&state.redis, &doc_id, &key)
            .await
            .unwrap();
    }
    let blob = ambre_core::Payload::<ambre_protocol::messages::Ciphertext>::new(b"blob".to_vec());
    redis_ops::doc_presence_update(&state.redis, &doc_id, &key, &blob, TimeSpan::<Sec>::new(15))
        .await
        .unwrap();

    announce_departure(&state, &doc_id, &key).await;
    let kept: bool = state
        .redis
        .hexists(&presence_key, key_hex.as_str())
        .await
        .unwrap();
    assert!(kept, "a session of the same key still watches");

    announce_departure(&state, &doc_id, &key).await;
    let kept: bool = state
        .redis
        .hexists(&presence_key, key_hex.as_str())
        .await
        .unwrap();
    assert!(!kept, "the last session took the entry with it");

    // Exactly one departure reaches the watcher: the second.
    let frame = tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await
        .unwrap()
        .unwrap();
    let msg = ambre_protocol::ws::decode_server_msg(&ambre_core::Payload::new(
        frame.expose_bytes().to_vec(),
    ))
    .unwrap();
    assert!(matches!(msg, WsServerMsg::PeerLeft { pub_key, .. } if pub_key == key));
    let more = tokio::time::timeout(Duration::from_millis(300), rx.recv()).await;
    assert!(more.is_err(), "the first close announced nothing");

    let _ = state.redis.del([&presence_key]).await;
}
