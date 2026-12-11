//! The bounds of the queues between the threads, fixed at compile time.

#[cfg(target_arch = "wasm32")]
use ambre_bus::conduit::{self, Marks};

/// Capacity of every inter-thread queue.
///
/// Deliberately generous: P3 traffic is request/response and never approaches
/// it. The hot viewport path is coalesced to <=1 send/frame on the UI side
/// (see `TrameView`). It exists purely as a safety bound so a momentarily-slow
/// consumer cannot grow an unbounded queue in the shared heap.
#[cfg(any(target_arch = "wasm32", test))]
pub(super) const CHANNEL_CAPACITY: ambre_core::Bounded<ambre_bus::conduit::ChannelSlots> =
    ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<1024>();

/// Sync events held past a full channel. At the high mark, four channels'
/// worth, the worker stops reading the relay. At the low mark, one channel's
/// worth, it starts again (`ambre-spec-budgets.md section 6`, `SYNC-059`).
/// The match runs at compile time. A low mark that is not below the high one
/// is thus a build error.
#[cfg(target_arch = "wasm32")]
pub(super) const SYNC_INBOX_MARKS: Marks = match Marks::new(
    conduit::backlog(CHANNEL_CAPACITY, 4),
    conduit::backlog(CHANNEL_CAPACITY, 1),
) {
    Some(marks) => marks,
    None => panic!("the inbox marks are a pair"),
};
