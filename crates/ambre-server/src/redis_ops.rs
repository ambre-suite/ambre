use crate::error::{AppError, Resource};
use ambre_core::id::{Channel, Document, Id, User};
use rustis::client::Client;
use rustis::commands::{
    GenericCommands, HashCommands, InfoSection, ListCommands, PubSubCommands, ScriptingCommands,
    ServerCommands, StringCommands,
};
use rustis::resp::RefBulkString;

use crate::oidc::{OidcAuthState, OidcSecret, OidcSecretSinks};
use crate::payload::StoredPayload;
use crate::redis_keys::{
    Clocks, DeadLetter, DocKey, DocumentStateKeys, FlushDirtySet, FlushLock, Gone, Locked,
    PendingKey, Presence, RotationOwed, SeqCounter, Sessions, SnapshotAsked,
};
use ambre_core::{FixedBytes, PublicKey};
use ambre_protocol::messages::{DeltaAuthor, Seq};
use ambre_protocol::ws::{Credential, RefreshToken};

/// The ephemeral state of a call.
mod calls;
/// The ephemeral state of a document: presence, sessions, fence and locks.
mod documents;
/// The deltas waiting for a flush, and the flush lock.
mod pending;
/// The version of the store and the primaries of a cluster.
mod store_version;

pub use calls::*;
pub use documents::*;
pub use pending::*;
pub use store_version::*;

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
fn clock_refusal(error: &str, got: Seq<DeltaAuthor>) -> AppError {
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
const ROTATION_OWED: &str = "ROTATION_OWED";

/// The refusal the clock script answers for a locked segment (see
/// [`DocKey<Locked>`]).
const SEGMENT_LOCKED: &str = "SEGMENT_LOCKED";

/// Reads a guarded script's refusal out of a store error: a document being
/// deleted is not found, anything else is a store failure.
fn store_refusal(error: &str, what: &str) -> AppError {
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

/// Retrieves a refresh-token record from Redis.
///
/// Refresh keys follow the pattern `refresh:{SHA-256 of the token}` with fields `user_id` and
/// `signing_pubkey_hex`. Returns `None` when the token is unknown, expired, or
/// was revoked (logout / rotation).
pub async fn refresh_get(
    redis: &Client,
    token: &Credential<RefreshToken>,
) -> Result<Option<RefreshData>, AppError> {
    // `hgetall` returns field/value pairs; rustis deserializes them as a map.
    // (Reading into `Vec<String>` fails with "invalid type: sequence, expected a
    // string" because each pair is itself a sequence.)
    let fields: std::collections::HashMap<String, String> =
        crate::secrets::token::refresh_key(token, |key| redis.hgetall(key))
            .await
            .map_err(|e| AppError::Redis(crate::error::FaultText::of("refresh get failed", e)))?;

    if fields.is_empty() {
        return Ok(None);
    }

    let user_id = fields.get("user_id").cloned().unwrap_or_default();

    let user_id = ambre_core::Uuid::parse_str(&user_id)
        .map(Id::<User>::from_uuid)
        .map_err(|e| {
            AppError::Redis(crate::error::FaultText::of("invalid user_id in refresh", e))
        })?;

    // An absent field is a session without keys; a present one must parse.
    let signing_pubkey = fields
        .get("signing_pubkey_hex")
        .map(|hex| FixedBytes::<PublicKey>::from_hex(hex))
        .transpose()
        .map_err(|e| {
            AppError::Redis(crate::error::FaultText::of("invalid pubkey in refresh", e))
        })?;

    Ok(Some(RefreshData {
        user_id,
        signing_pubkey,
    }))
}

/// Writes the fields of a hash and its lifetime in one script, so no record
/// ever exists without its lifetime (`SRV-291`). Two commands left a window: a
/// relay that died between them kept the record for good.
///
/// - `KEYS[1]` = the record
/// - `ARGV[1]` = the lifetime, in seconds
/// - `ARGV[2..]` = field, value pairs
const HASH_WITH_TTL_LUA: &str = r#"
redis.call('HSET', KEYS[1], unpack(ARGV, 2))
redis.call('EXPIRE', KEYS[1], ARGV[1])
return 1
"#;

/// Creates a refresh-token record in Redis with the configured TTL.
pub async fn refresh_create(
    redis: &Client,
    token: &Credential<RefreshToken>,
    data: &RefreshData,
    ttl: TimeSpan<Sec>,
) -> Result<(), AppError> {
    let ttl_secs = ttl.get().to_string();
    let user_id = data.user_id.to_string();
    let signing_pubkey_hex = data.signing_pubkey.as_ref().map(FixedBytes::to_hex);
    let mut args = vec![ttl_secs.as_str(), "user_id", user_id.as_str()];
    if let Some(hex) = &signing_pubkey_hex {
        args.extend(["signing_pubkey_hex", hex.as_str()]);
    }
    crate::secrets::token::refresh_key(token, |key| {
        redis.eval::<i64>(HASH_WITH_TTL_LUA, [key], args)
    })
    .await
    .map_err(|e| AppError::Redis(crate::error::FaultText::of("refresh create", e)))?;
    Ok(())
}

/// Deletes a refresh-token record (logout, or the old token during rotation).
pub async fn refresh_delete(
    redis: &Client,
    token: &Credential<RefreshToken>,
) -> Result<(), AppError> {
    crate::secrets::token::refresh_key(token, |key| redis.del([key]))
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("refresh delete failed", e)))?;
    Ok(())
}

