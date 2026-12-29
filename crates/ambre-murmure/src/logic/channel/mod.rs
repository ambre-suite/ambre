//! The state of an open channel on the Logic thread
//! (`features/ambre-spec-murmure-engine.md section 3`).
//!
//! A channel is a set of Loro documents, never one (`MURMURE-021`). It holds
//! its `meta` document, its active segment and the segment being closed. It
//! also holds the older segments the view asked for. Each document keeps its own identifier, so a
//! remote delta reaches the one it names and no other (`MURMURE-024`).

pub use amending::{ChangeTarget, Linked};
pub use closing::{Closed, SEGMENT_MESSAGES, SEGMENT_SNAPSHOT_SIZE, SUCCESSOR_RETRY, Successor};
pub(crate) use confirming::reader_view;
pub use finalizing::{FINALIZE_RETRY, FinalSnapshot};
pub use folding::{FOLD_DELAY, FoldSnapshot, Settled};
pub use pin_reading::PinStep;
pub(crate) use pinning::read_pin;
pub use records::SegmentCounts;
use records::{
    content_of, message_map, reaction_summary, segment_entries, summary_of, write_message,
};
pub(crate) use records::{listed_from, live_segments, push_segment_entry, read_messages};
pub use relocating::{Relocated, Replay, Retracted};
pub use sweeping::{SweepStep, Swept};
pub use threading::{Replied, RootProof, SeekStep, ThreadLinked, ThreadTarget};
#[cfg(test)]
pub(crate) use {
    amending::{folded_amendments, recorded_receipts},
    folding::header_fold,
    pinning::PIN_CAP,
    threading::named_receipts,
};

/// A document open for one read alone.
mod alone;
/// The edits and deletes that reach a locked segment.
mod amending;
/// The call messages of a channel.
mod calls;
/// The close of the active segment into its successor.
mod closing;
/// The check of a snapshot another member built.
mod confirming;
/// The finalization of the closing segment, by lease and commit.
mod finalizing;
/// The fold of a final segment's amendments.
mod folding;
/// The documents a channel holds, and what founds one.
mod held;
/// The older segments the view asks for, and their load.
mod older;
/// The words of the pinned messages, read out of each segment alone.
mod pin_reading;
/// The pins of the channel, and their cap.
mod pinning;
/// The read position, the unread counts, the messages and the search.
mod reading;
/// How messages and segment entries sit in their Loro containers.
mod records;
/// The replay of a message the relay refused for a locked segment.
mod relocating;
/// The import of the deltas other members send.
mod remote;
/// A reply to a root: its write, its root proof and its receipt.
mod replying;
/// The seek of a thread's root through the older segments.
mod seeking;
/// The state of an open channel: its documents, its sends and its matches.
mod state;
/// The sweep of the threads a removal names.
mod sweeping;
/// The threads of a channel: a reply, its link and the seek of its root.
mod threading;
/// The sends, reactions, edits and deletes of a member.
mod writing;

pub use state::LinkedOpening;
pub(crate) use state::Matching;
pub use state::{ChannelState, Named, Sent};

use held::{Created, Held};
use state::CloseAsk;
use state::Rotation;
