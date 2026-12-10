//! While the walk of its log is owed, a channel document holds its deltas
//! and its frames. It releases them once the walk answers (`SYNC-232`,
//! `SYNC-234`).

use super::*;

/// Whether a channel document lands deltas and seals frames, against the walk
/// of its log under the rule of a space (`SYNC-231`, `SYNC-232`, `SYNC-234`).
#[derive(Default)]
pub(crate) enum LogGate {
    /// No walk is owed: the writers the latest walk granted decide.
    #[default]
    Open,
    /// The log walks again. A writer of the earlier walk may be the relay's,
    /// and the key it vouched for too.
    Walking(Walk),
    /// A walk found the log rooted outside its space. Nothing is sealed under
    /// its key again.
    Ended,
}

/// What a channel document holds while its log walks again, until the answer
/// of that walk (`SYNC-232`, `SYNC-234`).
pub(crate) struct Walk {
    /// The listing each delta held counts as seen at.
    floor: ambre_core::Seq<crate::generation::Listing>,
    /// The listing whose answer ends the walk.
    asked: ambre_core::Seq<crate::generation::Listing>,
    /// Each edit this client wrote, unsealed, in order. Bounded by
    /// [`QUARANTINE_LIMIT`].
    outbound: Vec<pipeline::UpdateFrame>,
    /// Each frame the relay refused, to seal again at its own clock. Bounded
    /// by the sent log it comes from (`rekey::UNCONFIRMED_LIMIT`).
    resend: Vec<(
        ambre_protocol::messages::Seq<ambre_protocol::messages::DeltaAuthor>,
        pipeline::UpdateFrame,
    )>,
    /// Each snapshot a peer announced, fetched again once the walk answers.
    /// Bounded by [`QUARANTINE_LIMIT`].
    snapshots: HashMap<Id<Snapshot>, Seq<Relay>>,
}

/// What the gate did with an edit handed to it.
pub(crate) enum Hold {
    /// The gate is open: seal the edit now.
    Seal(pipeline::UpdateFrame),
    /// The walk holds the edit unsealed.
    Held,
    /// The walk already held its bound of edits. It wiped each of them and
    /// this one, so no later edit builds on one the relay never gets.
    Overflow,
    /// The log is rooted outside its space. The edit is wiped.
    Ended,
}

/// What the gate did with a snapshot it refused to adopt.
pub(crate) enum Deferral {
    /// The walk fetches the snapshot again once it answers.
    Held,
    /// The walk already held its bound of snapshots. This one is dropped.
    Overflow,
    /// The log is rooted outside its space, or no walk is owed.
    Dropped,
}

/// What a walk held, handed back by its answer.
pub(crate) struct Released {
    pub outbound: Vec<pipeline::UpdateFrame>,
    pub resend: Vec<(
        ambre_protocol::messages::Seq<ambre_protocol::messages::DeltaAuthor>,
        pipeline::UpdateFrame,
    )>,
    pub snapshots: HashMap<Id<Snapshot>, Seq<Relay>>,
}

impl LogGate {
    /// The listing each delta held during a walk counts as seen at, so the
    /// answer of that walk decides it. `None` outside a walk.
    pub(crate) fn floor(&self) -> Option<ambre_core::Seq<crate::generation::Listing>> {
        match self {
            Self::Walking(walk) => Some(walk.floor),
            Self::Open | Self::Ended => None,
        }
    }

    /// The log walks again as the listing `asked`, the latest one asked
    /// before it being `floor`. A walk already owed keeps
    /// its floor and what it holds, and waits for the newer answer. An ended
    /// gate stays ended.
    pub(super) fn walk(
        &mut self,
        floor: ambre_core::Seq<crate::generation::Listing>,
        asked: ambre_core::Seq<crate::generation::Listing>,
    ) {
        match self {
            Self::Open => {
                *self = Self::Walking(Walk {
                    floor,
                    asked,
                    outbound: Vec::new(),
                    resend: Vec::new(),
                    snapshots: HashMap::new(),
                });
            }
            Self::Walking(walk) => walk.asked = asked,
            Self::Ended => {}
        }
    }

