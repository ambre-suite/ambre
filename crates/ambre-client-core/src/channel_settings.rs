//! The settings of the user that each name one channel: its notification
//! level and whether the sidebar shows it (the Murmure sidebar spec,
//! `SETTINGS-068`).
//!
//! A static setting has one frozen key. A channel setting has a frozen
//! prefix, and the key of each entry is that prefix followed by the
//! hyphenated identifier of its channel. Each entry is then its own
//! last-writer-wins value of the `murmure` section, so two devices that set
//! two channels apart keep both choices (`SETTINGS-004`).

use std::collections::{HashMap, HashSet};
use std::marker::PhantomData;

use ambre_core::id::{Channel, Id};
use ambre_core::{SettingKeys, StaticKey};

use crate::settings::{SettingWord, SettingsSection};

/// A value a channel setting may hold, written as a word.
///
/// Unlike [`crate::SettingValue`], it declares no default. An absent entry
/// carries a meaning that its reader states. An unset level takes the
/// threshold rule of the notifications spec. An unset visibility shows the
/// channel.
pub trait ChannelValue: Clone + PartialEq {
    /// The word the settings document stores for this value.
    fn to_word(&self) -> SettingWord;

    /// The value a stored word spells, `None` for a word this release does
    /// not know: it then reads as unset (`SETTINGS-021`).
    fn from_word(word: &SettingWord) -> Option<Self>;
}

/// How a channel calls for the user (the Murmure notifications spec).
///
/// The level the interface reads, and the one the push of a closed tab will
/// copy to the relay. It is stored under [`catalogue::CHANNEL_LEVEL`]
/// (`SETTINGS-068`). A channel with no entry takes the default the
/// notifications spec states for its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum NotifyLevel {
    /// Every message of another member calls.
    All,
    /// A mention of the user or of the channel calls, and nothing else: the
    /// level a mute sets.
    Mentions,
    /// Nothing calls.
    Nothing,
}

impl NotifyLevel {
    /// Whether the user chose to quiet the channel: the sidebar dims it and
    /// counts its mentions alone (the Murmure sidebar spec).
    #[must_use]
    pub const fn muting(self) -> Muting {
        match self {
            Self::All => Muting::Heard,
            Self::Mentions | Self::Nothing => Muting::Muted,
        }
    }
}

impl ChannelValue for NotifyLevel {
    fn to_word(&self) -> SettingWord {
        SettingWord::new(match self {
            Self::All => "all",
            Self::Mentions => "mentions",
            Self::Nothing => "none",
        })
    }

    fn from_word(word: &SettingWord) -> Option<Self> {
        match word.as_str() {
            "all" => Some(Self::All),
            "mentions" => Some(Self::Mentions),
            "none" => Some(Self::Nothing),
            _ => None,
        }
    }
}

/// Whether the user muted a channel, as the sidebar draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Muting {
    /// The channel counts its messages, the default.
    #[default]
    Heard,
    /// The channel shows dimmed, and counts its mentions alone.
    Muted,
}

/// Whether the sidebar lists a channel the user belongs to (the Murmure
/// sidebar spec).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum ChannelVisibility {
    /// The sidebar lists the channel, the default.
    #[default]
    Shown,
    /// The sidebar leaves the channel out until a mention.
    Hidden,
}

impl ChannelValue for ChannelVisibility {
    fn to_word(&self) -> SettingWord {
        SettingWord::new(match self {
            Self::Shown => "shown",
            Self::Hidden => "hidden",
        })
    }

    fn from_word(word: &SettingWord) -> Option<Self> {
        match word.as_str() {
            "shown" => Some(Self::Shown),
            "hidden" => Some(Self::Hidden),
            _ => None,
        }
    }
}

/// The key of one channel entry inside its section: the frozen prefix, then
/// the hyphenated identifier of the channel.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ChannelSettingKey(String);

