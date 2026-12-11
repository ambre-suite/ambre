//! The activity summary an application may add to an update
//! (`ambre-spec-residency.md section 3`).
//!
//! It tells a client what an update holds with no document loaded: the kind of
//! change, and who it names. It travels on
//! [`SyncCommand::SendUpdate`](crate::SyncCommand::SendUpdate), so it crosses
//! the postcard hop and derives serde.

use ambre_core::activity as sealed;
use serde::{Deserialize, Serialize};

use ambre_core::id::{Id, User};

pub use sealed::{Activity, ActivityAnchor, ActivityKind, CallCue, CueKind, MentionScope};

/// What one update holds, readable with no Loro document.
///
/// A member can lie in a summary. The lie costs one false badge, and the
/// document corrects it on open (`RESID-011`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivitySummary {
    /// The kind of change the update carries.
    pub kind: ActivityKind,
    /// The users the update names.
    pub mentions: Vec<Id<User>>,
    /// Whether the update names every member, an `@channel`. It writes the
    /// byte of a `bool`.
    pub mentions_all: MentionScope,
    /// An application key, for example a thread root. Opaque here.
    pub anchor: Option<ActivityAnchor>,
    /// The cue of a call, on the update that posts a call message or writes
    /// its end (the Murmure calls spec, section 3, the ring).
    pub call: Option<CallCue>,
}

impl ActivitySummary {
    /// The summary as the seal carries it. Past [`sealed::MAX_MENTIONS`] it
    /// names the channel instead, and an anchor past its bound is dropped,
    /// so a summary never costs its update.
    #[must_use]
    pub fn to_sealed(&self) -> sealed::ActivitySummary {
        let (mentions, mentions_all) = if self.mentions.len() > sealed::MAX_MENTIONS {
            (Vec::new(), MentionScope::All)
        } else {
            (self.mentions.clone(), self.mentions_all)
        };
        sealed::ActivitySummary {
            kind: self.kind,
            mentions,
            mentions_all,
            anchor: self.anchor.clone().and_then(ActivityAnchor::within_bound),
            call: self.call,
        }
    }
}

impl From<sealed::ActivitySummary> for ActivitySummary {
    fn from(summary: sealed::ActivitySummary) -> Self {
        Self {
            kind: summary.kind,
            mentions: summary.mentions,
            mentions_all: summary.mentions_all,
            anchor: summary.anchor,
            call: summary.call,
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "activity_tests.rs"]
mod tests;
