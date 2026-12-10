//! Each document holds a list of deltas until a flush writes them to the
//! object store. A dirty set names each list to flush, a dead-letter list
//! keeps what failed, and a lock holds one flusher per document.

use super::*;

/// Appends a delta entry to the pending list for this document. An older
/// relay queued each large delta this way. A relay now writes the object on
/// the write path (`SRV-307`). Only the tests call it now. They seed the
/// lists that the flush and the replay still serve.
///
/// The entry is a JSON blob `{ seq, s3_key, update_b64 }` carrying the full
/// sealed Update wire. The global S3 flusher picks it up every 15 seconds
/// and uploads it to S3. The same bytes are replayed verbatim on reconnect.
///
/// A document being deleted takes no entry, and the call is refused as not
/// found. An update in flight cannot recreate the list the delete purged
/// (`SRV-017`).
///
/// # Errors
///
/// The push itself failed: the list does not hold the delta. A dirty mark
/// that fails after the push is no error: it comes back as
/// [`Queued::MarkMissed`].
#[cfg(test)]
pub async fn append_pending_delta(
    redis: &Client,
    document_id: &Id<Document>,
    seq: ambre_core::Seq<ambre_core::Relay>,
    s3_key: &ambre_core::ObjectKey,
    update_wire: &StoredPayload,
) -> Result<Queued, AppError> {
    let key = PendingKey::of(document_id);
    // Store the FULL sealed Update wire (ciphertext + nonce + public_data +
    // commitment + signature), not just the ciphertext. A reconnecting or
    // cross-device client replays these verbatim, and needs every field to
    // decrypt and verify. The flusher persists the same bytes to S3.
    let entry = StoredPayload::pending_entry(seq, s3_key, update_wire);
    // The script names the keys of the document alone: the tombstone check and
    // the RPUSH, which answers the new length of the list. The dirty set is a
    // key of another slot, so its SADD is a command of its own (`SRV-253`).
    //
    // The SADD runs after the RPUSH, and only when the list was empty before
    // it. The push that filled a list set its mark. `clear_pending_dirty_if_empty`
    // sets it again for a list it finds not empty. So one SADD per drained
    // list, not per delta.
    // A relay that dies between the RPUSH and the SADD leaves the list
    // unmarked, and the reconciling sweep of the flusher finds it.
    const LUA: &str = r#"
if redis.call('EXISTS', KEYS[2]) == 1 then
    return redis.error_reply('DOCUMENT_GONE')
end
return redis.call('RPUSH', KEYS[1], ARGV[1])
"#;
    let gone_key = DocKey::<Gone>::of(document_id);
    let length: i64 = redis
        .eval::<i64>(
            LUA,
            [key.as_str(), gone_key.as_str()],
            [RefBulkString::new(entry.expose_bytes())],
        )
        .await
        .map_err(|e| store_refusal(&e.to_string(), "pending push failed"))?;
    if length != 1 {
        return Ok(Queued::Marked);
    }
    // The entry is queued: a failed mark delays its flush until the next
    // sweep, and loses nothing. So the failure is no `Err`, which the caller
    // would answer by a dead letter of a delta the list already holds. The
    // store may not log it (`SRV-001`), so it hands it to the caller.
    Ok(match mark_pending_dirty(redis, &key).await {
        Ok(()) => Queued::Marked,
        Err(_) => Queued::MarkMissed,
    })
}

/// What became of the dirty mark of a delta the pending list took.
///
/// The list holds the delta under both variants.
#[cfg(test)]
#[must_use]
#[derive(Debug)]
pub enum Queued {
    /// The dirty set names the list: the next flusher cycle visits it.
    Marked,
    /// The dirty set refused the mark of a list the push had just filled.
    MarkMissed,
}

