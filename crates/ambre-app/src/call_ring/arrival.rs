//! The call a page hands to the Murmure tab it opens (the Murmure calls spec, the ring).
//!
//! A page that shows a document keeps it, so an accept there opens Murmure in a new tab. The
//! page leaves the call in the storage of its tab, which the browser copies into the tab a press
//! opens. The page then clears its own copy, and the new tab reads its copy once.
//!
//! The address of the new tab names nothing. An address that named a call would let any link
//! open the microphone of whoever follows it (the Murmure calls spec, the ring).

use ambre_core::id::{Call, Channel, Id};
use ambre_core::{StaticKey, StorageKeys};

/// The page of Murmure, which names no space and no channel (`ZK-074`).
const PAGE: &str = "/murmure";

/// sessionStorage keys of the channel to show and of the call to join there.
const CHANNEL_KEY: StaticKey<StorageKeys> = StaticKey::new("ambre.ring.channel");
const CALL_KEY: StaticKey<StorageKeys> = StaticKey::new("ambre.ring.call");

/// What a new Murmure tab does once it knows the channels of its user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Arrival {
    /// The direct message to show.
    pub(crate) channel: Id<Channel>,
    /// The call to join there. `None` to write back alone.
    pub(crate) call: Option<Id<Call>>,
}

/// Opens Murmure in a new tab that does `arrival`. The browser opens a tab on a press alone.
pub(super) fn open_murmure(arrival: Arrival) {
    keep(arrival);
    let opened = web_sys::window().and_then(|window| {
        window
            .open_with_url_and_target(PAGE, "_blank")
            .ok()
            .flatten()
    });
    if opened.is_none() {
        tracing::warn!("Ring: the browser opened no tab for the call");
    }
    let _ = take();
}

/// Leaves `arrival` in the storage of this tab.
fn keep(Arrival { channel, call }: Arrival) {
    crate::signin::keep_id(&CHANNEL_KEY, channel);
    if let Some(call) = call {
        crate::signin::keep_id(&CALL_KEY, call);
    }
}

/// Reads and clears what a page left in the storage of this tab.
fn take() -> Option<Arrival> {
    let call = crate::signin::take_id(&CALL_KEY);
    let channel = crate::signin::take_id(&CHANNEL_KEY)?;
    Some(Arrival { channel, call })
}

/// What the page that opened this tab left, once `known` admits its channel. One listing takes
/// it: a channel the user left since is dropped, and a later load of the tab joins nothing.
pub(crate) fn take_if(known: impl FnOnce(Id<Channel>) -> bool) -> Option<Arrival> {
    take().filter(|arrival| known(arrival.channel))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "arrival_tests.rs"]
mod tests;
