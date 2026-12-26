//! The path of a numbered delta, driven through its failures. The register
//! refuses an index write, the object store refuses a frame, the ephemeral
//! store loses its keys, and the index breaks under a replay. Reads finish out of order, and one replay is asked twice.
//! Each test reads the stores back, so it needs Postgres and Redis.

use super::hot_tail_tests::{replay, signed_update, writer};
use super::*;
use crate::test_helpers::S3Stub;
use ambre_protocol::messages::{Relay, Seq};
use ambre_protocol::ws::decode_server_msg;
use rustis::commands::{GenericCommands, ListCommands};

/// Makes the register refuse the next `count` inserts into the delta index. A
/// sequence counts them, since it is not rolled back with the refused insert.
async fn refuse_index_writes(pool: &sqlx::PgPool, count: i64) {
    let sql = format!(
        "CREATE SEQUENCE refusals; \
         CREATE FUNCTION refuse_insert() RETURNS trigger AS $$ BEGIN \
           IF nextval('refusals') <= {count} THEN RAISE EXCEPTION 'refused by the test'; END IF; \
           RETURN NEW; \
         END $$ LANGUAGE plpgsql; \
         CREATE TRIGGER refuse BEFORE INSERT ON updates \
           FOR EACH ROW EXECUTE FUNCTION refuse_insert();"
    );
    sqlx::raw_sql(&sql).execute(pool).await.unwrap();
}

/// The dead letters of `doc_id`, each as its number, its object key and the
/// frame it carries.
async fn dead_letters(state: &AppState, doc_id: Id<Document>) -> Vec<(u64, String, Vec<u8>)> {
    use base64::Engine;
    let blobs: Vec<String> = state
        .redis
        .lrange(format!("doc:{{{doc_id}}}:deadletter"), 0, -1)
        .await
        .unwrap();
    blobs
        .iter()
        .map(|blob| {
            let entry: serde_json::Value = serde_json::from_str(blob).unwrap();
            let wire = base64::engine::general_purpose::URL_SAFE
                .decode(entry["update_b64"].as_str().unwrap())
                .unwrap();
            (
                entry["seq"].as_u64().unwrap(),
                entry["s3_key"].as_str().unwrap().to_owned(),
                wire,
            )
        })
        .collect()
}

/// Drops the keys a test left for `doc_id` in the shared ephemeral store.
async fn forget(state: &AppState, doc_id: Id<Document>) {
    let _: usize = state
        .redis
        .del(crate::redis_keys::DocumentStateKeys::of(&doc_id).texts())
        .await
        .unwrap();
}

/// The deltas of the one page a replay sent, in the order sent.
fn replayed(frames: &[Vec<u8>]) -> Vec<ambre_protocol::SeqUpdate> {
    match frames
        .iter()
        .map(|f| decode_server_msg(&ambre_core::Payload::new(f.clone())).unwrap())
        .collect::<Vec<_>>()
        .as_slice()
    {
        [WsServerMsg::MissingUpdates { updates, .. }] => updates.clone(),
        other => panic!("expected one page, got {other:?}"),
    }
}

/// `SRV-033`: an index write the register refuses twice is tried again, and
/// the row lands. Nothing is dead-lettered.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_refused_index_write_is_retried_until_the_row_lands(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[51u8; 32]);
    let (state, mut conn, doc_id) = writer(pool.clone(), &stub, &key).await;
    refuse_index_writes(&pool, 2).await;
    let (tx, _rx) = mpsc::channel::<StoredPayload>(8);

    handle_update(&state, &mut conn, signed_update(&key, doc_id, 1, 16), &tx).await;

    let rows = db::get_updates_after(
        &state.db,
        &doc_id,
        ambre_core::Seq::<ambre_core::Relay>::new(0),
        ambre_core::Bounded::<crate::db::QueryLimit>::of::<10>(),
    )
    .await
    .unwrap();
    assert!(
        matches!(rows.as_slice(), [r] if r.seq == ambre_core::Seq::<ambre_core::Relay>::new(1) && r.wire.is_some())
    );
    assert!(dead_letters(&state, doc_id).await.is_empty());
    forget(&state, doc_id).await;
}