/// RPUSHes `entry` onto a document's dead-letter list unless its tombstone
/// exists. The flusher and the write path use it, so neither recreates a
/// purged list.
async fn guarded_rpush(
    redis: &Client,
    list_key: &DocKey<DeadLetter>,
    gone_key: &DocKey<Gone>,
    entry: &StoredPayload,
) -> Result<(), AppError> {
    const LUA: &str = r#"
if redis.call('EXISTS', KEYS[2]) == 1 then
    return redis.error_reply('DOCUMENT_GONE')
end
return redis.call('RPUSH', KEYS[1], ARGV[1])
"#;
    let _: i64 = redis
        .eval::<i64>(
            LUA,
            [list_key.as_str(), gone_key.as_str()],
            [RefBulkString::new(entry.expose_bytes())],
        )
        .await
        .map_err(|e| store_refusal(&e.to_string(), "guarded push failed"))?;
    Ok(())
}

/// Dead-letters a poison pending entry the flusher found, unless the document
/// is being deleted.
pub async fn push_poison_entry(
    redis: &Client,
    document_id: &Id<Document>,
    entry: &StoredPayload,
) -> Result<(), AppError> {
    guarded_rpush(
        redis,
        &DocKey::<DeadLetter>::of(document_id),
        &DocKey::<Gone>::of(document_id),
        entry,
    )
    .await
}

/// The entries of a pending list, front first.
pub async fn pending_entries(
    redis: &Client,
    pending_key: &PendingKey,
) -> Result<Vec<StoredPayload>, AppError> {
    let entries: Vec<String> = redis
        .lrange(pending_key.as_str(), 0, -1)
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("pending lrange failed", e)))?;
    Ok(entries
        .into_iter()
        .map(|entry| StoredPayload::new(entry.into_bytes()))
        .collect())
}

/// Records `pending_key` in the dirty set so the flusher will visit it.
pub async fn mark_pending_dirty(redis: &Client, pending_key: &PendingKey) -> Result<(), AppError> {
    use rustis::commands::SetCommands;
    redis
        .sadd(FlushDirtySet.as_str(), [pending_key.as_str()])
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("mark pending dirty", e)))?;
    Ok(())
}

/// Returns the pending keys currently marked dirty (the flusher's work list).
/// A member this relay never writes names no list to flush, and is skipped.
pub async fn dirty_pending_keys(redis: &Client) -> Result<Vec<PendingKey>, AppError> {
    use rustis::commands::SetCommands;
    let members: Vec<String> = redis
        .smembers(FlushDirtySet.as_str())
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("dirty pending keys", e)))?;
    Ok(members
        .iter()
        .filter_map(|member| PendingKey::parse(member))
        .collect())
}

/// Clears `pending_key` from the dirty set, but keeps it there when its
/// pending list is not empty. Run after a drain.
///
/// The dirty set and the list sit in two slots, so no script may read one and
/// write the other (`SRV-253`). Three commands run in this order instead:
/// SREM the mark, read LLEN, and SADD the mark again when the list holds an
/// entry. An append RPUSHes before it SADDs. So an append whose RPUSH lands
/// after the LLEN finds an empty list, and SADDs after the SREM. One whose
/// RPUSH lands before the LLEN makes the LLEN count it, and the mark is set
/// again. Either way an acknowledged delta is never left unmarked.
pub async fn clear_pending_dirty_if_empty(
    redis: &Client,
    pending_key: &PendingKey,
) -> Result<(), AppError> {
    use rustis::commands::SetCommands;
    let _: usize = redis
        .srem(FlushDirtySet.as_str(), [pending_key.as_str()])
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("clear pending dirty", e)))?;
    let length: usize = redis
        .llen(pending_key.as_str())
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("clear pending dirty", e)))?;
    if length > 0 {
        mark_pending_dirty(redis, pending_key).await?;
    }
    Ok(())
}

/// Pushes a delta whose index row could not be written onto a dead-letter
/// list (`doc:{id}:deadletter`). An operator can then inspect and replay it
/// (H1).
///
/// The index row is the only path a replay reads. Without a dead-letter the
/// seq is silently lost from the durable index, after it has already been
/// assigned and acknowledged. The list is never trimmed automatically; it is
/// an operator signal, not a hot path.
pub async fn push_dead_letter(
    redis: &Client,
    document_id: &Id<Document>,
    seq: ambre_core::Seq<ambre_core::Relay>,
    s3_key: &ambre_core::ObjectKey,
    update_wire: &StoredPayload,
) -> Result<(), AppError> {
    guarded_rpush(
        redis,
        &DocKey::<DeadLetter>::of(document_id),
        &DocKey::<Gone>::of(document_id),
        &StoredPayload::pending_entry(seq, s3_key, update_wire),
    )
    .await
}

