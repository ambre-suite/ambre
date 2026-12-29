use ambre_bus::{
    ChannelDocument, ChannelDocumentKind, ChannelName, DirectMember, DocumentActivity,
    MemberChannel, SealedChannelKey,
};
use ambre_core::{DocType, FixedBytes};

use super::*;
use crate::error::{Part, SyncError};
use crate::http::Reported as _;

pub(crate) use gate::{Deferral, Hold, LogGate};
#[cfg(test)]
use join::wrap_join_key;
#[cfg(test)]
pub(crate) use join::{InvitedKeys, check_pinned, direct_message_request, self_join_entry};
pub(crate) use listing::digest_of;
#[cfg(test)]
pub(crate) use listing::join_key;
pub(crate) use listing::{
    MemberListing, channel_documents, seal_channel_key, sealed_under, unseal_channel_key,
};
#[cfg(test)]
use listing::{listed_keys, open_channel_names};
#[cfg(test)]
pub(crate) use read::activity_of;

/// The creations of a channel: the channel itself, its name, its segments, its amendments and its threads.
mod create;
/// The gate of a channel document while its log walks again under the rule of a space.
mod gate;
/// The joins and the departures of a channel, and the creation of a direct message.
mod join;
/// The listings of the channels of a space or of a member, and the sealed keys they carry.
mod listing;
/// The open of a channel, its listing, the walk of its log and its keys.
mod open;
pub(crate) use open::ActivityFetch;
/// The read cursors of the channels, and the activity the relay counts for them.
mod read;
/// The direct messages that wait for this user's answer, and the answers.
mod requests;
pub(crate) use requests::{LeaveRoute, depart};
/// The unit tests of the listings and the open of a channel.
#[cfg(test)]
#[path = "open_tests.rs"]
pub(crate) mod tests;
