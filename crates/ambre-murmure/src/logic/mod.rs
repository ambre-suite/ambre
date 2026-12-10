//! The Logic-thread half of Murmure: the engine states, the documents they
//! hold, and the checks each delta passes (`UI-THREAD-062`).
//!
//! No module here runs on the UI thread. A view reads the engine through the
//! events of [`crate::message`] alone, and may name a plain value of a module
//! here, never a state.

/// The files a message names by address.
pub(crate) mod attachment;
/// The call message of a channel and its states.
pub mod call;
/// The engine state of one open channel.
pub(crate) mod channel;
/// The check and the import of a segment delta.
pub(crate) mod delta;
/// The refusals of the engine.
pub(crate) mod error;
/// The roster of an open space, and the presence of its members.
pub(crate) mod members;
/// The members and channels a body names as marks.
pub(crate) mod mention;
/// The documents and deltas a channel gathers before it opens.
pub(crate) mod opening;
/// The emoji each member adds to a message.
pub(crate) mod reaction;
/// The Murmure runtime of one session.
pub mod runtime;
/// The persisted shape of a Murmure document.
pub mod schema;
/// The query of a message search and its fold.
pub(crate) mod search;
/// The relay's order of the messages of a segment.
pub(crate) mod sequence;
/// The identity a document writes under in this session.
pub(crate) mod session;
/// The engine state of one open space.
pub(crate) mod space;
/// The text and line styles a body carries as marks.
pub(crate) mod style;
/// The watch and typing samples of an open channel.
pub(crate) mod watchers;

/// The tests of the amendments of a locked segment.
#[cfg(test)]
mod amending_tests;
/// The tests of the files a message carries.
#[cfg(test)]
mod attachment_tests;
/// The tests of the authorship check.
#[cfg(test)]
mod authorship_tests;
/// The tests of the call message.
#[cfg(test)]
mod call_tests;
/// The tests of the engine core.
#[cfg(test)]
mod channel_tests;
/// The tests of the close of the active segment.
#[cfg(test)]
mod closing_tests;
/// The convergence tests over generated interleavings.
// Host only: proptest does not build on wasm32.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod convergence_tests;
/// The tests of the edit and the delete of a message.
#[cfg(test)]
mod edit_tests;
/// The tests of the finalization of a closing segment.
#[cfg(test)]
mod finalizing_tests;
/// The values the unit tests of the engine share.
#[cfg(test)]
mod fixtures;
/// The tests of the fold of a final segment.
#[cfg(test)]
mod folding_tests;
/// The tests of the mentions of a message.
#[cfg(test)]
mod mention_tests;
/// The tests of the reactions of a message.
#[cfg(test)]
mod reaction_tests;
/// The frozen readings of each stored value, per schema version.
#[cfg(test)]
#[path = "schema_reading_tests.rs"]
mod schema_reading;
/// The frozen key set and value types, per schema version.
#[cfg(test)]
#[path = "schema_shape_tests.rs"]
mod schema_shape;
/// The tests of the space document and its catalogue.
#[cfg(test)]
mod space_tests;
/// The tests of the style marks.
#[cfg(test)]
mod style_tests;
/// The tests of the threads of a channel.
#[cfg(test)]
mod thread_tests;
/// The tests of the relay order and the unread count.
#[cfg(test)]
mod unread_tests;

#[cfg(test)]
pub(crate) use fixtures::fit_name;