/// Claims a refresh-token record, returning `true` only for the caller that
/// actually removed the key.
///
/// `DEL` is atomic and reports how many keys it removed, so when several callers
/// race on the same token exactly one observes `1`. That caller owns the claim;
/// every other one observes `0` and must be rejected as a replay.
pub async fn refresh_claim(
    redis: &Client,
    token: &Credential<RefreshToken>,
) -> Result<bool, AppError> {
    let removed: usize = crate::secrets::token::refresh_key(token, |key| redis.del([key]))
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("refresh claim del", e)))?;
    Ok(removed == 1)
}

/// Reads a refresh-token record and claims it, yielding the data only to the
/// caller that won the claim.
///
/// A `refresh_get` followed by an unchecked `refresh_delete` is not sufficient
/// for rotation. Two concurrent requests presenting the same token both observe
/// the record before either deletes it. Both then mint a fresh session, and the
/// replay goes undetected. Gating on the [`refresh_claim`] result closes that.
pub async fn refresh_consume(
    redis: &Client,
    token: &Credential<RefreshToken>,
) -> Result<Option<RefreshData>, AppError> {
    let Some(data) = refresh_get(redis, token).await? else {
        return Ok(None);
    };
    if !refresh_claim(redis, token).await? {
        return Ok(None);
    }
    Ok(Some(data))
}

/// Publishes a message to the Redis PubSub topic for the given document.
///
/// All active subscribers (across Axum instances) receive the message. Every
/// broadcast of the relay goes out on a sharded channel, in the slot of its
/// topic (`SRV-254`).
pub async fn doc_broadcast(
    redis: &Client,
    document_id: &Id<Document>,
    payload: &StoredPayload,
) -> Result<(), AppError> {
    let channel = crate::ws::Topic::document(document_id);
    // The payload is binary (encrypted ciphertext). rustis serializes a raw
    // `&[u8]` as a sequence of integers (a serde limitation) and panics. Wrap it
    // in `RefBulkString` so it is sent as a single RESP bulk string.
    redis
        .spublish(channel.as_str(), RefBulkString::new(payload.expose_bytes()))
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("doc broadcast", e)))?;
    Ok(())
}

