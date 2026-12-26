//! Each peer of a document holds a presence entry and a count of open
//! sessions. A fence refuses its writes while it is deleted, and the store
//! mirrors the lock of a segment and the rotation a document owes.

use super::*;

/// Stores an opaque presence blob in Redis and sets a TTL.
///
/// The blob is the encrypted ephemeral ciphertext -- the server never
/// sees the plaintext cursor position or display name. A document being
/// deleted takes no presence (`SRV-017`).
pub async fn doc_presence_update(
    redis: &Client,
    document_id: &Id<Document>,
    pub_key: &FixedBytes<PublicKey>,
    presence: &ambre_core::Payload<ambre_protocol::messages::Ciphertext>,
    ttl: TimeSpan<Sec>,
) -> Result<(), AppError> {
    let pub_key_hex = pub_key.to_hex();
    use base64::Engine;
    let presence_b64 = base64::engine::general_purpose::URL_SAFE.encode(presence.as_bytes());
    // Expire THIS member's field individually (Redis 7.4+ `HEXPIRE`, `SRV-241`),
    // so a member who leaves without a clean unsubscribe self-prunes from the
    // hash. Without a per-field TTL the presence hash grew one dead field per
    // distinct author forever. The tombstone check, the write and its TTL run
    // as one script, so a field never lands without its expiry. A document that
    // owes a rotation refuses presence as it refuses a delta (`SRV-123`).
    const LUA: &str = r#"
if redis.call('EXISTS', KEYS[2]) == 1 then
    return redis.error_reply('DOCUMENT_GONE')
end
if redis.call('EXISTS', KEYS[3]) == 1 then
    return redis.error_reply('ROTATION_OWED')
end
redis.call('HSET', KEYS[1], ARGV[2], ARGV[3])
return redis.call('HEXPIRE', KEYS[1], ARGV[1], 'FIELDS', 1, ARGV[2])
"#;
    let key = DocKey::<Presence>::of(document_id);
    let gone_key = DocKey::<Gone>::of(document_id);
    let owed_key = DocKey::<RotationOwed>::of(document_id);
    let ttl = ttl.get().to_string();
    redis
        .eval::<Vec<i64>>(
            LUA,
            [key.as_str(), gone_key.as_str(), owed_key.as_str()],
            [ttl.as_str(), pub_key_hex.as_str(), presence_b64.as_str()],
        )
        .await
        .map_err(|e| {
            let e = e.to_string();
            if e.contains(ROTATION_OWED) {
                AppError::RotationOwed
            } else {
                store_refusal(&e, "presence update")
            }
        })?;
    Ok(())
}

/// Drop a member's presence field when they stop watching a document: a clean
/// unsubscribe or a closed connection (`1-Foundations/ambre-spec-presence.md`,
/// `PRESENCE-014`). The per-field TTL of `doc_presence_update` is the fallback
/// for a connection that dies without either; this is the prompt path.
///
/// Removing a field nobody wrote is not an error: the relay drops what it holds
/// and says so on the document topic either way.
pub async fn doc_presence_remove(
    redis: &Client,
    document_id: &Id<Document>,
    pub_key: &FixedBytes<PublicKey>,
) -> Result<(), AppError> {
    let key = DocKey::<Presence>::of(document_id);
    redis
        .hdel(key.as_str(), pub_key.to_hex().as_str())
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("presence remove", e)))?;
    Ok(())
}

/// How long a session count lives after its last open. One user signs every
/// session with the same key, so the count is what tells their sessions apart.
/// An instance that dies closes none of its sessions; the expiry bounds the
/// count that death leaves behind (`PRESENCE-015`).
const SESSION_COUNT_TTL: TimeSpan<Sec> = TimeSpan::<Sec>::new(24 * 3600);

/// Counts one more session of `pub_key_hex` watching the document, on every
/// instance (`1-Foundations/ambre-spec-presence.md`, `PRESENCE-015`). A
/// document being deleted takes no count (`SRV-017`).
pub async fn doc_session_open(
    redis: &Client,
    document_id: &Id<Document>,
    pub_key: &FixedBytes<PublicKey>,
) -> Result<(), AppError> {
    let pub_key_hex = pub_key.to_hex();
    const LUA: &str = r#"
if redis.call('EXISTS', KEYS[2]) == 1 then
    return 0
end
redis.call('HINCRBY', KEYS[1], ARGV[2], 1)
redis.call('HEXPIRE', KEYS[1], ARGV[1], 'FIELDS', 1, ARGV[2])
return 1
"#;
    let key = DocKey::<Sessions>::of(document_id);
    let gone_key = DocKey::<Gone>::of(document_id);
    let ttl = SESSION_COUNT_TTL.get().to_string();
    let _: i64 = redis
        .eval(
            LUA,
            [key.as_str(), gone_key.as_str()],
            [ttl.as_str(), pub_key_hex.as_str()],
        )
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("session open", e)))?;
    Ok(())
}

