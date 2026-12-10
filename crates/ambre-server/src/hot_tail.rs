// ambre-server/src/hot_tail.rs
// The hot tail of deltas in the index, and the batch objects its overflow goes to.

use std::collections::{BTreeMap, HashMap};

use ambre_core::id::{Document, Id};
use ambre_core::{Count, Octets};

use crate::db::{Deltas, InlineCap};
use crate::error::AppError;
use crate::payload::StoredPayload;
use crate::state::AppState;
use ambre_core::{Sec, TimeSpan};

/// A delta whose sealed envelope is under this size lives in its index row
/// (`ambre-spec-budgets.md`, the inline delta size row).
pub const INLINE_DELTA_MAX_SIZE: Count<Octets> = Count::<Octets>::new(64 * 1024);

/// The most a document holds inline (`ambre-spec-budgets.md`, the inline
/// deltas per document row; `SRV-150`).
pub const INLINE_CAP: InlineCap = InlineCap {
    deltas: Count::<Deltas>::new(256),
    bytes: Count::<Octets>::new(256 * 1024),
};

/// How long a document goes without a write before its whole tail moves out
/// (`ambre-spec-budgets.md section 8`; `SRV-152`).
pub const IDLE_AFTER: TimeSpan<Sec> = TimeSpan::<Sec>::new(24 * 3600);

/// How many idle documents one pass moves.
const IDLE_PASS_LIMIT: ambre_core::Bounded<crate::db::QueryLimit> =
    ambre_core::Bounded::<crate::db::QueryLimit>::of::<100>();

/// Whether a tail of `deltas` rows and `bytes` bytes should move now. The move
/// starts at three quarters of the cap, so a write rarely meets a full tail.
pub fn past_watermark(deltas: Count<Deltas>, bytes: Count<Octets>) -> bool {
    let mark = INLINE_CAP.three_quarters();
    deltas >= mark.deltas || bytes >= mark.bytes
}

/// How many of the newest frames of `tail` stay inline after a move. It is at
/// most a quarter of the cap, in deltas and in bytes alike.
fn kept_after_move(tail: &[(ambre_core::Seq<ambre_core::Relay>, StoredPayload)]) -> Count<Deltas> {
    let quarter = INLINE_CAP.quarter();
    let mut kept = Count::<Deltas>::new(0);
    let mut bytes = Count::<Octets>::new(0);
    for (_, wire) in tail.iter().rev() {
        let next = bytes.plus(Count::<Octets>::of(wire.len()));
        if kept.incremented() > quarter.deltas || next > quarter.bytes {
            break;
        }
        kept = kept.incremented();
        bytes = next;
    }
    kept
}

/// The object a batch of deltas is stored under, named by its first and last
/// numbers. It sits under the document's prefix, so a delete sweeps it.
pub fn batch_key(
    env_prefix: &crate::s3::StoreText<crate::s3::EnvPrefix>,
    document_id: &Id<Document>,
    first: ambre_core::Seq<ambre_core::Relay>,
    last: ambre_core::Seq<ambre_core::Relay>,
) -> ambre_core::ObjectKey {
    ambre_core::ObjectKey::new(format!(
        "{env_prefix}/documents/{document_id}/batches/{:010}-{:010}",
        first.get(),
        last.get()
    ))
}

/// Encodes a batch: each delta's number and its sealed envelope, unchanged
/// (`SRV-153`).
fn encode_batch(
    frames: &[(ambre_core::Seq<ambre_core::Relay>, StoredPayload)],
) -> Result<StoredPayload, AppError> {
    StoredPayload::batch(frames).map_err(|e| AppError::Internal(format!("batch encode: {e}")))
}

/// Decodes a batch into its frames by number.
fn decode_batch(
    batch: &StoredPayload,
) -> Result<BTreeMap<ambre_core::Seq<ambre_core::Relay>, StoredPayload>, AppError> {
    batch
        .unbatch()
        .map_err(|e| AppError::Internal(format!("batch decode: {e}")))
}