/// `SRV-082`: an index write refused past every retry leaves the whole signed
/// frame in the dead letters, with its number and its object key. An operator
/// replaying it holds what the author sent, signature included.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn an_index_write_that_never_lands_leaves_the_whole_frame(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[52u8; 32]);
    let (state, mut conn, doc_id) = writer(pool.clone(), &stub, &key).await;
    refuse_index_writes(&pool, 1_000).await;
    let (tx, _rx) = mpsc::channel::<StoredPayload>(8);
    let update = signed_update(&key, doc_id, 1, 16);

    handle_update(&state, &mut conn, update.clone(), &tx).await;

    assert!(
        db::get_updates_after(
            &state.db,
            &doc_id,
            ambre_core::Seq::<ambre_core::Relay>::new(0),
            ambre_core::Bounded::<crate::db::QueryLimit>::of::<10>()
        )
        .await
        .unwrap()
        .is_empty()
    );
    let object = crate::s3::format_s3_delta_key(
        &state.config.s3_env_prefix,
        &doc_id,
        ambre_core::Seq::<ambre_core::Relay>::new(1),
    );
    match dead_letters(&state, doc_id).await.as_slice() {
        [(1, s3_key, wire)] => {
            assert_eq!(s3_key, object.as_str());
            assert_eq!(wire, &postcard::to_allocvec(&update).unwrap());
            let kept: ambre_protocol::Update = postcard::from_bytes(wire).unwrap();
            assert!(verify_update_signature(&kept.public_data.pub_key, &kept).is_ok());
        }
        other => panic!("expected one dead letter, got {other:?}"),
    }
    forget(&state, doc_id).await;
}

/// `SRV-497`: the row of a delta is refused past every retry. No subscriber
/// hears of it, its author is told that the relay failed, and what they sent
/// behind it is dropped. Their client then sends it again: the spent clock is
/// refused with the next one, and the delta lands under a new number. A replay
/// holds it once, past the number that was lost.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_delta_with_no_row_is_refused_and_lands_when_sent_again(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[58u8; 32]);
    let (state, mut conn, doc_id) = writer(pool.clone(), &stub, &key).await;
    let mut stream = listen(doc_id).await;
    refuse_index_writes(&pool, 4).await;
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);
    let lost = signed_update(&key, doc_id, 1, 16);

    handle_update(&state, &mut conn, lost.clone(), &tx).await;
    handle_update(&state, &mut conn, signed_update(&key, doc_id, 2, 16), &tx).await;
    silent(&mut stream).await;
    let sent = answers(&mut rx);
    assert!(
        matches!(sent.as_slice(), [WsServerMsg::DeltaRefused { signature, code, .. }]
            if *signature == lost.signature && *code == RefusalCode::InternalError),
        "{sent:?}"
    );

    conn.clock_fences.answer(doc_id, &lost.signature);
    handle_update(&state, &mut conn, lost.clone(), &tx).await;
    let sent = answers(&mut rx);
    assert!(
        matches!(sent.as_slice(), [WsServerMsg::ClockRefused { expected, .. }]
            if expected.get() == 2),
        "{sent:?}"
    );
    conn.clock_fences.answer(doc_id, &lost.signature);
    let again = signed_update(&key, doc_id, 2, 16);
    handle_update(&state, &mut conn, again.clone(), &tx).await;
    let page = replayed(&replay(&state, &mut conn, doc_id).await);
    assert!(
        matches!(page.as_slice(), [d] if d.seq.get() == 2 && d.update == again),
        "{page:?}"
    );
    forget(&state, doc_id).await;
}

