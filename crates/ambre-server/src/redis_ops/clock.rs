use super::*;

/// Atomic Lua script that validates a client clock and assigns a global
/// monotonic sequence number.
///
/// - `KEYS[1]` = `doc:{id}:clocks` (hash: pub_key_hex -> last_clock)
/// - `KEYS[2]` = `doc:{id}:seq`   (counter)
/// - `KEYS[3]` = `doc:{id}:gone`  (tombstone, see [`mark_document_gone`])
/// - `KEYS[4]` = `doc:{id}:rotation-owed` (see [`DocKey<RotationOwed>`])
/// - `KEYS[5]` = `doc:{id}:locked` (see [`DocKey<Locked>`])
/// - `ARGV[1]` = pub_key_hex
/// - `ARGV[2]` = incoming clock (must be last_clock + 1)
///
/// Rejects the update if the clock is not strictly sequential, if the
/// document is being deleted, or if it is a locked segment.
///
/// # Why the clock hash is intentionally not pruned
///
/// `doc:{id}:clocks` grows one field per distinct authoring signing key. That is
/// bounded by the document's active device set: each member device signs with
/// one identity key. It is deliberately never expired or trimmed:
///
/// - A TTL that dropped the hash on a cold document would reset `current` to 0.
///   A legitimate author returning with its persisted monotonic clock at N > 1
///   would then fail `N == 0 + 1` forever. The strict-clock invariant would lock
///   them out of their own document.
/// - Per-author pruning on member revoke is not possible here either. The server
///   only ever sees the signing key inside an update envelope, and has no
///   `user_id -> signing_key` mapping to target.
///
/// Removing an entry would also reopen the replay window this hash exists to
/// close (a pruned author could resubmit old signed updates from clock 1). The
/// membership bound is the correct and safe ceiling.
pub const CLOCK_AND_SEQ_LUA: &str = r#"
if redis.call('EXISTS', KEYS[3]) == 1 then
    return redis.error_reply('DOCUMENT_GONE')
end
if redis.call('EXISTS', KEYS[4]) == 1 then
    return redis.error_reply('ROTATION_OWED')
end
if redis.call('EXISTS', KEYS[5]) == 1 then
    return redis.error_reply('SEGMENT_LOCKED')
end
local current  = tonumber(redis.call('HGET', KEYS[1], ARGV[1])) or 0
local incoming = tonumber(ARGV[2])
if incoming ~= current + 1 then
    return redis.error_reply('CLOCK_MISMATCH:' .. current)
end
redis.call('HSET', KEYS[1], ARGV[1], incoming)
return redis.call('INCR', KEYS[2])
"#;

/// Validates a client's logical clock and assigns a global sequence number.
///
/// Executes `CLOCK_AND_SEQ_LUA` atomically in Redis. Returns the assigned
/// global `seq` if the clock is exactly `last_clock + 1`. A refused clock is the
/// typed [`AppError::ClockMismatch`], carrying the clock the relay expected and
/// the one it received (`SRV-037`); any other failure is the store's.
///
/// A document that owes a rotation refuses with [`AppError::RotationOwed`]
/// before the clock is read. The frame then takes no sequence number and
/// consumes no clock (`SRV-123`, `SRV-125`). So does a locked segment, with
/// [`AppError::SegmentLocked`] (`SRV-115`).
pub async fn verify_clock_and_assign_seq(
    redis: &Client,
    document_id: &Id<Document>,
    pub_key: &FixedBytes<PublicKey>,
    clock: Seq<DeltaAuthor>,
) -> Result<ambre_core::Seq<ambre_core::Relay>, AppError> {
    let pub_key_hex = pub_key.to_hex();
    let clocks_key = DocKey::<Clocks>::of(document_id);
    let seq_key = DocKey::<SeqCounter>::of(document_id);
    let gone_key = DocKey::<Gone>::of(document_id);
    let owed_key = DocKey::<RotationOwed>::of(document_id);
    let locked_key = DocKey::<Locked>::of(document_id);

    let result: i64 = redis
        .eval::<i64>(
            CLOCK_AND_SEQ_LUA,
            [
                clocks_key.as_str(),
                seq_key.as_str(),
                gone_key.as_str(),
                owed_key.as_str(),
                locked_key.as_str(),
            ],
            [pub_key_hex.as_str(), &clock.to_string()],
        )
        .await
        .map_err(|e| clock_refusal(&e.to_string(), clock))?;

    // The script answers `INCR`, which never falls below 1.
    Ok(ambre_core::Seq::<ambre_core::Relay>::new(
        u64::try_from(result).unwrap_or(0),
    ))
}