/// Publishes a message to a user's personal PubSub topic (`user:{id}`).
///
/// Reaches every live connection of that user, whatever documents they have
/// open. Used for server-initiated, non-document-scoped pushes such as
/// `DocumentShared` on a fresh invite.
pub async fn user_broadcast(
    redis: &Client,
    user_id: &Id<User>,
    payload: &StoredPayload,
) -> Result<(), AppError> {
    let channel = crate::ws::Topic::user(user_id);
    redis
        .spublish(channel.as_str(), RefBulkString::new(payload.expose_bytes()))
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("user broadcast", e)))?;
    Ok(())
}

/// Tells every connection subscribed to a document that its members changed
/// (`SRV-177`). The message names the document alone, which the topic already
/// names. Best-effort, like every broadcast: the member rows stay the source of
/// truth, and a client reads them again at its next open.
pub async fn members_changed(redis: &Client, document_id: &Id<Document>) {
    let msg = crate::payload::StoredPayload::server_msg(
        &ambre_protocol::ws::WsServerMsg::MembersChanged {
            document_id: *document_id,
        },
    );
    let _ = doc_broadcast(redis, document_id, &msg).await;
}

/// Tells every socket watching a document of `channel_id` that its thread
/// `thread` took a delta (`SRV-161`). The signal names the thread alone, which
/// the relay already routes on (`SRV-162`). Best-effort: a client that missed
/// it counts the delta at the next one, or reads it when it opens the thread.
pub async fn thread_activity(
    redis: &Client,
    channel_id: &Id<Channel>,
    thread: &Id<Document>,
) -> Result<(), AppError> {
    let msg = StoredPayload::server_msg(&ambre_protocol::ws::WsServerMsg::ThreadActivity {
        document_id: *thread,
    });
    let topic = crate::ws::Topic::channel(channel_id);
    redis
        .spublish(topic.as_str(), RefBulkString::new(msg.expose_bytes()))
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("thread activity", e)))?;
    Ok(())
}

/// Publishes one signal of a call on its topic: a join, a leave or a wrap (`SRV-049`).
/// Best-effort, as the fan-out of the document plane: a socket that misses a join reads it
/// in the roster of its own admission.
pub async fn call_signal(
    redis: &Client,
    call: &Id<ambre_core::id::Call>,
    msg: &ambre_protocol::signaling::CallServerMsg,
) -> Result<(), AppError> {
    let frame = StoredPayload::seal(msg).map_err(|e| AppError::Internal(format!("{e}")))?;
    redis
        .spublish(
            crate::ws::Topic::call(call).as_str(),
            RefBulkString::new(frame.expose_bytes()),
        )
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("call signal", e)))?;
    Ok(())
}

/// Whether a document owes a key rotation, as its mirror holds it
/// (`SRV-123`): the flag the members answer carries too.
pub use ambre_core::RotationDebt;
use ambre_core::{Sec, TimeSpan};
/// Identity bound to a refresh token in Redis.
///
/// Kept as a simple struct so callers do not need to manually parse the flat
/// HGETALL response. Mirrors what a minted access JWT carries in its claims.
#[derive(Debug, Clone)]
pub struct RefreshData {
    pub user_id: Id<User>,
    /// `None` for an account that has not registered its keys (`SRV-027`).
    pub signing_pubkey: Option<FixedBytes<PublicKey>>,
}

/// Stores OIDC authorization state in Redis with a 10-minute TTL.
///
/// The state is keyed by the CSRF token secret so it can be retrieved
/// during the callback to validate the PKCE verifier and nonce.
pub async fn oidc_state_set(
    redis: &Client,
    csrf_state: &ambre_core::Credential<ambre_core::OidcState>,
    auth_state: &OidcAuthState,
) -> Result<(), AppError> {
    // The script takes its copy of the key and of the verifier before it is
    // sent. The record and its lifetime are one script, as for a refresh
    // record (`SRV-291`).
    crate::secrets::token::oidc_state_key(csrf_state, |key| {
        auth_state.pkce_verifier_secret.present_stored(|verifier| {
            redis.eval::<i64>(
                HASH_WITH_TTL_LUA,
                [key],
                [
                    "600",
                    "pkce_verifier",
                    verifier,
                    "nonce",
                    auth_state.nonce.secret().as_str(),
                ],
            )
        })
    })
    .await
    .map_err(|e| AppError::Redis(crate::error::FaultText::of("oidc state set", e)))?;
    Ok(())
}

