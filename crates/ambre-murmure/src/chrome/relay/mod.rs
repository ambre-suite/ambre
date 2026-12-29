//! The view state of a Murmure page, which the events of the Logic thread
//! feed (`ARCH-018`).

pub use absorb::Notice;
pub use search::{SearchBox, SearchGroup, coverage};

/// How the relay takes in the events of the Logic thread.
mod absorb;
/// The palette, the message menu and the confirmations.
mod actions;
/// The link of a message: its copy, and what the page shows of one it opens.
mod linking;
/// The members, their presence, and the invites.
mod members;
/// The search box state and its result groups.
mod search;
/// The view state of a Murmure page and the visibility of the page.
mod state;

pub use state::{MurmureRelay, PageVisibility, UnprovenThreads};
