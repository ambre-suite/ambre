use super::*;
use crate::db::InlineInsert;
use crate::test_helpers::{
    S3Stub, create_test_document, create_test_user, offline_s3, test_app_state, with_s3,
};
use ambre_core::StoredAsI64;
use ambre_core::id::Snapshot;
use std::sync::Arc;

/// A state over `pool` whose object store is `stub`, and a fresh document.
async fn setup(pool: sqlx::PgPool, stub: &S3Stub) -> (Arc<AppState>, Id<Document>) {
    let base = test_app_state(pool.clone()).await;
    let state = with_s3(&base, offline_s3(Some(&stub.endpoint)));
    let owner = create_test_user(&pool, "tail@ambre.app").await;
    let doc = create_test_document(&pool, owner, "prose").await;
    (state, doc)
}

/// Inserts delta `seq` with `wire` in its row, under `cap`.
async fn inline(
    state: &AppState,
    doc: &Id<Document>,
    seq: i64,
    wire: &[u8],
    cap: InlineCap,
) -> InlineInsert {
    let snap = Id::<Snapshot>::mint();
    let wire = StoredPayload::new(wire.to_vec());
    let author = ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([5u8; 32]);
    let key = crate::db::NewUpdate {
        document_id: doc,
        author_pubkey: &author,
        snapshot_id: &snap,
        clock: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(
            seq.unsigned_abs(),
        ),
        seq: ambre_core::Seq::<ambre_core::Relay>::new(seq.unsigned_abs()),
    };
    crate::db::insert_inline_update(&state.db, &key, &wire, cap)
        .await
        .unwrap()
}

/// The frame of delta `seq`: a few bytes no other delta has.
fn frame(seq: i64) -> Vec<u8> {
    format!("frame-{seq}").into_bytes()
}

/// Each row's number, inline frame and batch, in order.
async fn homes(state: &AppState, doc: &Id<Document>) -> Vec<(i64, bool, Option<String>)> {
    crate::db::get_updates_after(
        &state.db,
        doc,
        ambre_core::Seq::<ambre_core::Relay>::new(0),
        ambre_core::Bounded::<crate::db::QueryLimit>::of::<1000>(),
    )
    .await
    .unwrap()
    .into_iter()
    .map(|r| {
        (
            r.seq.to_i64_saturating(),
            r.wire.is_some(),
            r.batch_key.map(ambre_core::ObjectKey::into_inner),
        )
    })
    .collect()
}

/// `SRV-275`: a plain SQL delete of a document row removes every delta
/// row of it. No relay code is on its path. Another document keeps its
/// rows.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_document_deleted_by_sql_leaves_no_delta_row(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let (state, doc) = setup(pool.clone(), &stub).await;
    let owner = create_test_user(&pool, "other@ambre.app").await;
    let other = create_test_document(&pool, owner, "prose").await;
    assert!(matches!(
        inline(&state, &doc, 1, &frame(1), INLINE_CAP).await,
        InlineInsert::Stored { .. }
    ));
    let author = ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([6u8; 32]);
    crate::db::insert_update(
        &state.db,
        &crate::db::NewUpdate {
            document_id: &doc,
            author_pubkey: &author,
            snapshot_id: &Id::<Snapshot>::mint(),
            clock: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(2),
            seq: ambre_core::Seq::<ambre_core::Relay>::new(2),
        },
        &ambre_core::ObjectKey::new("updates/2".to_owned()),
        ambre_core::Count::<ambre_core::Octets>::new(0),
    )
    .await
    .unwrap();
    assert!(matches!(
        inline(&state, &other, 1, &frame(1), INLINE_CAP).await,
        InlineInsert::Stored { .. }
    ));
    assert_eq!(homes(&state, &doc).await.len(), 2);

    sqlx::query("DELETE FROM documents WHERE id = $1")
        .bind(crate::db::id_to_uuid(doc))
        .execute(&pool)
        .await
        .unwrap();

    let left = |d: Id<Document>| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM updates WHERE document_id = $1")
                .bind(crate::db::id_to_uuid(d))
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    assert_eq!(left(doc).await, 0, "a plain delete left delta rows");
    assert_eq!(left(other).await, 1, "another document lost its rows");
}

