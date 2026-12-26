//! A background task drains the pending deltas of each document into one
//! batch object, under a lock per document. A sweep now and then marks a
//! list no dirty mark names.

use super::*;

/// Background task that periodically flushes pending deltas from Redis to S3.
///
/// Runs once per Axum instance, every 15 seconds. The work list is the
/// `flush:dirty` SET, the documents that actually have unflushed deltas,
/// which a relay marked as it queued a delta. The common path is therefore O(dirty
/// docs), instead of an O(keyspace) `SCAN doc:{*}:pending` every cycle. A full
/// SCAN reconciliation runs only occasionally, and on the first cycle, seeding
/// the set on upgrade. It re-marks any pending key missing from the set, so no
/// acknowledged delta can be stranded by a lost marker.
///
/// A cycle that panics is lost alone, and the next cycle runs (`SRV-101`). A
/// document's flush already runs on a task of its own, so its panic ends that
/// document's flush and nothing else.
pub async fn global_s3_flusher(state: crate::state::AppState) -> ! {
    // One full-keyspace reconciliation every RECONCILE_EVERY cycles (~5 min at a
    // 15 s cycle). Cycle 0 reconciles first, seeding the dirty set from any
    // pre-existing pending lists on a fresh deploy/upgrade.
    const RECONCILE_EVERY: ambre_core::Count<FlushCycles> = ambre_core::Count::new(20);
    let mut cycle = ambre_core::Count::<FlushCycles>::ZERO;

    loop {
        let kind = if cycle.is_zero() {
            Cycle::Reconciling
        } else {
            Cycle::Plain
        };
        cycle = Some(cycle.incremented())
            .filter(|next| *next < RECONCILE_EVERY)
            .unwrap_or_default();
        crate::supervise::contained("flusher cycle", flush_cycle(&state, kind)).await;
    }
}

/// Whether a flusher cycle starts with the reconciliation of the dirty set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cycle {
    /// The reconciliation is due: the cycle runs it first.
    Reconciling,
    /// The cycle only flushes.
    Plain,
}

/// One flusher cycle: the reconciliation when it is due, the wait, then every
/// dirty document's flush and the pass over unfinished deletes.
async fn flush_cycle(state: &crate::state::AppState, kind: Cycle) {
    if kind == Cycle::Reconciling {
        reconcile_dirty_set(state).await;
    }

    tokio::time::sleep(Duration::from_secs(15)).await;

    let keys = match crate::redis_ops::dirty_pending_keys(&state.redis).await {
        Ok(keys) => keys,
        Err(e) => {
            tracing::error!("flusher dirty-set read failed: {e}");
            return;
        }
    };

    let tasks: Vec<_> = keys
        .into_iter()
        .map(|key| {
            let state = state.clone();
            tokio::spawn(async move { flush_doc_pending(&state, &key).await })
        })
        .collect();
    futures_util::future::join_all(tasks).await;

    crate::deletion::finish_deletions(state).await;
    crate::retention::delete_expired(state).await;
    crate::sessions::purge_expired(state).await;
    crate::trash::erase_overdue(state).await;
    crate::account::finish_erasures(state).await;
}

/// How long the per-document flush lock lives. It comfortably exceeds one
/// flush; if the holder dies mid-flush the lock expires and the next cycle
/// retries.
pub(super) const FLUSH_LOCK_TTL: TimeSpan<Sec> = TimeSpan::<Sec>::new(60);

/// Re-marks every existing pending list in the dirty set via a keyspace SCAN.
/// Bounds the SCAN to a low frequency. A pending list which somehow missed its
/// `SADD` is still eventually flushed, rather than stranded. That covers an
/// upgrade from before the dirty-set existed, or a crash between RPUSH and
/// SADD.
///
/// A SCAN reads the one node it runs on. On a cluster each primary holds a
/// part of the keyspace, so the sweep runs one SCAN per primary (`SRV-255`).
pub(crate) async fn reconcile_dirty_set(state: &crate::state::AppState) {
    let nodes = match crate::redis_ops::primaries(&state.redis).await {
        Ok(nodes) => nodes,
        Err(e) => {
            tracing::error!("flusher reconcile: primaries unknown: {e}");
            return;
        }
    };
    for node in &nodes {
        reconcile_node(state, node).await;
    }
}