/// Loads the whole pending list of a document into a `seq -> full Update wire`
/// map in ONE round-trip.
///
/// Deltas live in `doc:{id}:pending` until the background flusher uploads them
/// to S3 and trims the list. A replay requested before the flush finds them here
/// rather than in S3, so the two stores together cover every seq.
///
/// Replay resolves each missed seq from S3 first and falls back to a still-
/// pending delta. Doing that fallback with a per-seq lookup issued one full
/// `LRANGE` for EACH missed seq, inside the concurrent fan-out. Each one
/// re-parsed the entire list as JSON. That is O(N^2) on the pre-flush window.
/// Loading the list once turns every fallback into a map lookup.
pub async fn get_pending_deltas_map(
    redis: &Client,
    document_id: &Id<Document>,
) -> Result<std::collections::HashMap<ambre_core::Seq<ambre_core::Relay>, StoredPayload>, AppError>
{
    let entries = pending_entries(redis, &PendingKey::of(document_id)).await?;
    let mut map = std::collections::HashMap::with_capacity(entries.len());
    for entry in &entries {
        // An entry that names no number cannot answer a replay.
        if let (Some(seq), Some((_, _, wire))) = (entry.pending_seq(), entry.read_pending()) {
            map.insert(seq, wire);
        }
    }
    Ok(map)
}

/// The value a lock holder writes into its lock key. A release compares it, so a
/// holder drops only the lock it took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockToken(pub(super) String);

impl LockToken {
    /// A token no other holder shares: a random UUID.
    pub fn fresh() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }

    /// The token text, as the lock key stores it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Tries to acquire the per-document flush lock (`SET lock_key token NX EX ttl`).
///
/// Returns `true` if this caller now holds the lock. The background S3 flusher
/// runs once per server instance. Without this lock two instances can `LRANGE`
/// the same pending list, both upload, then both `LTRIM` the front by their own
/// processed count. Deltas `RPUSH`ed by clients during the flush window sit at
/// the tail, and get trimmed away by the second, stale `LTRIM`. That is a durable
/// loss of an already-sequenced, already-acknowledged delta; serializing the
/// flush per document closes that race. The write path (`RPUSH` in
/// `handle_update`) never touches this lock, so collaborators are unaffected.
pub async fn try_acquire_flush_lock(
    redis: &Client,
    lock_key: &DocKey<FlushLock>,
    token: &LockToken,
    ttl: TimeSpan<Sec>,
) -> Result<bool, AppError> {
    let ttl = ttl.get().to_string();
    let res: Option<String> = redis
        .eval::<Option<String>>(
            ACQUIRE_LUA,
            [lock_key.as_str()],
            [token.as_str(), ttl.as_str()],
        )
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("flush lock acquire", e)))?;
    Ok(res.is_some())
}

/// `SET key token NX EX ttl`: the key is set only when it stands unset.
pub(super) const ACQUIRE_LUA: &str =
    "return redis.call('SET', KEYS[1], ARGV[1], 'NX', 'EX', ARGV[2])";

/// Releases the per-document flush lock, but only if `token` still matches
/// (check-and-del). An expired-then-reacquired lock owned by another instance
/// is never dropped by a slow predecessor.
pub async fn release_flush_lock(
    redis: &Client,
    lock_key: &DocKey<FlushLock>,
    token: &LockToken,
) -> Result<(), AppError> {
    const LUA: &str = "if redis.call('GET', KEYS[1]) == ARGV[1] then return redis.call('DEL', KEYS[1]) else return 0 end";
    let _: i64 = redis
        .eval::<i64>(LUA, [lock_key.as_str()], [token.as_str()])
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("flush lock release", e)))?;
    Ok(())
}
