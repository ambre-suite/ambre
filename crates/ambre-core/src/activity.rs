//! The activity summary an update may carry, and the counters it moves
//! (`ambre-spec-residency.md section 3`, `SYNC-113`).
//!
//! The summary is written by the application that writes the update, and is
//! sealed with it. The Sync worker reads it with no document, so a document not
//! held in memory still moves its counters (`RESID-016`).

use crate::Count;
use serde::{Deserialize, Serialize};

use crate::Flag as _;
use crate::id::{Call, Id, User};
use crate::{Authored, Instant};

/// The most members one summary names. A message that names more names the
/// channel, as an `@channel` does.
pub const MAX_MENTIONS: usize = 64;

/// The longest anchor, in bytes. An anchor is an application key, such as a
/// thread root, never content.
pub const MAX_ANCHOR_LEN: usize = 64;

crate::define_flag! {
    /// Whether a document saw an update past the reader's cursor, counted or
    /// not (`RESID-015`).
    pub enum Activity {
        /// Nothing happened.
        Quiet,
        /// Something happened.
        Active,
    }

    /// Whether an update names every member, as an `@channel` does, or only
    /// the members it lists.
    pub enum MentionScope {
        /// Only the members the update lists.
        Named,
        /// Every member.
        All,
    }
}

/// What kind of activity an update is. Its serde form crosses the postcard
/// hop between workers; the seal carries one byte of its own instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActivityKind {
    /// New content, such as a message.
    Content,
    /// A reaction to content.
    Reaction,
    /// An edit of earlier content.
    Edit,
    /// Anything else an application counts as activity.
    Other,
}

impl ActivityKind {
    /// The byte that carries the kind in a summary.
    const fn byte(self) -> u8 {
        match self {
            Self::Content => 0,
            Self::Reaction => 1,
            Self::Edit => 2,
            Self::Other => 3,
        }
    }

    /// The kind a byte names, `None` for a byte no build writes.
    const fn of(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Content),
            1 => Some(Self::Reaction),
            2 => Some(Self::Edit),
            3 => Some(Self::Other),
            _ => None,
        }
    }
}

/// What an update tells the members of a call message about its ring (the
/// Murmure calls spec, section 3, the ring). A page that does not hold the
/// channel reads it from the summary alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CueKind {
    /// The update posts the call message: the other members' pages ring.
    Ring,
    /// A member declined the ring: it wrote an end into the call message.
    Decline,
    /// The last leave wrote the end of the call: every ring of it stops.
    End,
}

impl CueKind {
    /// The two bits of the flag byte of a summary that carry the kind, above
    /// the bit of [`MentionScope`].
    const fn bits(self) -> u8 {
        match self {
            Self::Ring => 0b010,
            Self::Decline => 0b100,
            Self::End => 0b110,
        }
    }

    /// The kind the flag byte `flags` names, `None` for a byte of no cue.
    const fn of(flags: u8) -> Option<Self> {
        match flags & 0b110 {
            0b010 => Some(Self::Ring),
            0b100 => Some(Self::Decline),
            0b110 => Some(Self::End),
            _ => None,
        }
    }
}

/// The call cue of a sealed summary. It names the call, what the update
/// says of the ring, and when its writer wrote it. The relay reads
/// none of it: the summary travels sealed with its update (`SYNC-113`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallCue {
    /// The call the call message names.
    pub call: Id<Call>,
    /// What the update says of the ring.
    pub kind: CueKind,
    /// The instant the writer wrote the update, on its own clock. A page
    /// rings no call older than the ring timeout by this instant.
    pub at: Instant<Authored>,
}

/// An application key a summary points at, opaque to the foundation.
///
/// [`ActivityAnchor::new`] holds the bound of [`MAX_ANCHOR_LEN`] bytes. The
/// serde form reads any length, because the postcard hop between workers
/// refuses nothing it carried before. The seal drops an anchor past the
/// bound, so a summary never costs its update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ActivityAnchor(Vec<u8>);