/// Retrieves and deletes OIDC authorization state from Redis.
///
/// Returns the PKCE verifier and the nonce on success, or an error if the
/// state expired or was not found.
pub async fn oidc_state_take(
    redis: &Client,
    csrf_state: &ambre_core::Credential<ambre_core::OidcState>,
) -> Result<OidcAuthState, AppError> {
    // Read into a `HashMap`, NOT a `Vec<String>`. Under RESP3 rustis returns a hash
    // reply as a map, and deserializing that into a flat `Vec<String>` fails with
    // "invalid type: sequence, expected a string". That surfaced here as a spurious
    // `SessionExpired` on EVERY OIDC callback (login fully broken). Mirror
    // `refresh_get`, which reads the same shape correctly.
    // Both commands take their copy of the key before the read is sent.
    let (get, delete) = crate::secrets::token::oidc_state_key(csrf_state, |key| {
        (redis.hgetall(key), redis.del([key]))
    });
    let fields: std::collections::HashMap<String, String> = get
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("oidc state get", e)))?;

    if fields.is_empty() {
        return Err(AppError::SessionExpired);
    }

    let verifier = fields.get("pkce_verifier").cloned().unwrap_or_default();
    let nonce = fields.get("nonce").cloned().unwrap_or_default();

    delete
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("oidc state delete", e)))?;

    Ok(OidcAuthState {
        pkce_verifier_secret: ambre_core::Confidential::<OidcSecret>::new(verifier),
        nonce: openidconnect::Nonce::new(nonce),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SRV-255`: the sweep reads each primary that serves a slot, at the
    /// address before the cluster bus port. A replica, a failed primary and a
    /// primary with no slot hold nothing a sweep owes a read.
    #[test]
    fn the_primaries_are_the_masters_that_serve_a_slot() {
        let nodes = "\
a1 127.0.0.1:7001@17001 myself,master - 0 0 1 connected 0-5460
a2 127.0.0.1:7002@17002,node-2 master - 0 0 2 connected 5461-10922
a3 ::1:7003@17003 master - 0 0 3 connected 10923-16383
r1 127.0.0.1:7004@17004 slave a1 0 0 1 connected
f1 127.0.0.1:7005@17005 master,fail - 0 0 4 disconnected 100
e1 127.0.0.1:7006@17006 master - 0 0 5 connected
";
        let servers: Vec<String> = primary_servers(nodes)
            .iter()
            .map(|server| match server {
                rustis::client::ServerConfig::Standalone { host, port } => format!("{host} {port}"),
                _ => "other".to_owned(),
            })
            .collect();
        assert_eq!(servers, ["127.0.0.1 7001", "127.0.0.1 7002", "::1 7003"]);
        assert!(primary_servers("").is_empty());
    }

    #[test]
    fn a_store_older_than_the_minimum_is_refused() {
        let info = |v: &str| format!("# Server\r\nredis_version:{v}\r\nredis_mode:standalone\r\n");
        assert_eq!(
            check_store_version(&info("7.4.0")).ok(),
            Some(StoreVersion { major: 7, minor: 4 })
        );
        assert_eq!(
            check_store_version(&info("8.2.1")).ok(),
            Some(StoreVersion { major: 8, minor: 2 })
        );
        assert!(matches!(
            check_store_version(&info("7.2.5")),
            Err(AppError::Redis(_))
        ));
        assert!(matches!(
            check_store_version(&info("6.10.0")),
            Err(AppError::Redis(_))
        ));
        assert!(matches!(
            check_store_version("# Server\r\nredis_mode:standalone\r\n"),
            Err(AppError::Redis(_))
        ));
        assert!(matches!(
            check_store_version(&info("unstable")),
            Err(AppError::Redis(_))
        ));
    }

    /// A presence sample: its bytes stand for an encrypted cursor.
    pub(super) fn sample() -> ambre_core::Payload<ambre_protocol::messages::Ciphertext> {
        ambre_core::Payload::<ambre_protocol::messages::Ciphertext>::new(b"blob".to_vec())
    }

    #[test]
    fn the_script_refusal_becomes_the_typed_conflict() {
        let err = clock_refusal(
            "ERR Error running script: CLOCK_MISMATCH:4",
            Seq::<DeltaAuthor>::new(7),
        );
        assert!(
            matches!(
                err,
                AppError::ClockMismatch {
                    expected,
                    got
                } if expected.get() == 5 && got.get() == 7
            ),
            "{err:?}"
        );
        let err = clock_refusal("connection reset by peer", Seq::<DeltaAuthor>::new(7));
        assert!(matches!(err, AppError::Redis(_)), "{err:?}");
    }
}

#[cfg(test)]
#[cfg(feature = "test-helpers")]
mod lua_tests {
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

    /// `SRV-123`, `SRV-125`: while the debt is mirrored, a delta and a presence
    /// sample are refused. The delta takes no sequence number and consumes no
    /// clock. Once the debt clears, the same clock is accepted at seq 1.
    #[tokio::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
    async fn a_frame_owed_a_rotation_takes_no_seq_and_no_clock() {
        let redis = connect_redis().await;
        let doc_id = Id::<Document>::mint();
        let pk_hex = &FixedBytes::<PublicKey>::from_array([0xa1; 32]);

        mirror_rotation_owed(&redis, &doc_id, RotationDebt::Owed)
            .await
            .unwrap();
        let refused =
            verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(1)).await;
        assert!(
            matches!(refused, Err(AppError::RotationOwed)),
            "{refused:?}"
        );
        let presence = doc_presence_update(
            &redis,
            &doc_id,
            pk_hex,
            &super::tests::sample(),
            TimeSpan::<Sec>::new(15),
        )
        .await;
        assert!(
            matches!(presence, Err(AppError::RotationOwed)),
            "{presence:?}"
        );
        let seq: usize = redis.exists(format!("doc:{{{doc_id}}}:seq")).await.unwrap();
        assert_eq!(seq, 0, "a refused frame takes no sequence number");

        mirror_rotation_owed(&redis, &doc_id, RotationDebt::Settled)
            .await
            .unwrap();
        let seq = verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(1))
            .await
            .expect("the same clock is accepted once the debt clears");
        assert_eq!(seq, ambre_core::Seq::<ambre_core::Relay>::new(1));

        let _ = redis
            .del(DocumentStateKeys::of(&doc_id).texts())
            .await
            .unwrap();
    }

    /// `SRV-114`, `SRV-115`: a lock waits for the pending deltas, then answers
    /// the last delta number. A later delta is refused with the lock's code,
    /// and takes no sequence number and consumes no clock.
    #[tokio::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
    async fn a_locked_segment_refuses_every_later_delta() {
        let redis = connect_redis().await;
        let doc_id = Id::<Document>::mint();
        let pk_hex = &FixedBytes::<PublicKey>::from_array([0xb1; 32]);
        let pending = format!("doc:{{{doc_id}}}:pending");

        for clock in 1..=2 {
            verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(clock))
                .await
                .expect("an open segment takes deltas");
        }
        let _: usize = redis.rpush(&pending, "entry").await.unwrap();
        assert_eq!(lock_segment(&redis, &doc_id).await.unwrap(), None);
        let locked: usize = redis
            .exists(DocKey::<Locked>::of(&doc_id).as_str())
            .await
            .unwrap();
        assert_eq!(locked, 0, "a pending delta holds the lock back");

        let _: usize = redis.del(&pending).await.unwrap();
        assert_eq!(
            lock_segment(&redis, &doc_id).await.unwrap(),
            Some(ambre_core::Seq::<ambre_core::Relay>::new(2))
        );
        let refused =
            verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(3)).await;
        assert!(
            matches!(refused, Err(AppError::SegmentLocked)),
            "{refused:?}"
        );
        let seq: Option<u64> = redis.get(format!("doc:{{{doc_id}}}:seq")).await.unwrap();
        assert_eq!(seq, Some(2), "a refused delta takes no sequence number");
        let clock: Option<u64> = redis
            .hget(DocKey::<Clocks>::of(&doc_id).as_str(), pk_hex.to_hex())
            .await
            .unwrap();
        assert_eq!(clock, Some(2), "a refused delta consumes no clock");

        let _ = redis
            .del(DocumentStateKeys::of(&doc_id).texts())
            .await
            .unwrap();
    }

    /// `SRV-147`: a rotation's lock takes no wait for a pending delta. It
    /// answers the last delta number, and a later delta is refused.
    #[tokio::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
    async fn a_rotation_locks_a_segment_with_a_delta_still_pending() {
        let redis = connect_redis().await;
        let doc_id = Id::<Document>::mint();
        let pk_hex = &FixedBytes::<PublicKey>::from_array([0xd1; 32]);
        assert_eq!(
            lock_segment_now(&redis, &doc_id).await.unwrap(),
            ambre_core::Seq::<ambre_core::Relay>::new(0)
        );
        let _ = redis
            .del(DocumentStateKeys::of(&doc_id).texts())
            .await
            .unwrap();

        for clock in 1..=2 {
            verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(clock))
                .await
                .expect("an open segment takes deltas");
        }
        let _: usize = redis
            .rpush(format!("doc:{{{doc_id}}}:pending"), "entry")
            .await
            .unwrap();
        assert_eq!(
            lock_segment_now(&redis, &doc_id).await.unwrap(),
            ambre_core::Seq::<ambre_core::Relay>::new(2)
        );
        let refused =
            verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(3)).await;
        assert!(
            matches!(refused, Err(AppError::SegmentLocked)),
            "{refused:?}"
        );

        let _ = redis
            .del(DocumentStateKeys::of(&doc_id).texts())
            .await
            .unwrap();
    }

    /// `SRV-211`: the seal of folded amendments waits for the pending deltas,
    /// and holds back when a delta came past the fold. Once sealed, a later
    /// delta is refused.
    #[tokio::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
    async fn a_fold_seals_only_the_amendments_it_holds() {
        let redis = connect_redis().await;
        let doc_id = Id::<Document>::mint();
        let pk_hex = &FixedBytes::<PublicKey>::from_array([0xc1; 32]);
        let pending = format!("doc:{{{doc_id}}}:pending");

        for clock in 1..=2 {
            verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(clock))
                .await
                .expect("amendments take deltas");
        }
        assert!(
            !seal_folded(
                &redis,
                &doc_id,
                ambre_core::Seq::<ambre_core::Relay>::new(1)
            )
            .await
            .unwrap(),
            "a delta came past the fold"
        );
        let _: usize = redis.rpush(&pending, "entry").await.unwrap();
        assert!(
            !seal_folded(
                &redis,
                &doc_id,
                ambre_core::Seq::<ambre_core::Relay>::new(2)
            )
            .await
            .unwrap(),
            "a delta waits to be flushed"
        );
        let locked: usize = redis
            .exists(DocKey::<Locked>::of(&doc_id).as_str())
            .await
            .unwrap();
        assert_eq!(locked, 0, "a refused seal locks nothing");

        let _: usize = redis.del(&pending).await.unwrap();
        assert!(
            seal_folded(
                &redis,
                &doc_id,
                ambre_core::Seq::<ambre_core::Relay>::new(2)
            )
            .await
            .unwrap()
        );
        let refused =
            verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(3)).await;
        assert!(
            matches!(refused, Err(AppError::SegmentLocked)),
            "{refused:?}"
        );

        let _ = redis
            .del(DocumentStateKeys::of(&doc_id).texts())
            .await
            .unwrap();
    }

    #[tokio::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
    async fn first_update_succeeds() {
        let redis = connect_redis().await;
        let doc_id = Id::<Document>::mint();
        let pk_hex = &FixedBytes::<PublicKey>::from_array([0xab; 32]);

        let seq = verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(1))
            .await
            .expect("first update should succeed");
        assert_eq!(seq, ambre_core::Seq::<ambre_core::Relay>::new(1));

        let _ = redis
            .del([
                DocKey::<Clocks>::of(&doc_id).as_str(),
                DocKey::<SeqCounter>::of(&doc_id).as_str(),
            ])
            .await
            .unwrap();
    }

    #[tokio::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
    async fn sequential_clock_succeeds() {
        let redis = connect_redis().await;
        let doc_id = Id::<Document>::mint();
        let pk = &FixedBytes::<PublicKey>::from_array([0xde; 32]);

        let s1 = verify_clock_and_assign_seq(&redis, &doc_id, pk, Seq::<DeltaAuthor>::new(1))
            .await
            .unwrap();
        let s2 = verify_clock_and_assign_seq(&redis, &doc_id, pk, Seq::<DeltaAuthor>::new(2))
            .await
            .unwrap();
        let s3 = verify_clock_and_assign_seq(&redis, &doc_id, pk, Seq::<DeltaAuthor>::new(3))
            .await
            .unwrap();
        assert_eq!(s1, ambre_core::Seq::<ambre_core::Relay>::new(1));
        assert_eq!(s2, ambre_core::Seq::<ambre_core::Relay>::new(2));
        assert_eq!(s3, ambre_core::Seq::<ambre_core::Relay>::new(3));

        let _ = redis
            .del([
                DocKey::<Clocks>::of(&doc_id).as_str(),
                DocKey::<SeqCounter>::of(&doc_id).as_str(),
            ])
            .await
            .unwrap();
    }

    #[tokio::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
    async fn clock_mismatch_rejected() {
        let redis = connect_redis().await;
        let doc_id = Id::<Document>::mint();
        let pk = &FixedBytes::<PublicKey>::from_array([0x11; 32]);

        verify_clock_and_assign_seq(&redis, &doc_id, pk, Seq::<DeltaAuthor>::new(1))
            .await
            .unwrap();
        let err = verify_clock_and_assign_seq(&redis, &doc_id, pk, Seq::<DeltaAuthor>::new(3))
            .await
            .unwrap_err();
        assert!(
            matches!(
                err,
                AppError::ClockMismatch {
                    expected,
                    got
                } if expected.get() == 2 && got.get() == 3
            ),
            "{err:?}"
        );

        let _ = redis
            .del([
                DocKey::<Clocks>::of(&doc_id).as_str(),
                DocKey::<SeqCounter>::of(&doc_id).as_str(),
            ])
            .await
            .unwrap();
    }

    #[tokio::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
    async fn duplicate_clock_rejected() {
        let redis = connect_redis().await;
        let doc_id = Id::<Document>::mint();
        let pk = &FixedBytes::<PublicKey>::from_array([0x22; 32]);

        verify_clock_and_assign_seq(&redis, &doc_id, pk, Seq::<DeltaAuthor>::new(1))
            .await
            .unwrap();
        let err = verify_clock_and_assign_seq(&redis, &doc_id, pk, Seq::<DeltaAuthor>::new(1))
            .await
            .unwrap_err();
        assert!(
            matches!(
                err,
                AppError::ClockMismatch {
                    expected,
                    got
                } if expected.get() == 2 && got.get() == 1
            ),
            "{err:?}"
        );

        let _ = redis
            .del([
                DocKey::<Clocks>::of(&doc_id).as_str(),
                DocKey::<SeqCounter>::of(&doc_id).as_str(),
            ])
            .await
            .unwrap();
    }

    #[tokio::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
    async fn independent_clients_have_independent_clocks() {
        let redis = connect_redis().await;
        let doc_id = Id::<Document>::mint();
        let pk_a = &FixedBytes::<PublicKey>::from_array([0xaa; 32]);
        let pk_b = &FixedBytes::<PublicKey>::from_array([0xbb; 32]);

        let s_a = verify_clock_and_assign_seq(&redis, &doc_id, pk_a, Seq::<DeltaAuthor>::new(1))
            .await
            .unwrap();
        let s_b = verify_clock_and_assign_seq(&redis, &doc_id, pk_b, Seq::<DeltaAuthor>::new(1))
            .await
            .unwrap();
        let s_a2 = verify_clock_and_assign_seq(&redis, &doc_id, pk_a, Seq::<DeltaAuthor>::new(2))
            .await
            .unwrap();

        assert_eq!(s_a, ambre_core::Seq::<ambre_core::Relay>::new(1));
        assert_eq!(s_b, ambre_core::Seq::<ambre_core::Relay>::new(2));
        assert_eq!(s_a2, ambre_core::Seq::<ambre_core::Relay>::new(3));

        let _ = redis
            .del([
                DocKey::<Clocks>::of(&doc_id).as_str(),
                DocKey::<SeqCounter>::of(&doc_id).as_str(),
            ])
            .await
            .unwrap();
    }

    #[test]
    fn lua_script_contains_key_validation() {
        assert!(CLOCK_AND_SEQ_LUA.contains("CLOCK_MISMATCH"));
        assert!(CLOCK_AND_SEQ_LUA.contains("HGET"));
        assert!(CLOCK_AND_SEQ_LUA.contains("INCR"));
        assert!(CLOCK_AND_SEQ_LUA.contains("+ 1"));
        assert!(CLOCK_AND_SEQ_LUA.contains("HSET"));
    }
}

// Redis integration tests for the flush lock, pending-delta map, and per-field
// presence TTL. Gated by the `db` feature (like the other integration tests) so
// they run under `./run_tests.sh db`, not only behind `test-helpers`.
#[cfg(test)]
mod redis_integration_tests {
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

        // First caller acquires; a concurrent instance cannot while it is held.
        assert!(
            try_acquire_flush_lock(
                &redis,
                &lock_key,
                &LockToken("tokA".to_owned()),
                TimeSpan::<Sec>::new(60)
            )
            .await
            .unwrap()
        );
        assert!(
            !try_acquire_flush_lock(
                &redis,
                &lock_key,
                &LockToken("tokB".to_owned()),
                TimeSpan::<Sec>::new(60)
            )
            .await
            .unwrap()
        );

        // A non-owner (wrong token) must not be able to release it.
        release_flush_lock(&redis, &lock_key, &LockToken("tokB".to_owned()))
            .await
            .unwrap();
        assert!(
            !try_acquire_flush_lock(
                &redis,
                &lock_key,
                &LockToken("tokB".to_owned()),
                TimeSpan::<Sec>::new(60)
            )
            .await
            .unwrap()
        );

        // The real owner releases; the lock is now free again.
        release_flush_lock(&redis, &lock_key, &LockToken("tokA".to_owned()))
            .await
            .unwrap();
        assert!(
            try_acquire_flush_lock(
                &redis,
                &lock_key,
                &LockToken("tokB".to_owned()),
                TimeSpan::<Sec>::new(60)
            )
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
        oidc_state_set(&redis, &csrf, &kept)
            .await
            .expect("oidc state set");
        let taken = oidc_state_take(&redis, &csrf)
            .await
            .expect("oidc state take");
        assert_eq!(
            taken.pkce_verifier_secret.present_stored(str::to_owned),
            "verifier-xyz"
        );
        assert_eq!(taken.nonce.secret(), "nonce-abc");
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
        oidc_state_set(&redis, &csrf, &kept).await.unwrap();
        let ttl: i64 = crate::secrets::token::oidc_state_key(&csrf, |key| redis.ttl(key))
            .await
            .unwrap();
        assert!((1..=600).contains(&ttl), "the sign-in state expires: {ttl}");
        let _ = refresh_delete(&redis, &token).await;
        let _ = oidc_state_take(&redis, &csrf).await;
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
}
