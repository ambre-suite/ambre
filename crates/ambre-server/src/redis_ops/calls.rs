//! A call lives in the store alone, under a time to live (`SRV-250`): its
//! seats, its holds, the call a channel holds, and its roster.

use super::*;

/// What a join gets from the state of a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallJoin {
    /// The session holds a seat. The room of the call, and the sender index the session
    /// holds, which no earlier join of the call held (`CALL-056`).
    Admitted {
        room: FixedBytes<ambre_core::RoomPseudonym>,
        sender: ambre_core::Seq<ambre_core::SenderIndex>,
    },
    /// The call refuses the session, which the relay states in a notice.
    Refused(ambre_protocol::signaling::CallRefusal),
}

/// Whether a seat still holds its call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallHold {
    /// The state of the call and the seat are in the store, under a fresh time to live. The
    /// seats whose field expired since the last heartbeat of any seat are gone, and the relay
    /// announces their leave (`CALL-063`).
    Held {
        gone: Vec<ambre_core::Seq<ambre_core::SenderIndex>>,
    },
    /// The state of the call or the seat is gone: the call ended for this seat.
    Lost,
}

/// Whether a first frame starts its call or joins one that runs (`CALL-068`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallOpening {
    /// The call runs: a join of a call the store holds no state of is refused as ended.
    Join,
    /// The join creates the state of the call when the store holds none.
    Start,
}

impl CallOpening {
    /// The word the join script reads.
    const fn word(self) -> &'static str {
        match self {
            Self::Join => "join",
            Self::Start => "start",
        }
    }
}

/// The most seats one signing key holds in one call at once: the devices of
/// one member (`SRV-306`). Past it, the
/// member reads the call as full, and the other members keep their seats.
const MEMBER_SEAT_CAP: ambre_core::Count<ambre_protocol::signaling::CallParticipants> =
    ambre_core::Count::new(4);

/// The most sender indexes one signing key takes in one call. An index is
/// never given back, so a member who joins and leaves in a loop would spend
/// every index of the call. Past it, the member reads the call as exhausted
/// (`SRV-306`).
const MEMBER_JOIN_CAP: ambre_core::Seq<ambre_core::SenderIndex> = ambre_core::Seq::new(256);

/// Takes a seat of `call` for the session of `key`, in one script (`SRV-248`).
///
/// A start creates the state of the call in `channel`, under the room pseudonym `room`, which
/// the caller draws from the generator of the OS. A join of a call with no state is refused as
/// ended, so a lost or ended call never starts again (`CALL-068`). A later join reads the room
/// the start stored.
///
/// The script takes the seat and the index at once. So two joins never both take the
/// last seat under the cap (`CALL-021`), nor one sender index (`CALL-056`). The counter of the
/// call only grows, and a leave gives no index back. One key holds at most
/// [`MEMBER_SEAT_CAP`] seats and takes at most [`MEMBER_JOIN_CAP`] indexes (`SRV-306`). Every
/// key, and the field of the seat, take the time to live `ttl`.
///
/// # Errors
/// A store error, or an answer the script does not write.
pub async fn join_call(
    redis: &Client,
    call: &Id<ambre_core::id::Call>,
    channel: &Id<Channel>,
    key: &FixedBytes<PublicKey>,
    room: &FixedBytes<ambre_core::RoomPseudonym>,
    opening: CallOpening,
    ttl: TimeSpan<Sec>,
) -> Result<CallJoin, AppError> {
    use ambre_protocol::signaling::{CallRefusal, PARTICIPANT_CAP};
    // HKEYS skips a field whose time to live ran out, so a seat no heartbeat holds counts
    // for nothing.
    const LUA: &str = r#"
if redis.call('EXISTS', KEYS[1]) == 0 then
    if ARGV[7] ~= 'start' then return {'ended'} end
    redis.call('HSET', KEYS[1], 'channel', ARGV[1], 'room', ARGV[2], 'next', 0)
end
local state = redis.call('HMGET', KEYS[1], 'channel', 'room', 'next')
if state[1] ~= ARGV[1] then return {'channel'} end
if #redis.call('HKEYS', KEYS[2]) >= tonumber(ARGV[4]) then return {'full'} end
local held = 0
for _, holder in ipairs(redis.call('HVALS', KEYS[2])) do
    if holder == ARGV[3] then held = held + 1 end
end
if held >= tonumber(ARGV[8]) then return {'full'} end
local taken = tonumber(redis.call('HGET', KEYS[1], 'taken:' .. ARGV[3])) or 0
if taken >= tonumber(ARGV[9]) then return {'exhausted'} end
local sender = tonumber(state[3])
if sender >= tonumber(ARGV[5]) then return {'exhausted'} end
redis.call('HSET', KEYS[1], 'next', sender + 1)
redis.call('HINCRBY', KEYS[1], 'taken:' .. ARGV[3], 1)
redis.call('HSET', KEYS[2], tostring(sender), ARGV[3])
redis.call('HEXPIRE', KEYS[2], ARGV[6], 'FIELDS', 1, tostring(sender))
redis.call('SADD', KEYS[4], tostring(sender))
for i = 1, 4 do redis.call('EXPIRE', KEYS[i], ARGV[6]) end
return {'admitted', state[2], tostring(sender)}
"#;
    let keys = crate::redis_keys::CallStateKeys::of(call);
    let answer: Vec<String> = redis
        .eval(
            LUA,
            keys.texts(),
            [
                channel.to_string(),
                room.to_hex(),
                key.to_hex(),
                PARTICIPANT_CAP.get().to_string(),
                ambre_core::SENDER_INDEX_LIMIT.get().to_string(),
                ttl.get().to_string(),
                opening.word().to_owned(),
                MEMBER_SEAT_CAP.get().to_string(),
                MEMBER_JOIN_CAP.get().to_string(),
            ],
        )
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("call join", e)))?;
    let malformed = || AppError::Internal(format!("a call join answered {answer:?}"));
    match answer.as_slice() {
        [word] if word == "channel" => Ok(CallJoin::Refused(CallRefusal::NotMember)),
        [word] if word == "full" => Ok(CallJoin::Refused(CallRefusal::Full)),
        [word] if word == "exhausted" => Ok(CallJoin::Refused(CallRefusal::Exhausted)),
        [word] if word == "ended" => Ok(CallJoin::Refused(CallRefusal::Ended)),
        [word, room, sender] if word == "admitted" => Ok(CallJoin::Admitted {
            room: FixedBytes::from_hex(room).map_err(|_| malformed())?,
            sender: ambre_core::Seq::new(sender.parse().map_err(|_| malformed())?),
        }),
        _ => Err(malformed()),
    }
}