/// `SRV-298`, audit `W404`: the store refuses a batch put. The error text
/// names no object key, so the warn line that logs it names no document.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_refused_batch_put_names_no_object_key(pool: sqlx::PgPool) {
    let base = test_app_state(pool.clone()).await;
    let state = with_s3(&base, offline_s3(Some("http://127.0.0.1:1")));
    let owner = create_test_user(&pool, "refused@ambre.app").await;
    let doc = create_test_document(&pool, owner, "prose").await;
    assert!(matches!(
        inline(&state, &doc, 1, &frame(1), INLINE_CAP).await,
        InlineInsert::Stored { .. }
    ));
    let refused = move_to_batch(&state, &doc, Some(Count::ZERO))
        .await
        .expect_err("the store refuses every connection");
    let text = refused.to_string();
    assert!(matches!(refused, AppError::S3(_)), "{text}");
    assert!(!text.contains(&doc.to_string()), "{text}");
}

/// `SRV-150`: a tail at its cap, in deltas or in bytes, takes no more, and
/// the delta is left for an object of its own.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_full_tail_takes_no_more_inline(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let (state, doc) = setup(pool, &stub).await;
    let cap = INLINE_CAP.deltas.to_i64_saturating();
    for seq in 1..=cap {
        let got = inline(&state, &doc, seq, &frame(seq), INLINE_CAP).await;
        assert!(
            matches!(got, InlineInsert::Stored { deltas, .. } if deltas == Count::<Deltas>::from_i64(seq))
        );
    }
    let full = inline(&state, &doc, cap + 1, &frame(cap + 1), INLINE_CAP).await;
    assert_eq!(full, InlineInsert::Full);
    assert_eq!(
        homes(&state, &doc).await.len(),
        usize::try_from(cap).unwrap()
    );

    let owner = create_test_user(&state.db, "bytes@ambre.app").await;
    let other = create_test_document(&state.db, owner, "prose").await;
    let small = InlineCap {
        deltas: Count::<Deltas>::new(100),
        bytes: Count::<Octets>::new(10),
    };
    assert!(matches!(
        inline(&state, &other, 1, &[0; 6], small).await,
        InlineInsert::Stored { .. }
    ));
    assert_eq!(
        inline(&state, &other, 2, &[0; 6], small).await,
        InlineInsert::Full
    );
}

/// `SRV-151`, `SRV-153`: a move takes the oldest deltas into one batch
/// object and keeps a quarter of the cap inline. Every number and every
/// frame stays as it was.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_move_takes_the_oldest_and_keeps_the_newest(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let (state, doc) = setup(pool, &stub).await;
    for seq in 1..=200 {
        inline(&state, &doc, seq, &frame(seq), INLINE_CAP).await;
    }
    assert_eq!(move_to_batch(&state, &doc, None).await.unwrap().get(), 136);

    let key = batch_key(
        &state.config.s3_env_prefix,
        &doc,
        ambre_core::Seq::<ambre_core::Relay>::new(1),
        ambre_core::Seq::<ambre_core::Relay>::new(136),
    );
    let rows = homes(&state, &doc).await;
    assert!(
        rows.iter()
            .take(136)
            .all(|(_, w, b)| !w && b.as_deref() == Some(key.as_str()))
    );
    assert!(rows.iter().skip(136).all(|(_, w, b)| *w && b.is_none()));
    let held: BTreeMap<i64, Vec<u8>> =
        decode_batch(&StoredPayload::new(stub.object(key.as_str()).unwrap()))
            .unwrap()
            .into_iter()
            .map(|(s, f)| (s.to_i64_saturating(), f.expose_bytes().to_vec()))
            .collect();
    let expected: BTreeMap<i64, Vec<u8>> = (1..=136).map(|s| (s, frame(s))).collect();
    assert_eq!(
        held, expected,
        "the batch holds each number and frame unchanged"
    );
}