/// Moves the oldest inline deltas of a document into one batch object, and
/// points their rows at it (`SRV-151`). The newest `keep` stay, or a quarter of
/// the cap when `keep` is `None`. Returns how many moved: none when the tail is
/// short, or when another move holds it.
///
/// The rows stay locked while the object is written, so a trim waits for the
/// move. A move whose commit fails leaves its object behind, unnamed, until
/// the document is deleted.
pub async fn move_to_batch(
    state: &AppState,
    document_id: &Id<Document>,
    keep: Option<Count<Deltas>>,
) -> Result<Count<Deltas>, AppError> {
    let mut tx = state.db.begin().await?;
    let Some(tail) = crate::db::lock_inline_tail(&mut tx, document_id).await? else {
        return Ok(Count::ZERO);
    };
    let keep = keep.unwrap_or_else(|| kept_after_move(&tail));
    let take = Count::<Deltas>::of(tail.len()).minus(keep);
    let take = usize::try_from(take.get()).unwrap_or(usize::MAX);
    let Some(moved) = tail.get(..take).filter(|m| !m.is_empty()) else {
        return Ok(Count::ZERO);
    };
    let (Some((first, _)), Some((last, _))) = (moved.first(), moved.last()) else {
        return Ok(Count::ZERO);
    };
    let key = batch_key(&state.config.s3_env_prefix, document_id, *first, *last);
    let body = encode_batch(moved)?;
    state
        .s3
        .put_object()
        .bucket(state.s3_bucket.as_str())
        .key(&key)
        .body(body.into_body())
        .send()
        .await
        // The key names the document, and the caller logs this error at warn,
        // so the text carries the store's cause alone (`ZK-030`, `SRV-298`).
        .map_err(|e| AppError::S3(crate::error::FaultText::of("batch put", e)))?;
    let seqs: Vec<ambre_core::Seq<ambre_core::Relay>> = moved.iter().map(|(seq, _)| *seq).collect();
    crate::db::point_rows_at_batch(&mut tx, document_id, &seqs, &key).await?;
    tx.commit().await?;
    Ok(Count::of(seqs.len()))
}

/// Starts a move off the write path. A failure is logged, and the next write
/// past the watermark starts another.
pub fn spawn_move(state: &std::sync::Arc<AppState>, document_id: Id<Document>) {
    let state = std::sync::Arc::clone(state);
    tokio::spawn(async move {
        if let Err(e) = move_to_batch(&state, &document_id, None).await {
            tracing::warn!(error = %e, "inline tail move failed");
        }
    });
}

/// Moves the whole tail of every document idle past the delay (`SRV-152`).
pub async fn move_idle_tails(state: &AppState) {
    let idle = match crate::db::idle_inline_documents(&state.db, IDLE_AFTER, IDLE_PASS_LIMIT).await
    {
        Ok(idle) => idle,
        Err(e) => {
            tracing::error!("idle tails read failed: {e}");
            return;
        }
    };
    for doc in idle {
        if let Err(e) = move_to_batch(state, &doc, Some(Count::ZERO)).await {
            tracing::warn!(error = %e, "idle tail move failed");
        }
    }
}

/// Trims the delta index, then deletes each batch object no row names any more
/// (`SRV-039`, `SRV-154`). A batch whose delete fails stays, unnamed, until the
/// document is deleted.
pub async fn trim(state: &AppState) -> Result<Count<Deltas>, AppError> {
    let trim = crate::db::purge_superseded_updates(&state.db).await?;
    for key in &trim.batch_keys {
        if let Err(e) = state
            .s3
            .delete_object()
            .bucket(state.s3_bucket.as_str())
            .key(key)
            .send()
            .await
        {
            tracing::warn!(error = %e, "trimmed batch delete failed");
        }
    }
    Ok(trim.rows)
}

/// The batch objects one replay has fetched, each fetched once (`SRV-155`).
#[derive(Default)]
pub struct BatchCache {
    held:
        HashMap<ambre_core::ObjectKey, BTreeMap<ambre_core::Seq<ambre_core::Relay>, StoredPayload>>,
}

impl BatchCache {
    /// Fetches, together, every batch a page of rows names and the cache does
    /// not hold. A batch that fails to load stays out, and its deltas read as
    /// missing.
    pub async fn load(&mut self, state: &AppState, rows: &[crate::db::UpdateRow]) {
        let mut wanted: Vec<&ambre_core::ObjectKey> = rows
            .iter()
            .filter_map(|r| r.batch_key.as_ref())
            .filter(|k| !self.held.contains_key(*k))
            .collect();
        wanted.sort_unstable();
        wanted.dedup();
        let fetches = wanted.into_iter().map(|key| async move {
            let got = crate::s3::fetch_object(&state.s3, &state.s3_bucket, key).await;
            (key, got)
        });
        for (key, got) in futures_util::future::join_all(fetches).await {
            match got.map(|bytes| bytes.map(|b| decode_batch(&b))) {
                Ok(Some(Ok(frames))) => {
                    self.held.insert(key.clone(), frames);
                }
                Ok(Some(Err(e))) | Err(e) => {
                    tracing::error!(error = %e, "replay: batch read failed")
                }
                Ok(None) => tracing::error!("replay: batch object missing"),
            }
        }
    }

