use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Mutex, PoisonError};

use axum::http::HeaderMap;

use super::*;

/// How many signalling sockets wait for their admission.
pub(super) enum WaitingSockets {}

impl NarrowCount for WaitingSockets {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("WaitingSocketCount");
}

/// How many signalling messages a seat may still send at once.
pub(super) enum Signals {}

impl NarrowCount for Signals {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SignalCount");
}

/// The most sockets that wait for their admission in all (`CALL-173`). Each holds a message
/// of [`SIGNAL_MESSAGE_MAX`] at most, so the waiting sockets hold 32 MiB of the SFU at most.
pub(super) const WAITING_MAX: Count<WaitingSockets> = Count::new(256);

/// The most sockets one address holds waiting for their admission (`CALL-173`). A page opens
/// one per call, and a reload one more.
pub(super) const WAITING_PER_ADDRESS: Count<WaitingSockets> = Count::new(8);

/// The messages a seat may send in one burst (`CALL-174`). A join, a share and a later offer
/// take a few; a page that resizes its grid sends a choice of videos per change.
pub(super) const SIGNAL_BURST: Count<Signals> = Count::new(32);

/// The time a seat earns one more message back, up to [`SIGNAL_BURST`]: eight per second
/// (`CALL-174`).
pub(super) const SIGNAL_REFILL: Duration = Duration::from_millis(125);

/// The messages the media loop queues to one seat's socket (`CALL-175`). A socket that falls
/// that far behind loses its seat rather than the loop waiting on it.
pub(super) const SIGNAL_QUEUE: usize = 64;

/// The sockets that wait for their admission, in all and by address.
#[derive(Default)]
pub(super) struct Waiting {
    all: Count<WaitingSockets>,
    by_address: HashMap<IpAddr, Count<WaitingSockets>>,
}

/// One socket's place among the sockets that wait for their admission. Its drop frees it.
pub(super) struct WaitingPlace {
    waiting: Arc<Mutex<Waiting>>,
    address: Option<IpAddr>,
}

impl WaitingPlace {
    /// A place for a socket from `address`, or `None` when the SFU holds [`WAITING_MAX`]
    /// waiting sockets, or the address [`WAITING_PER_ADDRESS`] (`CALL-173`). A socket whose
    /// address the SFU cannot tell counts against the whole alone.
    pub(super) fn take(waiting: &Arc<Mutex<Waiting>>, address: Option<IpAddr>) -> Option<Self> {
        let mut held = waiting.lock().unwrap_or_else(PoisonError::into_inner);
        if held.all >= WAITING_MAX {
            return None;
        }
        if let Some(address) = address {
            let of = held.by_address.entry(address).or_insert(Count::ZERO);
            if *of >= WAITING_PER_ADDRESS {
                return None;
            }
            *of = of.incremented();
        }
        held.all = held.all.incremented();
        Some(Self {
            waiting: Arc::clone(waiting),
            address,
        })
    }
}

impl Drop for WaitingPlace {
    fn drop(&mut self) {
        let mut held = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        held.all = held.all.minus(Count::new(1));
        if let Some(address) = self.address
            && let Some(of) = held.by_address.get_mut(&address)
        {
            *of = of.minus(Count::new(1));
            if of.is_zero() {
                held.by_address.remove(&address);
            }
        }
    }
}

/// The address a signalling socket comes from. Caddy on the same host proxies the socket. It
/// sets `X-Forwarded-For` to the address it read and drops any value the client sent. So behind
/// a loopback peer, the last entry names the client: one trusted hop, as the relay reads it.
///
/// A peer on a private network is a proxy the SFU does not trust. It names no one, and its
/// sockets count against the whole alone. A public peer is the client.
pub(super) fn client_address(peer: SocketAddr, headers: &HeaderMap) -> Option<IpAddr> {
    let peer = peer.ip();
    if peer.is_loopback() {
        return headers
            .get_all("x-forwarded-for")
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .next_back()
            .and_then(|last| last.trim().parse().ok());
    }
    let private = match peer {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_unique_local() || v6.is_unicast_link_local(),
    };
    (!private).then_some(peer)
}

/// What a seat may still send: a token bucket of [`SIGNAL_BURST`] messages, one earned back
/// each [`SIGNAL_REFILL`] (`CALL-174`).
pub(super) struct SignalBudget {
    left: Count<Signals>,
    since: Instant,
}

/// Whether a seat's message fits its budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spent {
    Within,
    Over,
}

impl SignalBudget {
    /// A full budget at `now`.
    pub(super) fn new(now: Instant) -> Self {
        Self {
            left: SIGNAL_BURST,
            since: now,
        }
    }

    /// Spends one message at `now`, after the messages earned back since the last spend.
    pub(super) fn spend(&mut self, now: Instant) -> Spent {
        let earned = now
            .saturating_duration_since(self.since)
            .as_millis()
            .checked_div(SIGNAL_REFILL.as_millis())
            .unwrap_or(0);
        let earned = u32::try_from(earned).unwrap_or(u32::MAX);
        if earned > 0 {
            self.left = self.left.plus(Count::new(earned)).min(SIGNAL_BURST);
            self.since = if self.left == SIGNAL_BURST {
                now
            } else {
                self.since + SIGNAL_REFILL.saturating_mul(earned)
            };
        }
        if self.left.is_zero() {
            return Spent::Over;
        }
        self.left = self.left.minus(Count::new(1));
        Spent::Within
    }
}