/// The updates and the heap-only updates of `updates`, as the statistics of
/// the database read once they count `at_least` more updates than `since`.
/// A backend reports its counts once idle, about a second after its write.
async fn table_updates(state: &AppState, since: (i64, i64), at_least: i64) -> (i64, i64) {
    let mut counts = since;
    for _ in 0..150 {
        counts = sqlx::query_as(
            "SELECT n_tup_upd, n_tup_hot_upd FROM pg_stat_user_tables WHERE relname = 'updates'",
        )
        .fetch_one(&state.db)
        .await
        .unwrap();
        if counts.0 - since.0 >= at_least {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    (counts.0 - since.0, counts.1 - since.1)
}

/// The move clears the frame and names the batch without an index entry:
/// each moved row is a heap-only update. The tail count past the move
/// reads the kept deltas alone.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_move_is_a_heap_only_update(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let (state, doc) = setup(pool, &stub).await;
    // A sealed envelope of about a keystroke: a few hundred bytes.
    let sized = |seq: i64| {
        let mut f = frame(seq);
        f.resize(256, 0x5a);
        f
    };
    for seq in 1..=200 {
        inline(&state, &doc, seq, &sized(seq), INLINE_CAP).await;
    }
    let before = table_updates(&state, (0, 0), 0).await;
    assert_eq!(move_to_batch(&state, &doc, None).await.unwrap().get(), 136);

    let (updated, heap_only) = table_updates(&state, before, 136).await;
    assert_eq!(updated, 136, "the statistics count each moved row once");
    assert_eq!(heap_only, 136, "each move writes no index entry");

    let next = inline(&state, &doc, 201, &sized(201), INLINE_CAP).await;
    assert!(
        matches!(next, InlineInsert::Stored { deltas, .. } if deltas == Count::<Deltas>::new(65)),
        "the count past the move reads the 64 kept deltas and the new one: {next:?}"
    );
}

/// `SRV-150`: after a move, the next insert counts the rows still inline.
/// It counts none of the rows that point at a batch.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_tail_count_skips_the_moved_rows(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let (state, doc) = setup(pool, &stub).await;
    for seq in 1..=200 {
        inline(&state, &doc, seq, &frame(seq), INLINE_CAP).await;
    }
    assert_eq!(move_to_batch(&state, &doc, None).await.unwrap().get(), 136);
    let kept: i64 = (137..=200)
        .map(|s| frame(s).len())
        .sum::<usize>()
        .try_into()
        .unwrap();
    let next = frame(201);
    let got = inline(&state, &doc, 201, &next, INLINE_CAP).await;
    assert_eq!(
        got,
        InlineInsert::Stored {
            deltas: Count::<Deltas>::from_i64(65),
            bytes: Count::<Octets>::from_i64(kept + i64::try_from(next.len()).unwrap()),
        }
    );
}

/// `SRV-152`: a document idle past the delay has its whole tail moved, and
/// one written since keeps its own.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_idle_tail_moves_whole(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let (state, idle) = setup(pool, &stub).await;
    let owner = create_test_user(&state.db, "busy@ambre.app").await;
    let busy = create_test_document(&state.db, owner, "prose").await;
    for seq in 1..=5 {
        inline(&state, &idle, seq, &frame(seq), INLINE_CAP).await;
        inline(&state, &busy, seq, &frame(seq), INLINE_CAP).await;
    }
    sqlx::query(
        "UPDATE updates SET created_at = now() - interval '25 hours' WHERE document_id = $1",
    )
    .bind(crate::db::id_to_uuid(idle))
    .execute(&state.db)
    .await
    .unwrap();
    move_idle_tails(&state).await;

    assert!(
        homes(&state, &idle)
            .await
            .iter()
            .all(|(_, w, b)| !w && b.is_some())
    );
    assert!(
        homes(&state, &busy)
            .await
            .iter()
            .all(|(_, w, b)| *w && b.is_none())
    );
}