/// The sweep of one node: it marks every pending list the node holds. The
/// mark goes through the client of the relay, which routes it to its slot.
async fn reconcile_node(state: &crate::state::AppState, node: &rustis::client::Client) {
    let mut cursor = 0u64;
    loop {
        // The braces are literal in a SCAN pattern: they match the hash tag.
        let opts = ScanOptions::default()
            .match_pattern("doc:{*}:pending")
            .count(100);
        let result: Result<(u64, Vec<String>), _> = node.scan(cursor, opts).await;
        let (next_cursor, keys) = match result {
            Ok((c, keys)) => (c, keys),
            Err(e) => {
                tracing::error!("flusher reconcile SCAN failed: {e}");
                return;
            }
        };
        for key in keys.iter().filter_map(|text| PendingKey::parse(text)) {
            // The list keeps its entries: the next sweep tries the mark
            // again, and an operator sees the delay (`SRV-262`).
            if let Err(e) = crate::redis_ops::mark_pending_dirty(&state.redis, &key).await {
                tracing::error!(error = %e, "flusher reconcile: mark dirty failed");
                crate::metrics::failed(crate::metrics::Failure::DirtyMark);
            }
        }
        cursor = next_cursor;
        if cursor == 0 {
            return;
        }
    }
}

/// Drains the pending list of a single document and uploads entries to S3.
///
/// The whole drain is serialized per document by a Redis lock. The flusher runs
/// once per server instance. Without the lock two instances could `LRANGE` the
/// same list, both upload, then both `LTRIM` the front by their own count. That
/// trims away deltas a client `RPUSH`ed during the window, a durable loss of an
/// already-sequenced, acknowledged delta. A losing instance simply skips this
/// document; the next 15 s cycle picks it up. The client write path never takes
/// this lock, so collaboration latency is unaffected.
async fn flush_doc_pending(state: &crate::state::AppState, pending_key: &PendingKey) {
    let lock_key = DocKey::<FlushLock>::of(&pending_key.document());
    let token = crate::redis_ops::LockToken::fresh();
    match crate::redis_ops::try_acquire_flush_lock(&state.redis, &lock_key, &token, FLUSH_LOCK_TTL)
        .await
    {
        Ok(true) => {}
        Ok(false) => return,
        Err(e) => {
            tracing::error!(error = %e, "flush: lock acquire failed");
            return;
        }
    }

    flush_doc_pending_locked(state, pending_key).await;

    // Drop the dirty marker iff the list fully drained (atomic LLEN-then-SREM).
    // A transient S3 failure leaves entries, so LLEN > 0 keeps the marker and the
    // document is revisited next cycle. Done under the lock so a losing instance
    // never clears a marker for a list it did not drain.
    if let Err(e) = crate::redis_ops::clear_pending_dirty_if_empty(&state.redis, pending_key).await
    {
        tracing::warn!(error = %e, "flush: clear dirty marker failed");
    }

    if let Err(e) = crate::redis_ops::release_flush_lock(&state.redis, &lock_key, &token).await {
        tracing::warn!(error = %e, "flush: lock release failed");
    }
}

/// Drain body, run under the per-document flush lock held by [`flush_doc_pending`].
async fn flush_doc_pending_locked(state: &crate::state::AppState, pending_key: &PendingKey) {
    let entries = match crate::redis_ops::pending_entries(&state.redis, pending_key).await {
        Ok(entries) => entries,
        Err(e) => {
            tracing::error!(error = %e, "flush: lrange failed");
            return;
        }
    };

    if entries.is_empty() {
        return;
    }

    // The document whose dead-letter list takes the permanently-bad entries
    // (malformed JSON / base64).
    let mut sink = S3Sink {
        state,
        document: pending_key.document(),
    };
    let processed = drain_front(pending_key, &entries, &mut sink).await;

    if processed > Count::<DrainedEntries>::ZERO {
        let start = isize::try_from(processed.get()).unwrap_or(isize::MAX);
        let _: Result<(), _> = state.redis.ltrim(pending_key.as_str(), start, -1).await;
    }
}

