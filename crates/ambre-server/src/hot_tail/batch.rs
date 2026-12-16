// ambre-server/src/hot_tail/batch.rs
use super::*;

// The hot tail of deltas in the index, and the batch objects its overflow goes to.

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
pub(super) fn kept_after_move(
    tail: &[(ambre_core::Seq<ambre_core::Relay>, StoredPayload)],
) -> Count<Deltas> {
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
pub(super) fn encode_batch(
    frames: &[(ambre_core::Seq<ambre_core::Relay>, StoredPayload)],
) -> Result<StoredPayload, AppError> {
    StoredPayload::batch(frames).map_err(|e| AppError::Internal(format!("batch encode: {e}")))
}

/// Decodes a batch into its frames by number.
pub(super) fn decode_batch(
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
    let put = state
        .s3
        .put_object()
        .bucket(state.s3_bucket.as_str())
        .key(&key)
        .body(body.into_body())
        .send();
    // The transaction holds a connection of the pool across the put. So the
    // put takes the deadline of a delta, and a stalled store holds no pool
    // (`SRV-413`, audit `W643`).
    tokio::time::timeout(crate::s3::DELTA_PUT_TIMEOUT, put)
        .await
        .map_err(|_| AppError::S3(crate::error::FaultText::bare("batch put timed out")))?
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