/// `SRV-154`: a trim drops a batch object once no row names it, and keeps
/// one that still holds a delta no snapshot covers.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_trim_drops_a_batch_only_once_no_row_names_it(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let (state, doc) = setup(pool, &stub).await;
    for seq in 1..=5 {
        inline(&state, &doc, seq, &frame(seq), INLINE_CAP).await;
    }
    move_to_batch(&state, &doc, Some(Count::ZERO))
        .await
        .unwrap();
    for seq in 6..=10 {
        inline(&state, &doc, seq, &frame(seq), INLINE_CAP).await;
    }
    move_to_batch(&state, &doc, Some(Count::ZERO))
        .await
        .unwrap();
    let older = batch_key(
        &state.config.s3_env_prefix,
        &doc,
        ambre_core::Seq::<ambre_core::Relay>::new(1),
        ambre_core::Seq::<ambre_core::Relay>::new(5),
    );
    let newer = batch_key(
        &state.config.s3_env_prefix,
        &doc,
        ambre_core::Seq::<ambre_core::Relay>::new(6),
        ambre_core::Seq::<ambre_core::Relay>::new(10),
    );
    assert_eq!(
        stub.keys(),
        [older.as_str().to_owned(), newer.as_str().to_owned()]
    );

    let snap = crate::db::create_snapshot(
        &state.db,
        &doc,
        ambre_core::id::Id::<ambre_core::id::Snapshot>::mint(),
        &ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([5u8; 32]),
        &ambre_core::ObjectKey::from("snap"),
        ambre_core::Seq::<ambre_core::Relay>::new(7),
        None,
    )
    .await
    .unwrap();
    crate::db::confirm_snapshot(
        &state.db,
        &doc,
        &snap,
        &crate::db::vouched_by(
            &ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([9u8; 32]),
        ),
    )
    .await
    .unwrap();
    assert_eq!(trim(&state).await.unwrap().get(), 7);
    assert_eq!(
        stub.keys(),
        [newer.as_str()],
        "the batch still naming 8 to 10 stays"
    );
}

/// `SRV-263`: a number names one delta of its document. A second delta
/// under a taken number is refused, inline or with an object of its own.
/// The same delta again stays one row, and another document reuses the
/// number freely.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_number_names_one_delta_of_its_document(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let (state, doc) = setup(pool, &stub).await;
    let snap = Id::<Snapshot>::mint();
    let seq = ambre_core::Seq::<ambre_core::Relay>::new(7);
    let clock = ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(1);
    let first = ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([5u8; 32]);
    let second = ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([6u8; 32]);
    let key = |doc, author| crate::db::NewUpdate {
        document_id: doc,
        author_pubkey: author,
        snapshot_id: &snap,
        clock,
        seq,
    };
    let wire = StoredPayload::new(frame(7));

    let stored = crate::db::insert_inline_update(&state.db, &key(&doc, &first), &wire, INLINE_CAP)
        .await
        .unwrap();
    assert!(matches!(stored, InlineInsert::Stored { .. }));
    let again = crate::db::insert_inline_update(&state.db, &key(&doc, &first), &wire, INLINE_CAP)
        .await
        .unwrap();
    assert!(
        matches!(again, InlineInsert::Stored { .. }),
        "a replayed delta is no conflict"
    );

    let inline =
        crate::db::insert_inline_update(&state.db, &key(&doc, &second), &wire, INLINE_CAP).await;
    assert!(inline.is_err(), "a second delta took number 7 inline");
    let object = crate::db::insert_update(
        &state.db,
        &crate::db::NewUpdate {
            document_id: &doc,
            author_pubkey: &second,
            snapshot_id: &snap,
            clock,
            seq,
        },
        &ambre_core::ObjectKey::new("updates/second".to_owned()),
        ambre_core::Count::<ambre_core::Octets>::new(0),
    )
    .await;
    assert!(
        object.is_err(),
        "a second delta took number 7 with an object"
    );
    assert_eq!(homes(&state, &doc).await, vec![(7, true, None)]);

    let owner = create_test_user(&state.db, "number@ambre.app").await;
    let other = create_test_document(&state.db, owner, "prose").await;
    let elsewhere =
        crate::db::insert_inline_update(&state.db, &key(&other, &second), &wire, INLINE_CAP)
            .await
            .unwrap();
    assert!(matches!(elsewhere, InlineInsert::Stored { .. }));
}