/// Counts one session of `pub_key_hex` gone from the document. Answers whether
/// it was the last, which is when the author has left (`PRESENCE-015`).
///
/// A count that is missing or already spent answers `true`: a departure the
/// relay cannot count against an open session is a departure.
pub async fn doc_session_close(
    redis: &Client,
    document_id: &Id<Document>,
    pub_key: &FixedBytes<PublicKey>,
) -> Result<bool, AppError> {
    let pub_key_hex = pub_key.to_hex();
    const LUA: &str = r#"
local left = redis.call('HINCRBY', KEYS[1], ARGV[1], -1)
if left <= 0 then
    redis.call('HDEL', KEYS[1], ARGV[1])
    return 1
end
return 0
"#;
    let key = DocKey::<Sessions>::of(document_id);
    let last: i64 = redis
        .eval(LUA, [key.as_str()], [pub_key_hex.as_str()])
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("session close", e)))?;
    Ok(last == 1)
}

/// Whether a delete has fenced a document, read from its tombstone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentFence {
    /// No tombstone: the document is not being deleted.
    Open,
    /// The tombstone exists: a delete has begun (`SRV-017`).
    Gone,
}

/// Reads the tombstone of a document. The write path asks it after the clock
/// script, since a delete may begin between that script and the store
/// (`SRV-335`). A store reset loses the tombstone until the next pass sets it
/// again, so an `Open` answer is no proof: the sweeps stay the backstop.
///
/// # Errors
///
/// The ephemeral store did not answer.
pub async fn document_fence(
    redis: &Client,
    document_id: &Id<Document>,
) -> Result<DocumentFence, AppError> {
    let gone_key = DocKey::<Gone>::of(document_id);
    let found: usize = redis
        .exists(gone_key.as_str())
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("tombstone read", e)))?;
    Ok(if found == 0 {
        DocumentFence::Open
    } else {
        DocumentFence::Gone
    })
}

/// Sets the tombstone of a document for `ttl`: the first step of a
/// delete, before any object or key is removed.
pub async fn mark_document_gone(
    redis: &Client,
    document_id: &Id<Document>,
    ttl: TimeSpan<Sec>,
) -> Result<(), AppError> {
    const LUA: &str = "return redis.call('SET', KEYS[1], '1', 'EX', ARGV[1])";
    let gone_key = DocKey::<Gone>::of(document_id);
    let ttl = ttl.get().to_string();
    let _: String = redis
        .eval::<String>(LUA, [gone_key.as_str()], [ttl.as_str()])
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("mark document gone", e)))?;
    Ok(())
}

/// Lifts the fence of a document that left the trash (`SRV-457`). The caller
/// read that no delete marks the document, so the fence is the trash's own.
pub async fn lift_fence(redis: &Client, document_id: &Id<Document>) -> Result<(), AppError> {
    let _: usize = redis
        .del(DocKey::<Gone>::of(document_id).as_str())
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("lift fence", e)))?;
    Ok(())
}

/// Removes every key the relay holds for a deleted document (`SRV-017`):
///
/// * the sequence counter and the per-author clock hash;
/// * the pending list and the dead-letter list;
/// * the presence hash and the session counts;
/// * the mirror of an owed rotation and the segment lock.
///
/// One script, so no reader sees a half-purged document.
///
/// The same script renews the tombstone for `ttl`. The second sweep of
/// the objects is scheduled in the register, which a reset of this store does
/// not lose (`SRV-057`, `SRV-165`).
///
/// The dirty mark of the pending list sits in another slot, so a command of
/// its own drops it after the script (`SRV-253`). A mark that outlives the
/// list costs one empty visit of the flusher, which then drops it.
pub async fn purge_document_state(
    redis: &Client,
    document_id: &Id<Document>,
    ttl: TimeSpan<Sec>,
) -> Result<(), AppError> {
    use rustis::commands::SetCommands;
    const LUA: &str = r#"
redis.call('DEL', KEYS[1], KEYS[2], KEYS[3], KEYS[4], KEYS[5], KEYS[6], KEYS[7], KEYS[8])
redis.call('SET', KEYS[9], '1', 'EX', ARGV[1])
return 1
"#;
    let keys = DocumentStateKeys::of(document_id);
    let gone_key = DocKey::<Gone>::of(document_id);
    let [
        seq,
        clocks,
        pending,
        presence,
        dead_letter,
        owed,
        sessions,
        locked,
    ] = keys.texts();
    let _: i64 = redis
        .eval(
            LUA,
            [
                seq,
                clocks,
                pending,
                presence,
                dead_letter,
                owed,
                sessions,
                locked,
                gone_key.as_str(),
            ],
            [ttl.get().to_string()],
        )
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("purge document state", e)))?;
    let _: usize = redis
        .srem(FlushDirtySet.as_str(), [keys.pending.as_str()])
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("purge dirty mark", e)))?;
    Ok(())
}