/// Reads the script's `CLOCK_MISMATCH:<current>` refusal out of a store error.
/// The expected clock is the one after the current. A document being deleted
/// is not found; anything else stays a store failure.
pub(super) fn clock_refusal(error: &str, got: Seq<DeltaAuthor>) -> AppError {
    if error.contains(DOCUMENT_GONE) {
        return AppError::NotFound {
            resource: Resource::Document,
        };
    }
    if error.contains(ROTATION_OWED) {
        return AppError::RotationOwed;
    }
    if error.contains(SEGMENT_LOCKED) {
        return AppError::SegmentLocked;
    }
    let current = error.split_once("CLOCK_MISMATCH:").and_then(|(_, rest)| {
        let digits = rest.trim_start();
        let end = digits
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(digits.len());
        digits[..end].parse::<u64>().ok()
    });
    match current {
        Some(current) => AppError::ClockMismatch {
            expected: Seq::<DeltaAuthor>::new(current.saturating_add(1)),
            got,
        },
        None => AppError::Redis(crate::error::FaultText::of(
            "clock validation failed",
            error,
        )),
    }
}

/// The sequence counter of each document, in the order asked. `None` where
/// the ephemeral store holds no counter: the document was never written, or
/// the store was reset and nothing wrote since.
pub async fn document_seqs(
    redis: &Client,
    document_ids: &[Id<Document>],
) -> Result<Vec<Option<ambre_core::Seq<ambre_core::Relay>>>, AppError> {
    if document_ids.is_empty() {
        return Ok(Vec::new());
    }
    let keys: Vec<String> = document_ids
        .iter()
        .map(|id| DocKey::<SeqCounter>::of(id).as_str().to_owned())
        .collect();
    let counters = redis
        .mget::<Vec<Option<u64>>>(keys)
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("sequence counters", e)))?;
    Ok(counters
        .into_iter()
        .map(|c| c.map(ambre_core::Seq::<ambre_core::Relay>::new))
        .collect())
}

/// Reseeds a cold Redis clock/seq state to the durable high-water marks, using
/// `MAX` semantics. It can never lower a value a concurrent live update already
/// raised.
///
/// - `KEYS[1]` = `doc:{id}:clocks` (hash: pub_key_hex -> last_clock)
/// - `KEYS[2]` = `doc:{id}:seq`    (counter)
/// - `KEYS[3]` = `doc:{id}:gone`   (tombstone: a document being deleted is not reseeded)
/// - `ARGV[1]` = durable max seq
/// - `ARGV[2i], ARGV[2i+1]` = pub_key_hex, durable max clock (pairs)
const REHYDRATE_CLOCK_LUA: &str = r#"
if redis.call('EXISTS', KEYS[3]) == 1 then return 0 end
local seqmax = tonumber(ARGV[1])
local cur = tonumber(redis.call('GET', KEYS[2])) or 0
if seqmax > cur then redis.call('SET', KEYS[2], seqmax) end
local i = 2
while i < #ARGV do
    local existing = tonumber(redis.call('HGET', KEYS[1], ARGV[i])) or 0
    local incoming = tonumber(ARGV[i + 1])
    if incoming > existing then redis.call('HSET', KEYS[1], ARGV[i], incoming) end
    i = i + 2
end
return 1
"#;

/// Whether the document's clock-validation state is absent from Redis. True after a
/// Redis reset while Postgres kept the history. The per-author clock hash was the
/// durable authority and is now gone, so it must be rehydrated before any update is
/// validated. Otherwise `CLOCK_MISMATCH`, since clients hold advanced clocks.
pub async fn clock_state_is_cold(
    redis: &Client,
    document_id: &Id<Document>,
) -> Result<bool, AppError> {
    let clocks_key = DocKey::<Clocks>::of(document_id);
    let existing: usize = redis.exists(clocks_key.as_str()).await.map_err(|e| {
        AppError::Redis(crate::error::FaultText::of("clock state EXISTS failed", e))
    })?;
    Ok(existing == 0)
}

