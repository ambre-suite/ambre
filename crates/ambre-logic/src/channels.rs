// Host tests of the Murmure runtime, driven through the Logic dispatcher.

use super::*;
use ambre_bus::{ChannelActivity, ChannelDocument, ChannelDocumentKind, DocumentActivity};
use ambre_bus::{MemberInfo, Mentions, OpenFailure, Relay, Seq, SignedDelta, Unread};
use ambre_murmure::message::Unreadable;
use ambre_murmure::message::{HeldReply, HeldSend, MessageAt, MurmureCommand};
use ambre_murmure::{ChannelState, Position, Sample, ThreadTarget};

/// The unit tests of this module.
#[cfg(test)]
#[path = "channels_tests.rs"]
mod tests;