/// `SRV-034`: a large delta whose object the store refuses keeps its frame in
/// its index row, so a replay still delivers it. The row names no object, and
/// the relay counts the refusal.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_refused_object_leaves_the_frame_in_its_row(pool: sqlx::PgPool) {
    use crate::metrics::{Failure, RELAY};
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[53u8; 32]);
    let (base, mut conn, doc_id) = writer(pool, &stub, &key).await;
    // No store listens on the first port, so every write is refused.
    let state = crate::test_helpers::with_s3(
        &base,
        crate::test_helpers::offline_s3(Some("http://127.0.0.1:1")),
    );
    let (tx, _rx) = mpsc::channel::<StoredPayload>(8);
    let large = crate::hot_tail::INLINE_DELTA_MAX_SIZE
        .saturating_len()
        .to_usize()
        + 1024;
    let update = signed_update(&key, doc_id, 1, large);
    let before = RELAY.failures.read(Failure::ObjectPut);

    handle_update(&state, &mut conn, update.clone(), &tx).await;

    let rows = db::get_updates_after(
        &state.db,
        &doc_id,
        ambre_core::Seq::<ambre_core::Relay>::new(0),
        ambre_core::Bounded::<crate::db::QueryLimit>::of::<10>(),
    )
    .await
    .unwrap();
    assert!(matches!(rows.as_slice(), [r] if r.wire.is_some() && r.s3_key.is_none()));
    assert!(RELAY.failures.read(Failure::ObjectPut) > before);
    let sent = replayed(&replay(&state, &mut conn, doc_id).await);
    assert!(matches!(sent.as_slice(), [d] if d.seq.get() == 1 && d.update == update));
    assert!(dead_letters(&state, doc_id).await.is_empty());
    forget(&state, doc_id).await;
}

/// `SRV-307`: the object of a large delta exists once the relay has handled
/// it, and no pending entry holds it. So a loss of every ephemeral key of the
/// document leaves the delta readable: a replay after the loss delivers it.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_large_delta_survives_a_loss_of_the_ephemeral_store(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[56u8; 32]);
    let (state, mut conn, doc_id) = writer(pool, &stub, &key).await;
    let (tx, _rx) = mpsc::channel::<StoredPayload>(8);
    let large = crate::hot_tail::INLINE_DELTA_MAX_SIZE
        .saturating_len()
        .to_usize()
        + 1024;
    let update = signed_update(&key, doc_id, 1, large);

    handle_update(&state, &mut conn, update.clone(), &tx).await;

    let object = crate::s3::format_s3_delta_key(
        &state.config.s3_env_prefix,
        &doc_id,
        ambre_core::Seq::<ambre_core::Relay>::new(1),
    );
    assert_eq!(
        stub.object(object.as_str()),
        Some(postcard::to_allocvec(&update).unwrap()),
        "the object exists before the delta is acknowledged"
    );
    let queued: usize = state
        .redis
        .llen(format!("doc:{{{doc_id}}}:pending"))
        .await
        .unwrap();
    assert_eq!(queued, 0, "the ephemeral store holds no copy");

    forget(&state, doc_id).await;

    let sent = replayed(&replay(&state, &mut conn, doc_id).await);
    assert!(matches!(sent.as_slice(), [d] if d.seq.get() == 1 && d.update == update));
    forget(&state, doc_id).await;
}

/// `SRV-040`, `SRV-184`: an index that cannot be read under a replay still
/// answers it. The stop names the cursor the replay started past, since no
/// page was delivered.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_replay_over_a_broken_index_is_still_answered(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[54u8; 32]);
    let (state, mut conn, doc_id) = writer(pool.clone(), &stub, &key).await;
    sqlx::raw_sql("ALTER TABLE updates RENAME TO updates_away")
        .execute(&pool)
        .await
        .unwrap();

    let frames = replay(&state, &mut conn, doc_id).await;
    let sent: Vec<_> = frames
        .iter()
        .map(|f| decode_server_msg(&ambre_core::Payload::new(f.clone())).unwrap())
        .collect();
    assert!(
        matches!(
            sent.as_slice(),
            [WsServerMsg::ReplayStopped { document_id, after_seq }] if *document_id == doc_id && after_seq.get() == 0
        ),
        "sent {sent:?}"
    );
    forget(&state, doc_id).await;
}

