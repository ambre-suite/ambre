//! The notification level of a channel and the routing header of a push
//! (`ambre-spec-murmure-notifications.md`).
//!
//! The client holds the level in its settings, and the relay holds a copy,
//! since the relay alone decides which device to wake (`PUSH-010`). The
//! routing header names who a message mentions, and nothing of its text
//! (`PUSH-002`, `ZK-016`). Both sides read these types, so the client and
//! the relay share one closed set.

use serde::{Deserialize, Serialize};

use crate::count::Count;
use crate::id::{Id, User};
use crate::member_count::Members;

/// The members past which a channel defaults to the mentions level
/// (`ambre-spec-budgets.md` section 6, `PUSH-001`).
pub const MENTIONS_DEFAULT_MEMBERS: Count<Members> = Count::new(30);

/// The members one message may name to the relay: as many as its sealed
/// summary names, past which a message names the channel (`PUSH-002`).
pub const ROUTE_NAMED_MAX: usize = crate::activity::MAX_MENTIONS;

/// Which messages of a channel notify a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NotifyLevel {
    /// Every message of another member (`PUSH-014`).
    All,
    /// A message that names the member or the channel.
    Mentions,
    /// No message. The settings store it as `none`; the variant is not
    /// named `None`, so it never shadows `Option::None`.
    #[serde(rename = "none")]
    Nothing,
}

impl NotifyLevel {
    /// The level of a channel the member never set: mentions past the
    /// threshold of the budget register, all below it (`PUSH-001`).
    #[must_use]
    pub fn default_for(members: Count<Members>) -> Self {
        if members > MENTIONS_DEFAULT_MEMBERS {
            Self::Mentions
        } else {
            Self::All
        }
    }

    /// The level a stored word names, or `None` for a word no build wrote.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "all" => Some(Self::All),
            "mentions" => Some(Self::Mentions),
            "none" => Some(Self::Nothing),
            _ => None,
        }
    }

    /// The word the relay stores, which [`NotifyLevel::parse`] reads.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Mentions => "mentions",
            Self::Nothing => "none",
        }
    }

    /// Whether a message routed as `route` wakes a member at this level
    /// (`PUSH-014`).
    #[must_use]
    pub fn wakes(self, member: &Id<User>, route: Option<&PushRoute>) -> bool {
        match self {
            Self::All => true,
            Self::Mentions => route.is_some_and(|route| route.names(member)),
            Self::Nothing => false,
        }
    }
}

/// Who a message mentions, as the sender names it to the relay
/// (`PUSH-002`). A message that mentions nobody carries no route.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PushRoute {
    /// The members it names, at most [`ROUTE_NAMED_MAX`] of them.
    Members(Vec<Id<User>>),
    /// The channel itself, an `@channel`: it names every member.
    Channel,
}

impl PushRoute {
    /// The route of a message that names `members` and, when `channel` holds,
    /// the channel. A message naming the channel names everyone, so the list
    /// is dropped. `None` when it names no one. The list keeps its first
    /// [`ROUTE_NAMED_MAX`] distinct members.
    pub fn of(
        members: impl IntoIterator<Item = Id<User>>,
        channel: ChannelMention,
    ) -> Option<Self> {
        if channel == ChannelMention::Named {
            return Some(Self::Channel);
        }
        let mut named: Vec<Id<User>> = Vec::new();
        for member in members {
            if named.len() == ROUTE_NAMED_MAX {
                break;
            }
            if !named.contains(&member) {
                named.push(member);
            }
        }
        (!named.is_empty()).then_some(Self::Members(named))
    }

    /// Whether the route names `member`, directly or through the channel.
    #[must_use]
    pub fn names(&self, member: &Id<User>) -> bool {
        match self {
            Self::Members(named) => named.contains(member),
            Self::Channel => true,
        }
    }

    /// The route as the relay keeps it: at most [`ROUTE_NAMED_MAX`] members.
    /// A sender that names more is cut, never refused, since the message
    /// itself is valid.
    #[must_use]
    pub fn bounded(mut self) -> Self {
        if let Self::Members(named) = &mut self {
            named.truncate(ROUTE_NAMED_MAX);
        }
        self
    }
}

/// The kind of the address a push service gave one device:
/// `Opaque<PushEndpoints>`. Whoever holds it can wake the device, so
/// `Debug` prints its length alone (`PUSH-003`).
pub enum PushEndpoints {}

impl crate::OpaqueKind for PushEndpoints {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("PushEndpoint");
    const LENGTH: crate::OpaqueLength = crate::OpaqueLength::Bytes;
}

impl crate::WireOpaque for PushEndpoints {}

/// The kind of the public VAPID key of the relay, in base64url, as a
/// browser subscribes under it: `Opaque<PushKeys>` (`PUSH-006`).
pub enum PushKeys {}

impl crate::OpaqueKind for PushKeys {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("PushKey");
    const LENGTH: crate::OpaqueLength = crate::OpaqueLength::Bytes;
}

impl crate::WireOpaque for PushKeys {}

/// Whether a message names its channel with an `@channel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelMention {
    /// The message names the channel.
    Named,
    /// It names no channel.
    Unnamed,
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "push_tests.rs"]
mod tests;