/// `SRV-274`: an insert of a delta takes no lock on its document row. A
/// row lock writes the locker into `xmax` of the row. The value stays
/// after the commit, so the inserts leave it as the creation left it.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_insert_locks_no_document_row(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let (state, doc) = setup(pool, &stub).await;
    let locker = || async {
        sqlx::query_scalar::<_, String>("SELECT xmax::text FROM documents WHERE id = $1")
            .bind(crate::db::id_to_uuid(doc))
            .fetch_one(&state.db)
            .await
            .unwrap()
    };
    let before = locker().await;

    let stored = inline(&state, &doc, 1, &frame(1), INLINE_CAP).await;
    assert!(matches!(stored, InlineInsert::Stored { .. }));
    let author = ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([6u8; 32]);
    crate::db::insert_update(
        &state.db,
        &crate::db::NewUpdate {
            document_id: &doc,
            author_pubkey: &author,
            snapshot_id: &Id::<Snapshot>::mint(),
            clock: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(1),
            seq: ambre_core::Seq::<ambre_core::Relay>::new(2),
        },
        &ambre_core::ObjectKey::new("updates/2".to_owned()),
        ambre_core::Count::<ambre_core::Octets>::new(0),
    )
    .await
    .unwrap();
    assert_eq!(homes(&state, &doc).await.len(), 2);
    assert_eq!(
        locker().await,
        before,
        "an insert, inline or with an object, locked its document row"
    );
}

/// `SRV-413`, audit `W643`: a store that stalls a batch put past the wait of
/// a delta gives the move up at that wait. The rows keep their frames, and
/// the connection of the move goes back to the pool.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_stalled_batch_put_gives_the_move_up_at_its_wait(pool: sqlx::PgPool) {
    use crate::s3::DELTA_PUT_TIMEOUT;
    let stub = S3Stub::spawn([]).await;
    let (state, doc) = setup(pool, &stub).await;
    for seq in 1..=2 {
        assert!(matches!(
            inline(&state, &doc, seq, &frame(seq), INLINE_CAP).await,
            InlineInsert::Stored { .. }
        ));
    }
    let key = batch_key(
        &state.config.s3_env_prefix,
        &doc,
        ambre_core::Seq::new(1),
        ambre_core::Seq::new(2),
    );
    stub.delay(key.as_str().to_owned(), DELTA_PUT_TIMEOUT * 3);
    let started = std::time::Instant::now();
    let given_up = move_to_batch(&state, &doc, Some(Count::ZERO)).await;
    let waited = started.elapsed();
    assert!(matches!(given_up, Err(AppError::S3(_))), "{given_up:?}");
    assert!(
        waited < DELTA_PUT_TIMEOUT + std::time::Duration::from_secs(1),
        "held {waited:?}"
    );
    let inline_left: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM updates WHERE document_id = $1 AND wire IS NOT NULL",
    )
    .bind(crate::db::id_to_uuid(doc))
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(inline_left, 2, "a given up move points no row at a batch");
}
