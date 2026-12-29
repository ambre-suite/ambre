// ambre-murmure/src/logic/runtime/channels/mod.rs
// ============================================================================
// Murmure channels: route a channel command to its engine, and a remote delta
// to the channel that holds its document. A channel is a set of documents,
// never an entry of `docs` (the Murmure engine spec).
// ============================================================================

use super::*;
use ambre_core::Flag as _;

/// The close of a channel's view, its copy and its reopen.
mod closing;
/// The route of a channel command to its engine.
mod command;
/// The open of a channel, from its listing to its session.
mod opening;
/// The pins of a channel and the read of their messages.
mod pinning;
/// The members and watchers of an open channel.
mod presence;
/// The counts, unread marks, cues and search of the channels.
mod reading;
/// The deltas and snapshots the relay delivers.
mod remote;
/// The read of a whole channel again.
mod rereading;
/// The read cursors, the closed channels and the counts of the channels.
mod state;

pub(crate) use state::{ClosedChannel, Counts, cursored_documents, open_in_channel};
pub use state::{HeldCommand, ReadCursor};

use state::change_ask;
use state::counts_of;
use state::trace_receipt;