impl ActivityAnchor {
    /// An anchor of at most [`MAX_ANCHOR_LEN`] bytes, `None` past it.
    #[must_use]
    pub fn new(bytes: Vec<u8>) -> Option<Self> {
        (bytes.len() <= MAX_ANCHOR_LEN).then_some(Self(bytes))
    }

    /// The anchor itself when it holds the seal's bound, `None` past it. A
    /// decoded anchor skipped [`ActivityAnchor::new`], so the seal asks again.
    #[must_use]
    pub fn within_bound(self) -> Option<Self> {
        (self.0.len() <= MAX_ANCHOR_LEN).then_some(self)
    }

    /// The application key.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// What an update says of itself, for a client that does not hold its
/// document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivitySummary {
    /// The kind of activity.
    pub kind: ActivityKind,
    /// The members the update names, at most [`MAX_MENTIONS`].
    pub mentions: Vec<Id<User>>,
    /// Whether the update names every member, as an `@channel` does.
    pub mentions_all: MentionScope,
    /// The application key it points at, such as a thread root.
    pub anchor: Option<ActivityAnchor>,
    /// The cue of a call, on the update that posts a call message or writes
    /// its end.
    pub call: Option<CallCue>,
}

/// Why a summary could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SummaryError {
    /// The bytes end inside the summary.
    #[error("an activity summary is shorter than its parts")]
    Short,
    /// A kind no build writes.
    #[error("an activity summary names an unknown kind {0}")]
    UnknownKind(u8),
    /// More mentions than one summary carries.
    #[error("an activity summary names more than {MAX_MENTIONS} members")]
    TooManyMentions,
    /// An anchor past its bound.
    #[error("an activity summary anchor is longer than {MAX_ANCHOR_LEN} bytes")]
    LongAnchor,
}

/// The flag bit of a summary that names every member.
const FLAG_ALL: u8 = 0b01;

impl ActivitySummary {
    /// The summary as bytes: the kind, the flag byte, the mention count, each
    /// member, then the anchor length and the anchor. A call cue sets two
    /// bits of the flag byte, and its call and its instant follow the anchor.
    ///
    /// # Errors
    ///
    /// [`SummaryError::TooManyMentions`] past [`MAX_MENTIONS`], and
    /// [`SummaryError::LongAnchor`] past [`MAX_ANCHOR_LEN`]: an anchor that
    /// serde decoded skipped its bound.
    pub fn encode(&self) -> Result<Vec<u8>, SummaryError> {
        let count = u8::try_from(self.mentions.len())
            .ok()
            .filter(|count| usize::from(*count) <= MAX_MENTIONS)
            .ok_or(SummaryError::TooManyMentions)?;
        let anchor = self
            .anchor
            .as_ref()
            .map_or(&[][..], ActivityAnchor::as_bytes);
        let anchor_len = u8::try_from(anchor.len())
            .ok()
            .filter(|len| usize::from(*len) <= MAX_ANCHOR_LEN)
            .ok_or(SummaryError::LongAnchor)?;
        // A call cue adds its call and its instant: 16 and 8 bytes.
        let mut out = Vec::with_capacity(4 + 16 * self.mentions.len() + anchor.len() + 24);
        out.push(self.kind.byte());
        let all = if self.mentions_all == MentionScope::All {
            FLAG_ALL
        } else {
            0
        };
        let cue = self.call.map_or(0, |cue| cue.kind.bits());
        out.push(all | cue);
        out.push(count);
        for user in &self.mentions {
            out.extend_from_slice(user.as_bytes());
        }
        out.push(anchor_len);
        out.extend_from_slice(anchor);
        if let Some(cue) = self.call {
            out.extend_from_slice(cue.call.as_bytes());
            out.extend_from_slice(&cue.at.get().to_be_bytes());
        }
        Ok(out)
    }