/// Keeps the signed join the seat of `sender` announced, under the time to live of its seat.
/// Only the first announce of a seat counts: a second one changes nothing, and reads `false`.
///
/// # Errors
/// A store error.
pub async fn announce_join(
    redis: &Client,
    call: &Id<ambre_core::id::Call>,
    sender: ambre_core::Seq<ambre_core::SenderIndex>,
    join: &ambre_core::Payload<ambre_core::SignedJoins>,
    ttl: TimeSpan<Sec>,
) -> Result<bool, AppError> {
    const LUA: &str = r#"
if redis.call('HEXISTS', KEYS[2], ARGV[1]) == 0 then return 0 end
if redis.call('HSETNX', KEYS[3], ARGV[1], ARGV[2]) == 0 then return 0 end
redis.call('HEXPIRE', KEYS[3], ARGV[3], 'FIELDS', 1, ARGV[1])
redis.call('EXPIRE', KEYS[3], ARGV[3])
return 1
"#;
    let keys = crate::redis_keys::CallStateKeys::of(call);
    let kept: i64 = redis
        .eval(
            LUA,
            keys.texts(),
            [
                sender.get().to_string(),
                hex::encode(join.as_bytes()),
                ttl.get().to_string(),
            ],
        )
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("call announce", e)))?;
    Ok(kept == 1)
}

/// Each seat of `call` but the one of `except` that announced its join, by sender index.
///
/// # Errors
/// A store error. A field the relay did not write is skipped.
pub async fn seated(
    redis: &Client,
    call: &Id<ambre_core::id::Call>,
    except: ambre_core::Seq<ambre_core::SenderIndex>,
) -> Result<Vec<ambre_protocol::signaling::Seated>, AppError> {
    let keys = crate::redis_keys::CallStateKeys::of(call);
    let joins: std::collections::HashMap<String, String> = redis
        .hgetall(keys.joins.as_str())
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("call roster", e)))?;
    let mut seated: Vec<_> = joins
        .into_iter()
        .filter_map(|(sender, join)| {
            Some(ambre_protocol::signaling::Seated {
                sender: ambre_core::Seq::new(sender.parse().ok()?),
                join: ambre_core::Payload::new(hex::decode(join).ok()?),
            })
        })
        .filter(|seated| seated.sender != except)
        .collect();
    seated.sort_by_key(|seated| seated.sender);
    Ok(seated)
}

