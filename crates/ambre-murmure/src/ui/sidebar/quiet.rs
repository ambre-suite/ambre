//! What a mute and a hide change in the channel list (the Murmure sidebar
//! spec, section 3). Both are settings of the user, read from the account:
//! neither touches the membership of the channel.

use super::{Activity, Sidebar, SidebarEntry, SidebarGroup, SpaceActivity};
use ambre_bus::MentionState;
use ambre_bus::{Mentions, Unread};
use ambre_client_core::{ChannelPrefs, ChannelVisibility, Muting, NotifyLevel};
use ambre_core::id::{Channel, Id, Space};

impl Sidebar {
    /// Take the level and the visibility of each channel, as the account
    /// holds them (`SETTINGS-068`).
    pub fn set_prefs(&mut self, prefs: ChannelPrefs) {
        self.prefs = prefs;
    }

    /// The level and the visibility of each channel, as last taken.
    #[must_use]
    pub const fn prefs(&self) -> &ChannelPrefs {
        &self.prefs
    }

    /// The activity `channel` shows: a muted one counts its mentions alone.
    /// Every message of a direct message is written to the user, so a quiet
    /// one still counts them all (`MURMURE-1016`).
    pub(super) fn activity_of(&self, channel: Id<Channel>) -> Activity {
        let activity = self.activity.get(&channel).copied().unwrap_or_default();
        if self.is_direct(channel) {
            return activity;
        }
        quieted(activity, self.muting(channel))
    }

    /// Whether the user quieted `channel`, which then shows dimmed. A direct
    /// message reads the mentions level as every message.
    #[must_use]
    pub fn muting(&self, channel: Id<Channel>) -> Muting {
        if self.is_direct(channel) && self.prefs.level(channel) == Some(NotifyLevel::Mentions) {
            return Muting::Heard;
        }
        self.prefs.muting(channel)
    }

    /// The level the user reads for `channel`: the one in force, and every
    /// message for a direct message that is not quiet.
    #[must_use]
    pub fn level_read(&self, channel: Id<Channel>) -> Option<NotifyLevel> {
        let level = self.level_in_force(channel);
        if self.is_direct(channel) && level != Some(NotifyLevel::Nothing) {
            return Some(NotifyLevel::All);
        }
        level
    }

    /// The levels the user picks from for `channel` (`MURMURE-1015`). A
    /// direct message has no mentions apart from its messages.
    #[must_use]
    pub fn levels_offered(&self, channel: Id<Channel>) -> &'static [NotifyLevel] {
        if self.is_direct(channel) {
            &[NotifyLevel::All, NotifyLevel::Nothing]
        } else {
            &[
                NotifyLevel::All,
                NotifyLevel::Mentions,
                NotifyLevel::Nothing,
            ]
        }
    }

    /// Whether `channel` lights the dot of its space: a hidden channel
    /// lights nothing until a mention.
    pub(super) fn lit(&self, channel: Id<Channel>) -> SpaceActivity {
        let activity = self.activity_of(channel);
        match drawn(self.prefs.visibility(channel), activity) {
            ChannelVisibility::Shown if activity != Activity::None => SpaceActivity::Active,
            ChannelVisibility::Shown | ChannelVisibility::Hidden => SpaceActivity::Quiet,
        }
    }

    /// The channels the user hid, under `space` (`MURMURE-982`).
    #[must_use]
    pub fn hidden_in(&self, space: Option<Id<Space>>) -> Vec<SidebarEntry> {
        let mut entries = self.hidden();
        entries.retain(|entry| self.shows_in(entry.channel, space));
        entries
    }

    /// Every channel the user hid. One whose mention waits is in its own
    /// group, so it is not here.
    #[must_use]
    pub fn hidden(&self) -> Vec<SidebarEntry> {
        let mut entries: Vec<SidebarEntry> = self
            .member_channels()
            .map(|channel| self.entry(channel))
            .filter(|entry| self.drawn(entry) == ChannelVisibility::Hidden)
            .collect();
        super::entries::sort_by_name(&mut entries);
        entries
    }

    /// Whether `space` holds no channel of the user and none to join
    /// (`MURMURE-773`). A channel the user hid counts: the space has it.
    #[must_use]
    pub fn space_is_empty(&self, space: Id<Space>) -> bool {
        let listed = self
            .sections_in(Some(space))
            .iter()
            .any(|section| section.group != SidebarGroup::Direct && !section.entries.is_empty());
        let hidden = self
            .hidden_in(Some(space))
            .iter()
            .any(|entry| !self.is_direct(entry.channel));
        !listed && !hidden
    }

    /// Why a message of another member in `channel` raises a notification,
    /// or `None` when it raises none. A channel at the level Nothing raises
    /// none, whoever the message names (`MURMURE-1014`). A direct message and a mention notify
    /// (`MURMURE-143`). A channel the user set to the all level notifies any
    /// other message (`MURMURE-493`). So does a channel with no level whose
    /// members default it to all (`MURMURE-925`).
    #[must_use]
    pub fn notice_reason(
        &self,
        channel: Id<Channel>,
        mention: MentionState,
    ) -> Option<NoticeReason> {
        if self.level_in_force(channel) == Some(NotifyLevel::Nothing) {
            None
        } else if self.is_direct(channel) {
            Some(NoticeReason::Direct)
        } else if mention == MentionState::Mentioned {
            Some(NoticeReason::Mention)
        } else if self.level_in_force(channel) == Some(NotifyLevel::All) {
            Some(NoticeReason::Level)
        } else {
            None
        }
    }

    /// Whether the sidebar lists `entry`, a channel of the user: a hidden one
    /// shows while a mention waits (`MURMURE-280`, `MURMURE-281`).
    pub(super) fn drawn(&self, entry: &SidebarEntry) -> ChannelVisibility {
        drawn(self.prefs.visibility(entry.channel), entry.activity)
    }
}

/// Why a message raises a notification: the title of the notification
/// follows from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeReason {
    /// The message is in a direct message.
    Direct,
    /// The message names the user.
    Mention,
    /// The user set the channel to the all level.
    Level,
}

/// The activity a channel shows under its muting. A muted channel counts its
/// mentions alone (`MURMURE-275`, `MURMURE-298`): with none, it shows none.
#[must_use]
pub fn quieted(activity: Activity, muting: Muting) -> Activity {
    match (muting, activity) {
        (Muting::Heard, activity) => activity,
        (Muting::Muted, Activity::Count { mentions, .. })
            if mentions != ambre_core::Count::<Mentions>::ZERO =>
        {
            Activity::Count {
                messages: ambre_core::Count::<Unread>::ZERO,
                mentions,
            }
        }
        (Muting::Muted, _) => Activity::None,
    }
}

/// How the sidebar draws a channel of the user that the user set to
/// `visibility`. A hidden channel stays out while it holds no mention of the
/// user, and shows while one waits (`MURMURE-280`, `MURMURE-281`).
#[must_use]
pub fn drawn(visibility: ChannelVisibility, activity: Activity) -> ChannelVisibility {
    match (visibility, activity) {
        (ChannelVisibility::Hidden, Activity::Count { mentions, .. })
            if mentions != ambre_core::Count::<Mentions>::ZERO =>
        {
            ChannelVisibility::Shown
        }
        (visibility, _) => visibility,
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "quiet_tests.rs"]
mod tests;