/// `SRV-184`: a delta whose object is lost stops the replay behind the deltas
/// before it, and the stop names the last of them.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_replay_stopped_at_a_lost_delta_names_the_last_one_delivered(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[56u8; 32]);
    let (state, mut conn, doc_id) = writer(pool.clone(), &stub, &key).await;
    let (tx, _rx) = mpsc::channel::<StoredPayload>(8);
    for clock in 1..=3 {
        handle_update(
            &state,
            &mut conn,
            signed_update(&key, doc_id, clock, 16),
            &tx,
        )
        .await;
    }
    // Delta 2 lives in an object the store no longer holds.
    sqlx::query(
        "UPDATE updates SET wire = NULL, s3_key = 'lost' WHERE document_id = $1 AND seq = 2",
    )
    .bind(uuid::Uuid::from_bytes(*doc_id.uuid().as_bytes()))
    .execute(&pool)
    .await
    .unwrap();

    let frames = replay(&state, &mut conn, doc_id).await;
    let sent: Vec<_> = frames
        .iter()
        .map(|f| decode_server_msg(&ambre_core::Payload::new(f.clone())).unwrap())
        .collect();
    match sent.as_slice() {
        [
            WsServerMsg::MissingUpdates { updates, .. },
            WsServerMsg::ReplayStopped {
                document_id,
                after_seq,
            },
        ] => {
            let seqs: Vec<u64> = updates.iter().map(|u| u.seq.get()).collect();
            assert_eq!(seqs, [1], "delta 3 waits behind the lost one");
            assert_eq!((*document_id, *after_seq), (doc_id, Seq::<Relay>::new(1)));
        }
        other => panic!("expected a page then a stop, got {other:?}"),
    }
    forget(&state, doc_id).await;
}

/// `SRV-084`: the reads of one page are issued together and finish in reverse
/// order, and the page still carries its deltas by number.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_page_read_out_of_order_is_sent_in_order(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[55u8; 32]);
    let (state, mut conn, doc_id) = writer(pool, &stub, &key).await;
    let (tx, _rx) = mpsc::channel::<StoredPayload>(8);
    let large = crate::hot_tail::INLINE_DELTA_MAX_SIZE
        .saturating_len()
        .to_usize()
        + 1024;
    for clock in 1..=3 {
        handle_update(
            &state,
            &mut conn,
            signed_update(&key, doc_id, clock, large),
            &tx,
        )
        .await;
        // The first delta's read is held longest, the last one's not at all.
        let object = crate::s3::format_s3_delta_key(
            &state.config.s3_env_prefix,
            &doc_id,
            ambre_core::Seq::<ambre_core::Relay>::new(clock),
        );
        stub.delay(
            object.into_inner(),
            Duration::from_millis(100 * (3 - clock)),
        );
    }

    let sent = replayed(&replay(&state, &mut conn, doc_id).await);
    let seqs: Vec<u64> = sent.iter().map(|d| d.seq.get()).collect();
    assert_eq!(seqs, [1, 2, 3]);
    let first = crate::s3::format_s3_delta_key(
        &state.config.s3_env_prefix,
        &doc_id,
        ambre_core::Seq::<ambre_core::Relay>::new(1),
    );
    assert_eq!(
        stub.gets(first.as_str()),
        1,
        "each delta was asked of the store"
    );
    forget(&state, doc_id).await;
}

/// `SRV-086`: a second replay of a document inside the throttle window is
/// refused, and nothing is sent for it.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_second_replay_inside_the_window_is_answered_with_nothing(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[56u8; 32]);
    let (state, mut conn, doc_id) = writer(pool, &stub, &key).await;
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);
    handle_update(&state, &mut conn, signed_update(&key, doc_id, 1, 16), &tx).await;
    while rx.try_recv().is_ok() {}

    conn.last_replay_at.clear();
    handle_request_missing(&state, &mut conn, doc_id, Seq::<Relay>::new(0), &tx).await;
    assert!(rx.try_recv().is_ok(), "the first replay is served");
    handle_request_missing(&state, &mut conn, doc_id, Seq::<Relay>::new(0), &tx).await;
    assert!(rx.try_recv().is_err(), "the second one sends nothing");
    forget(&state, doc_id).await;
}

/// The rows of `doc_id`, whatever the store each one names.
async fn rows_of(state: &AppState, doc_id: Id<Document>) -> Vec<db::UpdateRow> {
    db::get_updates_after(
        &state.db,
        &doc_id,
        ambre_core::Seq::<ambre_core::Relay>::new(0),
        ambre_core::Bounded::<crate::db::QueryLimit>::of::<10>(),
    )
    .await
    .unwrap()
}

