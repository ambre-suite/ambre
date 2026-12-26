//! The reactions and the votes on a target (`toile-reactions`).

use ambre_core::Count;
use ambre_core::{Authored, Instant};
use serde::{Deserialize, Serialize};

/// One user's persisted reaction on a target (`toile-reactions`): an
/// emoji OR a signed vote weight, plus a wall-clock `ts` kept only as a display
/// tiebreak. Loro handles the LWW on a user's own key, since the map key is the
/// canonical `Id<User>`. This `ts` does not. Postcard-encoded into the reactions
/// sub-map value (`toile-reactions`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reaction {
    pub kind: ReactionKind,
    /// Stored as the `i64` the reactions sub-map was frozen with.
    #[serde(with = "ambre_core::span::stored_as_i64")]
    pub ts: Instant<Authored>,
}

ambre_core::define_flag! {
    /// Whether the local user has a vote on a target.
    pub enum Voted {
        No,
        Yes,
    }
}

/// What the local user has on every element of a selection
/// (`TOILE-UI-563`). An emoji on some of them alone counts as none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnReactions {
    /// The emoji they hold on each element.
    pub emoji: Option<ambre_bus::Emoji>,
    /// Whether they voted for each element.
    pub vote: Voted,
}

/// The two reaction flavours (`toile-reactions`): a free-form emoji or
/// a signed vote weight (for example `+1` / `-1` / a weighted ballot).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReactionKind {
    Emoji(ambre_bus::Emoji),
    Vote(VoteWeight),
}

/// The signed weight one vote casts, for example `+1`, `-1` or a weighted
/// ballot. It travels and is stored as the bare `i32` it was.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct VoteWeight(i32);

impl VoteWeight {
    /// The one vote a member has on a note (`TOILE-FEAT-022`).
    pub const ONE: Self = Self(1);

    /// A vote of weight `weight`.
    pub const fn new(weight: i32) -> Self {
        Self(weight)
    }

    /// The weight itself.
    pub const fn get(self) -> i32 {
        self.0
    }
}

/// The sum of the vote weights cast on one target. A sum has no rank of its
/// own: it only grows or shrinks by a weight, and is read or printed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VoteTotal(i64);

impl VoteTotal {
    /// No vote cast.
    pub const ZERO: Self = Self(0);

    /// A sum of `total`.
    pub const fn new(total: i64) -> Self {
        Self(total)
    }

    /// The sum itself.
    pub const fn get(self) -> i64 {
        self.0
    }

    /// The sum with one more vote of `weight`, held at either end of `i64`.
    #[must_use]
    pub const fn plus(self, weight: VoteWeight) -> Self {
        Self(self.0.saturating_add(weight.0 as i64))
    }
}

/// Prints the bare sum, and honours the sign flag: `{:+}` prints `+3`.
impl std::fmt::Display for VoteTotal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

/// How many votes were cast on one target.
pub enum Votes {}

impl ambre_core::NarrowCount for Votes {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("VoteCount");
}

/// How many users reacted to one target with one emoji.
pub enum Reactions {}

impl ambre_core::NarrowCount for Reactions {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ReactionCount");
}

/// Read-time count derived from a target's reaction sub-map
/// (`toile-reactions`). Never stored
/// -- recomputed on read so it can never drift from the per-user entry set.
/// `emoji` is sorted for a stable render order; `vote_total` / `vote_count`
/// aggregate the `Vote` entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReactionCounts {
    pub emoji: Vec<(ambre_bus::Emoji, Count<Reactions>)>,
    pub vote_total: VoteTotal,
    pub vote_count: Count<Votes>,
    /// Whether the local user is one of the voters.
    pub own_vote: Voted,
}
