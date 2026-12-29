//! The Murmure runtime: every open channel, space and direct message request
//! of one session, and what the relay and the view answer for each
//! (`specs/5-Murmure/features/ambre-spec-murmure-engine.md`).
//!
//! A channel spans several documents, while the engine interface of the Logic
//! runtime takes one. So Murmure keeps its own runtime state here, in its
//! crate, and the Logic runtime routes to it from its dispatch alone
//! (`ARCH-121`).

/// The calls of the open channels.
mod calls;
/// The commands and events of an open channel.
mod channels;
/// The direct message requests and their answers.
mod direct;
/// What a handler owes the other threads.
mod effect;
/// The erasure at the relay of the files a delete names.
mod erasing;
/// The snapshots of the documents that hold no message.
mod headers;
/// The topic and the category of a channel.
mod placing;
/// The removals of a member from a channel.
mod removals;
/// The close of a full segment into its successor.
mod segments;
/// The open spaces and the channels they list.
mod spaces;
/// The state of one session and the outcome of its handlers.
mod state;
/// The reads and plants of the host tests.
#[cfg(feature = "testing")]
mod testing;
/// The threads of a channel: their open and the seek of a root.
mod threads;
/// The channels of the user this session never opened.
mod unopened;
/// The threads a receipt vouched for, and the heads that wait for a verdict.
mod vouching;

pub use channels::{HeldCommand, ReadCursor};
pub use direct::refusal_event;
pub use effect::{Effect, StoreWrite, UiEvent};
pub use state::Runtime;