    /// Holds `body` unsealed while a walk is owed, up to
    /// [`QUARANTINE_LIMIT`] edits. Hands it back when the gate is open.
    pub(crate) fn hold(&mut self, body: pipeline::UpdateFrame) -> Hold {
        match self {
            Self::Open => Hold::Seal(body),
            Self::Walking(walk)
                if ambre_core::Count::of(walk.outbound.len()) >= crate::QUARANTINE_LIMIT =>
            {
                body.wipe();
                walk.outbound
                    .drain(..)
                    .for_each(pipeline::UpdateFrame::wipe);
                Hold::Overflow
            }
            Self::Walking(walk) => {
                walk.outbound.push(body);
                Hold::Held
            }
            Self::Ended => {
                body.wipe();
                Hold::Ended
            }
        }
    }

    /// Holds the frames the relay refused while a walk is owed, each at its
    /// own clock. A clock held already keeps its later copy. Hands them back
    /// when the gate is open, and wipes them when it ended.
    pub(crate) fn hold_resend(
        &mut self,
        refused: Vec<(
            ambre_protocol::messages::Seq<ambre_protocol::messages::DeltaAuthor>,
            pipeline::UpdateFrame,
        )>,
    ) -> Vec<(
        ambre_protocol::messages::Seq<ambre_protocol::messages::DeltaAuthor>,
        pipeline::UpdateFrame,
    )> {
        match self {
            Self::Open => refused,
            Self::Walking(walk) => {
                for (clock, body) in refused {
                    if let Some(held) = walk.resend.iter_mut().find(|(held, _)| *held == clock) {
                        std::mem::replace(&mut held.1, body).wipe();
                    } else {
                        walk.resend.push((clock, body));
                    }
                }
                ambre_core::order::sort_by_seq(&mut walk.resend, |(clock, _)| *clock);
                Vec::new()
            }
            Self::Ended => {
                refused.into_iter().for_each(|(_, body)| body.wipe());
                Vec::new()
            }
        }
    }

    /// Defers the adoption of `snapshot_id` to the answer of the walk, up to
    /// [`QUARANTINE_LIMIT`] snapshots.
    pub(crate) fn defer_snapshot(
        &mut self,
        snapshot_id: Id<Snapshot>,
        covered_seq: Seq<Relay>,
    ) -> Deferral {
        match self {
            Self::Walking(walk)
                if ambre_core::Count::of(walk.snapshots.len()) >= crate::QUARANTINE_LIMIT
                    && !walk.snapshots.contains_key(&snapshot_id) =>
            {
                Deferral::Overflow
            }
            Self::Walking(walk) => {
                walk.snapshots.insert(snapshot_id, covered_seq);
                Deferral::Held
            }
            Self::Open | Self::Ended => Deferral::Dropped,
        }
    }

    /// Opens the gate if `asked` answers the walk owed, and hands back what
    /// the walk held. `None` when no walk is owed, or a newer one is.
    pub(super) fn release(
        &mut self,
        asked: ambre_core::Seq<crate::generation::Listing>,
    ) -> Option<Released> {
        if !matches!(self, Self::Walking(walk) if asked >= walk.asked) {
            return None;
        }
        match std::mem::replace(self, Self::Open) {
            Self::Walking(walk) => Some(Released {
                outbound: walk.outbound,
                resend: walk.resend,
                snapshots: walk.snapshots,
            }),
            Self::Open | Self::Ended => None,
        }
    }

    /// Ends the gate for good, and wipes each frame it held.
    pub(super) fn end(&mut self) {
        if let Self::Walking(walk) = std::mem::replace(self, Self::Ended) {
            walk.outbound
                .into_iter()
                .for_each(pipeline::UpdateFrame::wipe);
            walk.resend.into_iter().for_each(|(_, body)| body.wipe());
        }
    }
}
