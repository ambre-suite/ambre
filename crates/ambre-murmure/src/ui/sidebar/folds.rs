//! What the sidebar shows of a section: its fold and the marks a fold keeps
//! in sight. The narrowing to unread channels and their count sit here too.

use super::{Activity, LiveCalls, SidebarEntry, SidebarGroup, SidebarSection};
use ambre_bus::Mentions;
use ambre_core::id::{Channel, Id};
use std::collections::HashSet;

/// Whether the channel list shows every channel, or the channels with unread messages alone:
/// the view of the `Unread` shortcut (`MURMURE-820`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Narrowing {
    /// Every channel of the space shown.
    #[default]
    Whole,
    /// The channels with unread messages, and the channel the view shows.
    Unread,
}

impl Narrowing {
    /// The other view: a press on the shortcut.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Whole => Self::Unread,
            Self::Unread => Self::Whole,
        }
    }

    /// The value of `aria-pressed` on the shortcut.
    #[must_use]
    pub const fn pressed(self) -> &'static str {
        match self {
            Self::Whole => "false",
            Self::Unread => "true",
        }
    }

    /// The sections this view draws. The unread view keeps each channel with activity and the
    /// channel `shown`, and leaves out a section it empties (`MURMURE-820`). A hidden channel
    /// counts as no unread one, so its group goes too.
    #[must_use]
    pub fn narrow(
        self,
        sections: Vec<SidebarSection>,
        shown: Option<Id<Channel>>,
    ) -> Vec<SidebarSection> {
        if self == Self::Whole {
            return sections;
        }
        sections
            .into_iter()
            .filter(|section| section.group != SidebarGroup::Hidden)
            .filter_map(|mut section| {
                section
                    .entries
                    .retain(|e| e.activity != Activity::None || Some(e.channel) == shown);
                (!section.entries.is_empty()).then_some(section)
            })
            .collect()
    }
}

/// A count of the channels with unread messages, which the `Unread` shortcut shows:
/// `Count<UnreadChannels>` (`MURMURE-819`).
pub enum UnreadChannels {}

impl ambre_core::NarrowCount for UnreadChannels {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("UnreadChannels");
}

/// The channels of `sections` with activity past the read cursor of the user (`MURMURE-819`).
#[must_use]
pub fn unread_channels(sections: &[SidebarSection]) -> ambre_core::Count<UnreadChannels> {
    ambre_core::Count::<UnreadChannels>::of(
        sections
            .iter()
            .flat_map(|s| &s.entries)
            .filter(|e| e.activity != Activity::None)
            .count(),
    )
}

/// A count of the channels a folded group hides: `Count<Hidden>`.
pub enum Hidden {}

impl ambre_core::NarrowCount for Hidden {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("HiddenChannels");
}

/// Whether a group of the sidebar shows every channel, or is folded (`MURMURE-720`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folding {
    /// Every channel of the group shows.
    Open,
    /// The group shows only the channels it must keep in view (`MURMURE-721`).
    Folded,
}

impl Folding {
    /// The value of `aria-expanded` on the head of the group (`MURMURE-725`).
    #[must_use]
    pub const fn expanded(self) -> &'static str {
        match self {
            Self::Open => "true",
            Self::Folded => "false",
        }
    }
}

/// Whether a channel a folded group hides has activity: its head then carries a mark
/// (`MURMURE-722`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HiddenMark {
    /// No hidden channel has activity.
    #[default]
    Quiet,
    /// A hidden channel has activity.
    Active,
}

/// The groups the user pressed an odd count of times. A group is open at
/// first, but the group of the hidden channels, which starts folded
/// (`MURMURE-982`). The page keeps them until the settings document of the user
/// holds them (`MURMURE-723`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folds(HashSet<SidebarGroup>);

impl Folds {
    /// The fold of `group`.
    #[must_use]
    pub fn of(&self, group: SidebarGroup) -> Folding {
        let folded_first = group == SidebarGroup::Hidden;
        if self.0.contains(&group) == folded_first {
            Folding::Open
        } else {
            Folding::Folded
        }
    }

    /// Folds `group`, or unfolds it when it is folded: a press on its head (`MURMURE-720`).
    pub fn toggle(&mut self, group: SidebarGroup) {
        if !self.0.remove(&group) {
            self.0.insert(group);
        }
    }
}

/// What a folded group keeps in view: the channel the view shows and the channels with a live
/// call (`MURMURE-721`). A channel that mentions the user stays too, read from its activity.
#[derive(Debug, Clone, Copy)]
pub struct Kept<'k> {
    /// The channel the view shows.
    pub shown: Option<Id<Channel>>,
    /// The live calls the page knows, by channel.
    pub calls: &'k LiveCalls,
}

impl Kept<'_> {
    /// Whether a folded group keeps `entry` in view.
    fn keeps(&self, entry: &SidebarEntry) -> bool {
        let mentions = matches!(
            entry.activity,
            Activity::Count { mentions, .. } if mentions != ambre_core::Count::<Mentions>::ZERO
        );
        Some(entry.channel) == self.shown || self.calls.of(entry.channel).is_some() || mentions
    }
}

/// One group of the sidebar as it is drawn: its entries once folded, and what its head says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawnSection {
    /// The group, its title and the entries it shows.
    pub section: SidebarSection,
    /// Whether the group is folded.
    pub folding: Folding,
    /// How many channels the fold hides.
    pub hidden: ambre_core::Count<Hidden>,
    /// Whether one of them has activity.
    pub mark: HiddenMark,
}

/// The sections as they are drawn under `folds`. A folded group keeps what `kept` names, counts
/// the channels it hides and marks a hidden one with activity (`MURMURE-721`, `MURMURE-722`).
#[must_use]
pub fn fold(sections: Vec<SidebarSection>, folds: &Folds, kept: Kept<'_>) -> Vec<DrawnSection> {
    sections
        .into_iter()
        .map(|mut section| {
            let folding = folds.of(section.group);
            if folding == Folding::Open {
                return DrawnSection {
                    section,
                    folding,
                    hidden: ambre_core::Count::<Hidden>::ZERO,
                    mark: HiddenMark::Quiet,
                };
            }
            // What the user hid stays quiet: neither a call nor a message brings
            // it back, a mention does, in its own group (`MURMURE-281`).
            let hides = section.group == SidebarGroup::Hidden;
            let (shown, gone): (Vec<SidebarEntry>, Vec<SidebarEntry>) =
                section.entries.into_iter().partition(|e| {
                    if hides {
                        Some(e.channel) == kept.shown
                    } else {
                        kept.keeps(e)
                    }
                });
            section.entries = shown;
            let mark = if !hides && gone.iter().any(|e| e.activity != Activity::None) {
                HiddenMark::Active
            } else {
                HiddenMark::Quiet
            };
            DrawnSection {
                section,
                folding,
                hidden: ambre_core::Count::<Hidden>::of(gone.len()),
                mark,
            }
        })
        .collect()
}
