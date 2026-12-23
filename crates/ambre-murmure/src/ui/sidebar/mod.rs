//! The channel list of the sidebar (the Murmure layout spec, section 3).
//!
//! A value the view rebuilds from what the Logic thread hands it. That is the
//! channels of the user, the catalogue of each open space, the activity marks
//! and the names of open channels. It sends nothing, so drawing the
//! sidebar opens no channel and moves no read cursor.

pub use calls::{LiveCall, LiveCalls, Seated};
pub use folds::{
    DrawnSection, Folding, Folds, HiddenMark, Kept, Narrowing, UnreadChannels, fold,
    unread_channels,
};
pub use requests::{DirectRequests, RequestRow, awaiting_title, request_title};

/// The calls live in the channels of the sidebar.
mod calls;
/// The groups, the entries and the sections of the channel list.
mod entries;
/// The folds of the sections, and the narrowing to unread channels.
mod folds;
/// What a mute and a hide change, and which message notifies.
pub(crate) mod quiet;
/// The direct messages that wait for this user's answer.
mod requests;

pub use entries::{
    Activity, PhoneTab, ShownMark, Sidebar, SidebarEntry, SidebarGroup, SidebarSection,
    SpaceActivity, SpaceHead, SpaceRanks,
};