    /// Reads a summary from the head of `bytes`, returning it and the bytes
    /// that follow it.
    ///
    /// # Errors
    ///
    /// Every [`SummaryError`]: a summary past its bounds is refused, never
    /// truncated.
    pub fn decode(bytes: &[u8]) -> Result<(Self, &[u8]), SummaryError> {
        let (head, rest) = bytes.split_first_chunk::<3>().ok_or(SummaryError::Short)?;
        let [kind, flags, count] = *head;
        let kind = ActivityKind::of(kind).ok_or(SummaryError::UnknownKind(kind))?;
        let count = usize::from(count);
        if count > MAX_MENTIONS {
            return Err(SummaryError::TooManyMentions);
        }
        let (users, rest) = rest
            .split_at_checked(count * 16)
            .ok_or(SummaryError::Short)?;
        let mentions = users
            .as_chunks::<16>()
            .0
            .iter()
            .copied()
            .map(Id::<User>::from_bytes)
            .collect();
        let (&anchor_len, rest) = rest.split_first().ok_or(SummaryError::Short)?;
        let anchor_len = usize::from(anchor_len);
        if anchor_len > MAX_ANCHOR_LEN {
            return Err(SummaryError::LongAnchor);
        }
        let (anchor, rest) = rest
            .split_at_checked(anchor_len)
            .ok_or(SummaryError::Short)?;
        let (call, rest) = match CueKind::of(flags) {
            None => (None, rest),
            Some(kind) => {
                let (call, rest) = rest.split_first_chunk::<16>().ok_or(SummaryError::Short)?;
                let (at, rest) = rest.split_first_chunk::<8>().ok_or(SummaryError::Short)?;
                let cue = CallCue {
                    call: Id::<Call>::from_bytes(*call),
                    kind,
                    at: Instant::<Authored>::new(u64::from_be_bytes(*at)),
                };
                (Some(cue), rest)
            }
        };
        let summary = Self {
            kind,
            mentions,
            mentions_all: MentionScope::from_bool(flags & FLAG_ALL != 0),
            anchor: (!anchor.is_empty()).then(|| ActivityAnchor(anchor.to_vec())),
            call,
        };
        Ok((summary, rest))
    }
}

/// Updates of kind content.
pub enum ContentUpdates {}

impl crate::NarrowCount for ContentUpdates {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ContentUpdates");
}

/// Updates of kind reaction.
pub enum ReactionUpdates {}

impl crate::NarrowCount for ReactionUpdates {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ReactionUpdates");
}

/// Updates of kind edit.
pub enum EditUpdates {}

impl crate::NarrowCount for EditUpdates {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("EditUpdates");
}

/// Updates of any other kind.
pub enum OtherUpdates {}

impl crate::NarrowCount for OtherUpdates {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("OtherUpdates");
}

/// Updates that name this user, or every member.
pub enum MentionUpdates {}

impl crate::NarrowCount for MentionUpdates {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("MentionUpdates");
}

/// The activity a client counts for one document it does not hold
/// (`RESID-004`). A few dozen bytes, whatever the document's size.
///
/// Each counter has its own type, so a reaction is never counted as content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ActivityCounters {
    /// Updates of kind content.
    pub content: Count<ContentUpdates>,
    /// Updates of kind reaction.
    pub reactions: Count<ReactionUpdates>,
    /// Updates of kind edit.
    pub edits: Count<EditUpdates>,
    /// Updates of any other kind.
    pub other: Count<OtherUpdates>,
    /// Updates that name this user, or every member.
    pub mentions: Count<MentionUpdates>,
    /// Whether something happened, counted or not (`RESID-015`).
    pub active: Activity,
}

impl ActivityCounters {
    /// Moves the counters by one update (`RESID-014`). An update with no
    /// summary marks the document active and counts nothing (`RESID-015`).
    /// With no `me`, only a mention of every member counts.
    pub fn advance(&mut self, summary: Option<&ActivitySummary>, me: Option<Id<User>>) {
        self.active = Activity::Active;
        let Some(summary) = summary else {
            return;
        };
        match summary.kind {
            ActivityKind::Content => self.content = self.content.incremented(),
            ActivityKind::Reaction => self.reactions = self.reactions.incremented(),
            ActivityKind::Edit => self.edits = self.edits.incremented(),
            ActivityKind::Other => self.other = self.other.incremented(),
        }
        if summary.mentions_all == MentionScope::All
            || me.is_some_and(|me| summary.mentions.contains(&me))
        {
            self.mentions = self.mentions.incremented();
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "activity_tests.rs"]
mod tests;
