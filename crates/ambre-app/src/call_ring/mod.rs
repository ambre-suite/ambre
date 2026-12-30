//! The ring of the page (the Murmure calls spec, section 3, the ring).
//!
//! `ambre_murmure::ui::call_ring` decides each step. [`page`] holds the state of the page.
//! That is the ring the alert reads, the timer of its timeout and the tone. It also holds what
//! the caller reads once a ring ends with no answer. A step asks the page to join, to write a decline, or to
//! hang up, and [`page`] does it.
//!
//! Every open page of the user rings, so three things pass between the tabs. A page says that it
//! answered ([`tabs`]). It takes the turn to sound ([`tone`]). It hands a new tab the call to
//! join ([`arrival`]).

/// The call a page hands to the tab it opens.
pub(crate) mod arrival;
/// The line of a call nobody answered.
mod missed;
/// The state of the ring, and its steps.
mod page;
/// The words the tabs of the user say of a ring.
mod tabs;
/// The tone of a ring, on one page alone.
mod tone;

#[cfg(test)]
pub(crate) use page::a_moment;
pub(crate) use page::{
    Answers, accept, admitted, answered, clear_notice, decline, heard, hung_up, install, ring,
    started, unanswered,
};