/// The heartbeat of the seat of `sender` in the call state of `room`. It refreshes the time
/// to live of every key of `call`, and of the fields of this seat. A state, a room or a seat
/// the store lost reads
/// [`CallHold::Lost`], and the call ends for that seat (`SRV-249`).
///
/// # Errors
/// A store error.
pub async fn hold_call(
    redis: &Client,
    call: &Id<ambre_core::id::Call>,
    sender: ambre_core::Seq<ambre_core::SenderIndex>,
    room: &FixedBytes<ambre_core::RoomPseudonym>,
    ttl: TimeSpan<Sec>,
) -> Result<CallHold, AppError> {
    // Another room is a fresh call that a join started after this one was lost.
    const LUA: &str = r#"
if redis.call('HGET', KEYS[1], 'room') ~= ARGV[3] then return {'lost'} end
if redis.call('HEXISTS', KEYS[2], ARGV[1]) == 0 then return {'lost'} end
for i = 1, 4 do redis.call('EXPIRE', KEYS[i], ARGV[2]) end
redis.call('HEXPIRE', KEYS[2], ARGV[2], 'FIELDS', 1, ARGV[1])
if redis.call('HEXISTS', KEYS[3], ARGV[1]) == 1 then
    redis.call('HEXPIRE', KEYS[3], ARGV[2], 'FIELDS', 1, ARGV[1])
end
local answer = {'held'}
for _, sender in ipairs(redis.call('SMEMBERS', KEYS[4])) do
    if redis.call('HEXISTS', KEYS[2], sender) == 0 then
        redis.call('SREM', KEYS[4], sender)
        redis.call('HDEL', KEYS[3], sender)
        table.insert(answer, sender)
    end
end
return answer
"#;
    let keys = crate::redis_keys::CallStateKeys::of(call);
    let held: Vec<String> = redis
        .eval(
            LUA,
            keys.texts(),
            [
                sender.get().to_string(),
                ttl.get().to_string(),
                room.to_hex(),
            ],
        )
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("call hold", e)))?;
    match held.split_first() {
        Some((word, gone)) if word == "held" => Ok(CallHold::Held {
            gone: gone
                .iter()
                .filter_map(|sender| sender.parse().ok())
                .map(ambre_core::Seq::new)
                .collect(),
        }),
        _ => Ok(CallHold::Lost),
    }
}

/// What the key of the live call of a channel answers a start (`CALL-160`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelCall {
    /// The key now names the call of the start: the start creates that call.
    Taken,
    /// The key names another call: the start joins that call in its place.
    Held(Id<ambre_core::id::Call>),
}

/// Makes `call` the live call of `channel`, unless the key names another call (`CALL-160`).
///
/// The key takes `call` when it names no call, names `call` already, or names `stale`. The
/// caller passes as `stale` a call that the store refused as ended. So a call lost with no last
/// leave never holds the channel (`CALL-161`). The key takes the time to live `ttl`. One key in
/// one script, so two racing starts never both take it.
///
/// # Errors
/// A store error, or a key that holds no call identifier.
pub async fn claim_channel_call(
    redis: &Client,
    channel: &Id<Channel>,
    call: &Id<ambre_core::id::Call>,
    stale: Option<&Id<ambre_core::id::Call>>,
    ttl: TimeSpan<Sec>,
) -> Result<ChannelCall, AppError> {
    const LUA: &str = r#"
local held = redis.call('GET', KEYS[1])
if held == false or held == ARGV[1] or held == ARGV[2] then
    redis.call('SET', KEYS[1], ARGV[1], 'EX', ARGV[3])
    return {'taken'}
end
return {'held', held}
"#;
    let key = crate::redis_keys::ChannelCallKey::of(channel);
    let answer: Vec<String> = redis
        .eval(
            LUA,
            [key.as_str()],
            [
                call.to_string(),
                stale.map(ToString::to_string).unwrap_or_default(),
                ttl.get().to_string(),
            ],
        )
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("channel call claim", e)))?;
    let malformed = || AppError::Internal(format!("a channel call claim answered {answer:?}"));
    match answer.as_slice() {
        [word] if word == "taken" => Ok(ChannelCall::Taken),
        [word, held] if word == "held" => Id::<ambre_core::id::Call>::parse_str(held)
            .map(ChannelCall::Held)
            .map_err(|_| malformed()),
        _ => Err(malformed()),
    }
}

/// Refreshes the time to live of the key of the live call of `channel` while it names `call`.
/// The heartbeat of each seat runs it, so the key lives as long as the state of the call.
///
/// # Errors
/// A store error.
pub async fn hold_channel_call(
    redis: &Client,
    channel: &Id<Channel>,
    call: &Id<ambre_core::id::Call>,
    ttl: TimeSpan<Sec>,
) -> Result<(), AppError> {
    const LUA: &str = r#"
if redis.call('GET', KEYS[1]) == ARGV[1] then redis.call('EXPIRE', KEYS[1], ARGV[2]) end
return 0
"#;
    let key = crate::redis_keys::ChannelCallKey::of(channel);
    let _: i64 = redis
        .eval(
            LUA,
            [key.as_str()],
            [call.to_string(), ttl.get().to_string()],
        )
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("channel call hold", e)))?;
    Ok(())
}