/// Reseeds the Redis clock/seq state from the durable per-author high-water marks
/// (see [`REHYDRATE_CLOCK_LUA`]). `author_clocks` are `(pub_key_hex, max_clock)`.
/// A no-op when there is no durable history (a brand-new document).
///
/// The counter is seeded even with no author clock. A document whose deltas
/// the trim removed still holds its snapshot horizons. A counter left at 0
/// would number the next delta under them (`SRV-288`).
pub async fn seed_clock_state(
    redis: &Client,
    document_id: &Id<Document>,
    max_seq: ambre_core::Seq<ambre_core::Relay>,
    author_clocks: &[(FixedBytes<PublicKey>, Seq<DeltaAuthor>)],
) -> Result<(), AppError> {
    if author_clocks.is_empty() && max_seq == ambre_core::Seq::<ambre_core::Relay>::new(0) {
        return Ok(());
    }
    let clocks_key = DocKey::<Clocks>::of(document_id);
    let seq_key = DocKey::<SeqCounter>::of(document_id);
    let gone_key = DocKey::<Gone>::of(document_id);
    let mut argv = vec![max_seq.get().to_string()];
    for (key, clock) in author_clocks {
        argv.push(key.to_hex());
        argv.push(clock.to_string());
    }
    redis
        .eval::<i64>(
            REHYDRATE_CLOCK_LUA,
            [clocks_key.as_str(), seq_key.as_str(), gone_key.as_str()],
            argv.iter().map(String::as_str).collect::<Vec<_>>(),
        )
        .await
        .map_err(|e| {
            AppError::Redis(crate::error::FaultText::of(
                "clock state rehydrate failed",
                e,
            ))
        })?;
    Ok(())
}

/// The refusal every tombstone-guarded script answers for a document being
/// deleted (see [`mark_document_gone`]).
const DOCUMENT_GONE: &str = "DOCUMENT_GONE";

/// The refusal the clock and presence scripts answer for a document that owes
/// a rotation (see [`DocKey<RotationOwed>`]).
pub(super) const ROTATION_OWED: &str = "ROTATION_OWED";

/// The refusal the clock script answers for a locked segment (see
/// [`DocKey<Locked>`]).
const SEGMENT_LOCKED: &str = "SEGMENT_LOCKED";

/// Reads a guarded script's refusal out of a store error: a document being
/// deleted is not found, anything else is a store failure.
pub(super) fn store_refusal(error: &str, what: &str) -> AppError {
    if error.contains(DOCUMENT_GONE) {
        AppError::NotFound {
            resource: Resource::Document,
        }
    } else {
        AppError::Redis(crate::error::FaultText::of(what, error))
    }
}

/// Claims the one standing snapshot request of a document for `ttl`
/// (`SRV-038`). Returns `true` when no request stood, so this caller asks. Every
/// instance shares the claim, so one threshold crossing asks once.
pub async fn claim_snapshot_ask(
    redis: &Client,
    document_id: &Id<Document>,
    ttl: TimeSpan<Sec>,
) -> Result<bool, AppError> {
    let key = DocKey::<SnapshotAsked>::of(document_id);
    let ttl = ttl.get().to_string();
    let res: Option<String> = redis
        .eval::<Option<String>>(ACQUIRE_LUA, [key.as_str()], ["1", ttl.as_str()])
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("snapshot ask claim", e)))?;
    Ok(res.is_some())
}

/// The last delta number the relay gave the document, 0 when its counter is
/// cold.
pub async fn current_seq(
    redis: &Client,
    document_id: &Id<Document>,
) -> Result<ambre_core::Seq<ambre_core::Relay>, AppError> {
    let seq: Option<u64> = redis
        .get(DocKey::<SeqCounter>::of(document_id).as_str())
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("current seq", e)))?;
    Ok(ambre_core::Seq::<ambre_core::Relay>::new(seq.unwrap_or(0)))
}