    /// The frame of delta `seq` in batch `key`, when the batch is held.
    pub fn frame(
        &self,
        key: &ambre_core::ObjectKey,
        seq: ambre_core::Seq<ambre_core::Relay>,
    ) -> Option<StoredPayload> {
        self.held.get(key)?.get(&seq).cloned()
    }

    /// Forgets every batch whose last delta is at or below `seq`: a replay goes
    /// forward, so it never needs one again.
    pub fn forget_through(&mut self, seq: ambre_core::Seq<ambre_core::Relay>) {
        self.held
            .retain(|_, frames| frames.last_key_value().is_some_and(|(last, _)| *last > seq));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tail(n: usize, size: usize) -> Vec<(ambre_core::Seq<ambre_core::Relay>, StoredPayload)> {
        (1..=n)
            .map(|s| {
                (
                    ambre_core::Seq::<ambre_core::Relay>::new(u64::try_from(s).unwrap()),
                    StoredPayload::new(vec![0u8; size]),
                )
            })
            .collect()
    }

    /// `SRV-151`: the move starts at three quarters of the count or the bytes.
    #[test]
    fn a_move_starts_at_three_quarters_of_either_bound() {
        assert!(!past_watermark(
            Count::<Deltas>::new(191),
            Count::<Octets>::new(0)
        ));
        assert!(past_watermark(
            Count::<Deltas>::new(192),
            Count::<Octets>::new(0)
        ));
        assert!(!past_watermark(
            Count::<Deltas>::new(1),
            Count::<Octets>::new(192 * 1024 - 1)
        ));
        assert!(past_watermark(
            Count::<Deltas>::new(1),
            Count::<Octets>::new(192 * 1024)
        ));
    }

    /// `SRV-151`: a move keeps the newest quarter of either bound inline.
    #[test]
    fn a_move_keeps_a_quarter_of_the_cap() {
        assert_eq!(kept_after_move(&tail(200, 10)).get(), 64);
        assert_eq!(kept_after_move(&tail(200, 16 * 1024)).get(), 4);
        assert_eq!(kept_after_move(&tail(3, 10)).get(), 3);
    }

    /// `SRV-153`: a batch decodes to the numbers and frames it was built from.
    #[test]
    fn a_batch_keeps_each_number_and_frame() {
        let frames = vec![(3, vec![1, 2]), (7, vec![]), (9, vec![5; 300])];
        let sealed: Vec<(ambre_core::Seq<ambre_core::Relay>, StoredPayload)> = frames
            .iter()
            .map(|(s, f)| {
                (
                    ambre_core::Seq::<ambre_core::Relay>::new(*s),
                    StoredPayload::new(f.clone()),
                )
            })
            .collect();
        let back = decode_batch(&encode_batch(&sealed).unwrap()).unwrap();
        let back: Vec<(u64, Vec<u8>)> = back
            .into_iter()
            .map(|(s, f)| (s.get(), f.expose_bytes().to_vec()))
            .collect();
        assert_eq!(back, frames);
    }
}

// The load run of the delta index's write cost, by hand (`write_cost.rs`).
#[cfg(test)]
mod write_cost;

// The tail, the move, the idle pass and the trim, read back from the register
// and from an in-process object store. Each test needs Postgres and Redis.
#[cfg(test)]
mod db_tests {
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
                clock: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(
                    2,
                ),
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
            ambre_core::Count::<ambre_core::Octets>::new(0),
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

        let stored =
            crate::db::insert_inline_update(&state.db, &key(&doc, &first), &wire, INLINE_CAP)
                .await
                .unwrap();
        assert!(matches!(stored, InlineInsert::Stored { .. }));
        let again =
            crate::db::insert_inline_update(&state.db, &key(&doc, &first), &wire, INLINE_CAP)
                .await
                .unwrap();
        assert!(
            matches!(again, InlineInsert::Stored { .. }),
            "a replayed delta is no conflict"
        );

        let inline =
            crate::db::insert_inline_update(&state.db, &key(&doc, &second), &wire, INLINE_CAP)
                .await;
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
                clock: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(
                    1,
                ),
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
}