/// Deletes the key of the live call of `channel` while it names `call`. The last leave of
/// `call` runs it, so the next start of the channel creates a call.
///
/// # Errors
/// A store error.
pub async fn release_channel_call(
    redis: &Client,
    channel: &Id<Channel>,
    call: &Id<ambre_core::id::Call>,
) -> Result<(), AppError> {
    const LUA: &str = r#"
if redis.call('GET', KEYS[1]) == ARGV[1] then redis.call('DEL', KEYS[1]) end
return 0
"#;
    let key = crate::redis_keys::ChannelCallKey::of(channel);
    let _: i64 = redis
        .eval(LUA, [key.as_str()], [call.to_string()])
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("channel call release", e)))?;
    Ok(())
}

/// Takes the seat of `sender` out of `call`, and answers whether it was the last
/// (`CALL-069`). The last one out deletes every key of the call: a later join is refused as
/// ended (`CALL-068`). A seat already gone counts as no last leave, so one end is written once.
///
/// # Errors
/// A store error.
pub async fn leave_call(
    redis: &Client,
    call: &Id<ambre_core::id::Call>,
    sender: ambre_core::Seq<ambre_core::SenderIndex>,
) -> Result<ambre_protocol::signaling::Departure, AppError> {
    use ambre_protocol::signaling::Departure;
    const LUA: &str = r#"
local held = redis.call('HDEL', KEYS[2], ARGV[1])
redis.call('HDEL', KEYS[3], ARGV[1])
redis.call('SREM', KEYS[4], ARGV[1])
if #redis.call('HKEYS', KEYS[2]) == 0 then
    redis.call('DEL', KEYS[1], KEYS[2], KEYS[3], KEYS[4])
    return held
end
return 0
"#;
    let keys = crate::redis_keys::CallStateKeys::of(call);
    let last: i64 = redis
        .eval(LUA, keys.texts(), [sender.get().to_string()])
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("call leave", e)))?;
    Ok(if last == 1 {
        Departure::Last
    } else {
        Departure::Others
    })
}

/// Who is in `call`, for an ask from a member of `channel` (`CALL-070`): the signed join of
/// each seat that still holds its field. A call of another channel reads as one with no state
/// (`CALL-071`). The script reads, and writes nothing (`CALL-072`).
///
/// # Errors
/// A store error.
pub async fn call_roster(
    redis: &Client,
    call: &Id<ambre_core::id::Call>,
    channel: &Id<Channel>,
) -> Result<ambre_protocol::signaling::CallRoster, AppError> {
    use ambre_protocol::signaling::{CallRoster, Seated};
    // HKEYS skips a seat whose time to live ran out. So a crashed seat drops out before the
    // heartbeat of another finds it gone, and a call with no seat left reads as gone.
    const LUA: &str = r#"
if redis.call('HGET', KEYS[1], 'channel') ~= ARGV[1] then return {'gone'} end
local seats = redis.call('HKEYS', KEYS[2])
if #seats == 0 then return {'gone'} end
local answer = {'live'}
for _, sender in ipairs(seats) do
    local join = redis.call('HGET', KEYS[3], sender)
    if join then
        table.insert(answer, sender)
        table.insert(answer, join)
    end
end
return answer
"#;
    let keys = crate::redis_keys::CallStateKeys::of(call);
    let read: Vec<String> = redis
        .eval(LUA, keys.texts(), [channel.to_string()])
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("call roster", e)))?;
    let Some((word, seats)) = read.split_first() else {
        return Ok(CallRoster::Gone);
    };
    if word != "live" {
        return Ok(CallRoster::Gone);
    }
    let mut seated: Vec<Seated> = seats
        .as_chunks::<2>()
        .0
        .iter()
        .filter_map(|[sender, join]| {
            Some(Seated {
                sender: ambre_core::Seq::new(sender.parse().ok()?),
                join: ambre_core::Payload::new(hex::decode(join).ok()?),
            })
        })
        .collect();
    seated.sort_by_key(|seated| seated.sender);
    Ok(CallRoster::Live(seated))
}

/// The live call each key of `channels` names, in the order asked, as one read of the store
/// (`CALL-162`). `None` where the key is absent or holds no call identifier. It writes nothing.
///
/// # Errors
/// A store error.
pub async fn channel_calls(
    redis: &Client,
    channels: &[Id<Channel>],
) -> Result<Vec<Option<Id<ambre_core::id::Call>>>, AppError> {
    if channels.is_empty() {
        return Ok(Vec::new());
    }
    let keys: Vec<String> = channels
        .iter()
        .map(|channel| {
            crate::redis_keys::ChannelCallKey::of(channel)
                .as_str()
                .to_owned()
        })
        .collect();
    let held = redis
        .mget::<Vec<Option<String>>>(keys)
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("channel calls", e)))?;
    Ok(held
        .into_iter()
        .map(|call| Id::<ambre_core::id::Call>::parse_str(&call?).ok())
        .collect())
}
