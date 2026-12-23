//! The open sockets of each device that subscribed to push (`PUSH-008`).
//!
//! A device with an open socket notifies on its own, so the relay skips it
//! (`PUSH-015`). Every instance reads the same set, so a socket held by
//! one instance silences the push another instance sends. Each claim lapses
//! on its own unless its socket renews it, so an instance that dies leaves
//! no device silent for long.

use super::*;

use ambre_core::id::PushSubscription;
use rustis::commands::SortedSetCommands;

use crate::redis_keys::PushOnlineKey;
use crate::ws::ConnectionId;

/// How long a claim of an open socket holds without a renewal: three periods
/// of the socket's membership sweep, which renews it.
pub const ONLINE_CLAIM: TimeSpan<Sec> = TimeSpan::<Sec>::new(90);

/// Records, or renews, the socket `connection` as open on the device of
/// `subscription`. The store's own clock scores the claim, so the clocks of
/// the instances never disagree.
pub async fn device_online(
    redis: &Client,
    subscription: &Id<PushSubscription>,
    connection: &ConnectionId,
) -> Result<(), AppError> {
    const LUA: &str = r#"
local now = redis.call('TIME')
local ms = tonumber(now[1]) * 1000 + math.floor(tonumber(now[2]) / 1000)
local ttl = tonumber(ARGV[1]) * 1000
redis.call('ZREMRANGEBYSCORE', KEYS[1], '-inf', ms)
redis.call('ZADD', KEYS[1], ms + ttl, ARGV[2])
redis.call('PEXPIRE', KEYS[1], ttl)
return 1
"#;
    let key = PushOnlineKey::of(subscription);
    let ttl = ONLINE_CLAIM.get().to_string();
    let _: i64 = redis
        .eval(LUA, [key.as_str()], [ttl.as_str(), connection.as_str()])
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("device online", e)))?;
    Ok(())
}

/// Drops the claim of `connection` on the device of `subscription`: its
/// socket closed.
pub async fn device_offline(
    redis: &Client,
    subscription: &Id<PushSubscription>,
    connection: &ConnectionId,
) -> Result<(), AppError> {
    let key = PushOnlineKey::of(subscription);
    let _: usize = redis
        .zrem(key.as_str(), connection.as_str())
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("device offline", e)))?;
    Ok(())
}

/// Whether a socket holds the device of `subscription` open now
/// (`PUSH-015`).
pub async fn device_is_online(
    redis: &Client,
    subscription: &Id<PushSubscription>,
) -> Result<bool, AppError> {
    const LUA: &str = r#"
local now = redis.call('TIME')
local ms = tonumber(now[1]) * 1000 + math.floor(tonumber(now[2]) / 1000)
return redis.call('ZCOUNT', KEYS[1], '(' .. ms, '+inf')
"#;
    let key = PushOnlineKey::of(subscription);
    let open: i64 = redis
        .eval(LUA, [key.as_str()], Vec::<&str>::new())
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("device online read", e)))?;
    Ok(open > 0)
}