/// The objects one delete of a prefix removed.
pub enum DeletedObjects {}

impl ambre_core::NarrowCount for DeletedObjects {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("DeletedObjects");
}

/// The flush cycles since the last full reconciliation of the keyspace.
pub enum FlushCycles {}

impl ambre_core::NarrowCount for FlushCycles {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("FlushCycles");
}

/// The pending entries one drain stored or dead-lettered, from the front
/// of the list: the start index of its trim.
pub enum DrainedEntries {}

impl ambre_core::NarrowCount for DrainedEntries {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ProcessedCount");
}

/// Where a drain sends each pending entry: the store, or the dead letters.
pub(super) trait DrainSink {
    /// Stores one delta under its object key. An error is retryable.
    fn store(
        &mut self,
        s3_key: &ambre_core::ObjectKey,
        wire: StoredPayload,
    ) -> impl Future<Output = Result<(), String>> + Send;
    /// Keeps an entry that will never parse where an operator can read it.
    fn dead_letter(&mut self, entry: &StoredPayload) -> impl Future<Output = ()> + Send;
}

/// The production sink: the object store, and the document's dead letters.
struct S3Sink<'a> {
    state: &'a crate::state::AppState,
    document: Id<Document>,
}

impl DrainSink for S3Sink<'_> {
    async fn store(
        &mut self,
        s3_key: &ambre_core::ObjectKey,
        wire: StoredPayload,
    ) -> Result<(), String> {
        self.state
            .s3
            .put_object()
            .bucket(self.state.s3_bucket.as_str())
            .key(s3_key)
            .body(wire.into_body())
            .send()
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    async fn dead_letter(&mut self, entry: &StoredPayload) {
        let _ = crate::redis_ops::push_poison_entry(&self.state.redis, &self.document, entry).await;
    }
}

/// Walks the pending entries from the front and returns how many it finished
/// with: stored, or dead-lettered as permanently unreadable (`SRV-035`).
///
/// The count is the exact `ltrim` start index, so it tracks both outcomes. It
/// stops at the first failed store, which the next cycle retries. The trim
/// therefore never removes an entry that was neither stored nor dead-lettered.
pub(super) async fn drain_front(
    pending_key: &PendingKey,
    entries: &[StoredPayload],
    sink: &mut impl DrainSink,
) -> Count<DrainedEntries> {
    let mut processed = Count::<DrainedEntries>::ZERO;
    for entry in entries {
        // An entry carries `update_b64`, the E2EE ciphertext, and a
        // `StoredPayload` cannot be logged. Only routing metadata (redis key,
        // byte length, and once parsed the s3_key / seq) is surfaced (C1).
        //
        // Resolve the routing fields. Any structural defect is a permanent
        // poison entry that will never parse, so dead-letter it and advance
        // past it rather than blocking the queue forever.
        let Some((seq, s3_key, update_wire)) = entry.read_pending() else {
            tracing::debug!(key = %pending_key, "flush: a poison entry");
            tracing::error!(
                seq = entry.pending_seq().map_or(0, |s| s.get()),
                entry_len = entry.len(),
                reason = "malformed json / missing fields / bad base64",
                "flush: dead-lettering poison entry"
            );
            sink.dead_letter(entry).await;
            processed = processed.incremented();
            continue;
        };

        match sink.store(&s3_key, update_wire).await {
            Ok(()) => {
                tracing::debug!(s3_key = %s3_key, seq = seq.get(), "flushed delta to S3");
                processed = processed.incremented();
            }
            Err(e) => {
                // Transient (retryable) failure: stop here so the front trim
                // keeps this entry and everything after it for the next cycle.
                tracing::error!(seq = seq.get(), error = %e, "flush: S3 upload failed, will retry");
                break;
            }
        }
    }
    processed
}