/// A subscription to the broadcast topic of `doc_id`, on a connection of its
/// own. A subscriber sharing the relay's client would desynchronise its
/// replies (see `PubSubHub`).
async fn listen(doc_id: Id<Document>) -> rustis::client::PubSubStream {
    use rustis::commands::PubSubCommands;
    crate::test_helpers::connect_test_redis()
        .await
        .unwrap()
        .ssubscribe(format!("doc:{{{doc_id}}}"))
        .await
        .unwrap()
}

/// Asserts that the topic of `stream` carries no broadcast for a while.
async fn silent(stream: &mut rustis::client::PubSubStream) {
    use futures_util::StreamExt;
    let heard = tokio::time::timeout(Duration::from_millis(300), stream.next()).await;
    assert!(heard.is_err(), "a fenced delta is broadcast");
}

/// The frames sent back to the author, decoded.
fn answers(rx: &mut mpsc::Receiver<StoredPayload>) -> Vec<WsServerMsg> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .map(|f| decode_server_msg(&ambre_core::Payload::new(f.expose_bytes().to_vec())).unwrap())
        .collect()
}

/// Whether `answer` is the refusal of a document being deleted.
fn not_found(answer: &WsServerMsg, doc_id: Id<Document>) -> bool {
    matches!(
        answer,
        WsServerMsg::Error { document_id: Some(d), code: RefusalCode::NotFound }
            if *d == doc_id
    )
}

/// Drops the tombstone a test set for `doc_id`, then its other keys.
async fn unfence(state: &AppState, doc_id: Id<Document>) {
    let _: usize = state
        .redis
        .del(crate::redis_keys::DocKey::<crate::redis_keys::Gone>::of(&doc_id).as_str())
        .await
        .unwrap();
    forget(state, doc_id).await;
}

/// `SRV-335`: a delete that fences the document after the clock script and
/// before the store leaves nothing of a delta, inline or not. No object is
/// put, no row is written, no broadcast leaves, and the author hears that the
/// document is not found.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_fenced_document_stores_and_sends_no_delta(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[57u8; 32]);
    let (state, mut conn, doc_id) = writer(pool, &stub, &key).await;
    let mut stream = listen(doc_id).await;
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);
    let large = crate::hot_tail::INLINE_DELTA_MAX_SIZE
        .saturating_len()
        .to_usize()
        + 1024;
    crate::redis_ops::mark_document_gone(&state.redis, &doc_id, ambre_core::TimeSpan::new(60))
        .await
        .unwrap();

    for (seq, len) in [(1, 16), (2, large)] {
        let update = signed_update(&key, doc_id, seq, len);
        let seq = Seq::<Relay>::new(seq);
        let timer = crate::metrics::Sequencing::start();
        store_numbered(&state, &mut conn, update, seq, timer, &tx).await;
    }

    assert!(
        rows_of(&state, doc_id).await.is_empty(),
        "a fenced delta takes no row"
    );
    let object =
        crate::s3::format_s3_delta_key(&state.config.s3_env_prefix, &doc_id, Seq::<Relay>::new(2));
    assert_eq!(
        stub.puts(object.as_str()),
        0,
        "a fenced delta puts no object"
    );
    silent(&mut stream).await;
    let sent = answers(&mut rx);
    assert!(matches!(sent.as_slice(), [a, b] if not_found(a, doc_id) && not_found(b, doc_id)));
    unfence(&state, doc_id).await;
}

