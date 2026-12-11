// Host tests of the Murmure runtime, driven through the Logic dispatcher.

use super::*;
use ambre_bus::{Authored, Instant, SealedChannelKey};
use ambre_core::{Name, Validated};
use ambre_murmure::message::{PrivateChannelDraft, PublicChannelDraft, SpaceCommand, SpaceEvent};
use ambre_murmure::{ChannelState, ChannelType, Listing, SpaceState};

/// The unit tests of this module.
#[cfg(test)]
#[path = "spaces_tests.rs"]
mod tests;