/// Lock a segment against deltas, unless one still waits to be flushed.
/// Returns the last delta number the relay gave it, the horizon of its final
/// snapshot, or `None` while a delta is still pending. One script, so no
/// delta is numbered between the check and the lock.
pub async fn lock_segment(
    redis: &Client,
    document_id: &Id<Document>,
) -> Result<Option<ambre_core::Seq<ambre_core::Relay>>, AppError> {
    const LUA: &str = r#"
if redis.call('LLEN', KEYS[1]) > 0 then
    return -1
end
redis.call('SET', KEYS[2], '1')
return tonumber(redis.call('GET', KEYS[3])) or 0
"#;
    let pending = PendingKey::of(document_id);
    let locked = DocKey::<Locked>::of(document_id);
    let seq = DocKey::<SeqCounter>::of(document_id);
    let answer: i64 = redis
        .eval::<i64>(
            LUA,
            [pending.as_str(), locked.as_str(), seq.as_str()],
            Vec::<String>::new(),
        )
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("lock segment", e)))?;
    Ok(ambre_core::Seq::<ambre_core::Relay>::try_from(answer).ok())
}

/// Lock a segment against deltas at once, a delta still unflushed included,
/// and answer the last delta number it gave. A rotation cannot wait for a
/// flush, and a delta numbered before it stays under the lock (`SRV-147`).
pub async fn lock_segment_now(
    redis: &Client,
    document_id: &Id<Document>,
) -> Result<ambre_core::Seq<ambre_core::Relay>, AppError> {
    const LUA: &str = r#"
redis.call('SET', KEYS[1], '1')
return tonumber(redis.call('GET', KEYS[2])) or 0
"#;
    let locked = DocKey::<Locked>::of(document_id);
    let seq = DocKey::<SeqCounter>::of(document_id);
    let answer: i64 = redis
        .eval::<i64>(LUA, [locked.as_str(), seq.as_str()], Vec::<String>::new())
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("lock segment now", e)))?;
    Ok(ambre_core::Seq::<ambre_core::Relay>::new(
        answer.unsigned_abs(),
    ))
}

/// Seal an amendments document a fold holds up to its delta `folded_seq`
/// (`SRV-211`). The seal is the segment lock, so the clock script refuses
/// every later delta. Answers `false`, and seals nothing, while a delta waits
/// to be flushed or when the document took a delta past the fold. One script,
/// so no delta is numbered between the check and the seal.
pub async fn seal_folded(
    redis: &Client,
    document_id: &Id<Document>,
    folded_seq: ambre_core::Seq<ambre_core::Relay>,
) -> Result<bool, AppError> {
    const LUA: &str = r#"
if redis.call('LLEN', KEYS[1]) > 0 then
    return 0
end
if (tonumber(redis.call('GET', KEYS[3])) or 0) ~= tonumber(ARGV[1]) then
    return 0
end
redis.call('SET', KEYS[2], '1')
return 1
"#;
    let pending = PendingKey::of(document_id);
    let locked = DocKey::<Locked>::of(document_id);
    let seq = DocKey::<SeqCounter>::of(document_id);
    let sealed: i64 = redis
        .eval::<i64>(
            LUA,
            [pending.as_str(), locked.as_str(), seq.as_str()],
            [folded_seq.get().to_string()],
        )
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("seal folded", e)))?;
    Ok(sealed == 1)
}

/// Sets the mirror of a segment's lock. Nothing clears it but the purge of a
/// deleted document: a lock holds for good.
pub async fn mirror_segment_lock(
    redis: &Client,
    document_id: &Id<Document>,
) -> Result<(), AppError> {
    redis
        .set(DocKey::<Locked>::of(document_id).as_str(), "1")
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("mirror segment lock", e)))
}

/// Sets or clears the mirror of an owed rotation.
pub async fn mirror_rotation_owed(
    redis: &Client,
    document_id: &Id<Document>,
    debt: RotationDebt,
) -> Result<(), AppError> {
    const LUA: &str = r#"
if ARGV[1] == '1' then
    redis.call('SET', KEYS[1], '1')
    return 1
end
return redis.call('DEL', KEYS[1])
"#;
    let key = DocKey::<RotationOwed>::of(document_id);
    let flag = match debt {
        RotationDebt::Owed => "1",
        RotationDebt::Settled => "0",
    };
    let _: i64 = redis
        .eval::<i64>(LUA, [key.as_str()], [flag])
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("mirror rotation owed", e)))?;
    Ok(())
}
