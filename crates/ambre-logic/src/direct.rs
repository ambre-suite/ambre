// Host tests of the Murmure runtime, driven through the Logic dispatcher.

use super::*;
use ambre_bus::{Authored, Instant};
use ambre_murmure::ChannelType;
use ambre_murmure::message::{DirectMessageDraft, DirectMessageEvent, MurmureEvent};

/// The unit tests of this module.
#[cfg(test)]
#[path = "direct_tests.rs"]
mod tests;