impl ChannelSettingKey {
    /// The stored text of the key.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A family of settings, one entry per channel: its section, its frozen
/// prefix and its value type (`SETTINGS-068`).
pub struct ChannelSetting<V> {
    section: SettingsSection,
    prefix: StaticKey<SettingKeys>,
    value: PhantomData<fn() -> V>,
}

impl<V> Clone for ChannelSetting<V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V> Copy for ChannelSetting<V> {}

impl<V> std::fmt::Debug for ChannelSetting<V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ChannelSetting({}.{}*)",
            self.section.word(),
            self.prefix.as_str()
        )
    }
}

impl<V: ChannelValue> ChannelSetting<V> {
    /// Declares a family. The prefix is frozen once released
    /// (`SETTINGS-020`).
    #[must_use]
    pub const fn new(section: SettingsSection, prefix: StaticKey<SettingKeys>) -> Self {
        Self {
            section,
            prefix,
            value: PhantomData,
        }
    }

    /// The section that owns every entry of the family.
    #[must_use]
    pub const fn section(&self) -> SettingsSection {
        self.section
    }

    /// The frozen prefix of every key of the family.
    #[must_use]
    pub const fn prefix(&self) -> StaticKey<SettingKeys> {
        self.prefix
    }

    /// The key of the entry of `channel`.
    #[must_use]
    pub fn key(&self, channel: Id<Channel>) -> ChannelSettingKey {
        ChannelSettingKey(format!(
            "{}{}",
            self.prefix.as_str(),
            channel.to_hyphenated()
        ))
    }

    /// The channel a stored key names, `None` for a key of another family or
    /// a malformed one.
    #[must_use]
    pub fn channel_of(&self, key: &str) -> Option<Id<Channel>> {
        let rest = key.strip_prefix(self.prefix.as_str())?;
        Id::<Channel>::parse_str(rest).ok()
    }
}

/// The channel settings of the catalogue. Each prefix is frozen once
/// released (`SETTINGS-020`): a test pins the list.
pub mod catalogue {
    use super::{ChannelSetting, ChannelVisibility, NotifyLevel, SettingsSection, StaticKey};

    /// The notification level of each channel (`SETTINGS-068`).
    pub const CHANNEL_LEVEL: ChannelSetting<NotifyLevel> =
        ChannelSetting::new(SettingsSection::Murmure, StaticKey::new("notify."));
    /// Whether the sidebar lists each channel (`SETTINGS-068`).
    pub const CHANNEL_VISIBILITY: ChannelSetting<ChannelVisibility> =
        ChannelSetting::new(SettingsSection::Murmure, StaticKey::new("visibility."));
}

/// The channel settings of the user, read: the entries the document holds.
/// A channel with no entry is absent from each map.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChannelPrefs {
    levels: HashMap<Id<Channel>, NotifyLevel>,
    hidden: HashSet<Id<Channel>>,
}

impl ChannelPrefs {
    /// The level the user set on `channel`, `None` while unset: the default
    /// of the notifications spec then holds.
    #[must_use]
    pub fn level(&self, channel: Id<Channel>) -> Option<NotifyLevel> {
        self.levels.get(&channel).copied()
    }

    /// Whether the user muted `channel`. An unset level
    /// mutes nothing: a mute is a choice of the user.
    #[must_use]
    pub fn muting(&self, channel: Id<Channel>) -> Muting {
        self.level(channel)
            .map_or(Muting::Heard, NotifyLevel::muting)
    }

    /// Whether the sidebar lists `channel`.
    #[must_use]
    pub fn visibility(&self, channel: Id<Channel>) -> ChannelVisibility {
        if self.hidden.contains(&channel) {
            ChannelVisibility::Hidden
        } else {
            ChannelVisibility::Shown
        }
    }

    /// Takes the level of `channel`.
    pub fn set_level(&mut self, channel: Id<Channel>, level: NotifyLevel) {
        self.levels.insert(channel, level);
    }

    /// Takes the visibility of `channel`.
    pub fn set_visibility(&mut self, channel: Id<Channel>, visibility: ChannelVisibility) {
        match visibility {
            ChannelVisibility::Hidden => self.hidden.insert(channel),
            ChannelVisibility::Shown => self.hidden.remove(&channel),
        };
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "channel_settings_tests.rs"]
mod tests;