/// `SRV-335`: a delete that begins while the object of a large delta is put
/// takes its row and its broadcast. The object landed, and the second sweep
/// removes it (`SRV-057`).
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_delete_begun_during_the_object_put_takes_the_row_and_the_broadcast(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[58u8; 32]);
    let (state, mut conn, doc_id) = writer(pool, &stub, &key).await;
    let mut stream = listen(doc_id).await;
    let (tx, mut rx) = mpsc::channel::<StoredPayload>(8);
    let large = crate::hot_tail::INLINE_DELTA_MAX_SIZE
        .saturating_len()
        .to_usize()
        + 1024;
    let object =
        crate::s3::format_s3_delta_key(&state.config.s3_env_prefix, &doc_id, Seq::<Relay>::new(1));
    stub.delay(object.as_str().to_owned(), Duration::from_millis(500));
    let deleter = Arc::clone(&state);
    let delete = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        crate::redis_ops::mark_document_gone(
            &deleter.redis,
            &doc_id,
            ambre_core::TimeSpan::new(60),
        )
        .await
        .unwrap();
    });

    handle_update(
        &state,
        &mut conn,
        signed_update(&key, doc_id, 1, large),
        &tx,
    )
    .await;
    delete.await.unwrap();

    assert_eq!(
        stub.puts(object.as_str()),
        1,
        "the object was put before the fence"
    );
    assert!(rows_of(&state, doc_id).await.is_empty(), "no row names it");
    silent(&mut stream).await;
    assert!(matches!(answers(&mut rx).as_slice(), [a] if not_found(a, doc_id)));
    unfence(&state, doc_id).await;
}

/// `SRV-336`: the object of a delta with no inline home costs one write to
/// the store. The relay gives up a write held past the wait of the budget
/// register, and the index row takes the frame.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn an_object_put_past_its_wait_leaves_the_frame_in_its_row(pool: sqlx::PgPool) {
    use crate::metrics::{Failure, RELAY};
    use crate::s3::DELTA_PUT_TIMEOUT;
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[59u8; 32]);
    let (state, mut conn, doc_id) = writer(pool, &stub, &key).await;
    let (tx, _rx) = mpsc::channel::<StoredPayload>(8);
    let large = crate::hot_tail::INLINE_DELTA_MAX_SIZE
        .saturating_len()
        .to_usize()
        + 1024;
    let object = |seq| {
        crate::s3::format_s3_delta_key(&state.config.s3_env_prefix, &doc_id, Seq::<Relay>::new(seq))
    };

    handle_update(
        &state,
        &mut conn,
        signed_update(&key, doc_id, 1, large),
        &tx,
    )
    .await;
    assert_eq!(stub.puts(object(1).as_str()), 1, "one write per object");

    stub.delay(object(2).into_inner(), DELTA_PUT_TIMEOUT * 2);
    let before = RELAY.failures.read(Failure::ObjectPut);
    let started = std::time::Instant::now();
    handle_update(
        &state,
        &mut conn,
        signed_update(&key, doc_id, 2, large),
        &tx,
    )
    .await;
    let waited = started.elapsed();

    assert!(waited >= DELTA_PUT_TIMEOUT, "given up after {waited:?}");
    assert!(
        waited < DELTA_PUT_TIMEOUT + Duration::from_secs(1),
        "held {waited:?}"
    );
    assert!(RELAY.failures.read(Failure::ObjectPut) > before);
    let rows = rows_of(&state, doc_id).await;
    assert!(matches!(
        rows.as_slice(),
        [a, b] if a.s3_key.is_some() && a.wire.is_none() && b.s3_key.is_none() && b.wire.is_some()
    ));
    forget(&state, doc_id).await;
}

/// `SRV-415`, audit `W618`: the retry loop makes a second attempt of the
/// index row of a large delta after a refused row. That attempt puts its
/// object no second time.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_retried_index_row_puts_its_object_once(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let key = ed25519_dalek::SigningKey::from_bytes(&[61u8; 32]);
    let (state, _conn, doc_id) = writer(pool, &stub, &key).await;
    let large = crate::hot_tail::INLINE_DELTA_MAX_SIZE
        .saturating_len()
        .to_usize()
        + 1024;
    let update = signed_update(&key, doc_id, 1, large);
    let seq = Seq::<Relay>::new(1);
    let s3_key = crate::s3::format_s3_delta_key(&state.config.s3_env_prefix, &doc_id, seq);
    let wire = StoredPayload::seal(&update).expect("a sealed update");
    let mut object = ObjectPut::Owed;
    for _ in 0..2 {
        store_index_row(&state, doc_id, &update, seq, &s3_key, &wire, &mut object)
            .await
            .expect("the row is written");
    }
    assert_eq!(object, ObjectPut::Landed);
    assert_eq!(
        stub.puts(s3_key.as_str()),
        1,
        "the retry put the object again"
    );
    assert_eq!(rows_of(&state, doc_id).await.len(), 1);
    forget(&state, doc_id).await;
}
