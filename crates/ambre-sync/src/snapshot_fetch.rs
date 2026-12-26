//! One fetch of an announced snapshot runs per document (`SYNC-362`).

use super::*;

/// Whether a document fetches an announced snapshot (`SYNC-362`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SnapshotFetch {
    /// No fetch runs.
    Idle,
    /// A fetch runs. The announce that came last meanwhile, when one did,
    /// runs next.
    Running(Option<(Id<Snapshot>, Seq<Relay>)>),
}

impl SnapshotFetch {
    /// An announce of `snapshot` at `covered`: the fetch to start now, or
    /// `None` when one runs, which this announce then follows.
    pub(crate) fn announce(
        &mut self,
        snapshot: Id<Snapshot>,
        covered: Seq<Relay>,
    ) -> Option<(Id<Snapshot>, Seq<Relay>)> {
        match self {
            Self::Running(next) => {
                *next = Some((snapshot, covered));
                None
            }
            Self::Idle => {
                *self = Self::Running(None);
                Some((snapshot, covered))
            }
        }
    }

    /// The running fetch ended: the announce that waited, to fetch next.
    pub(crate) fn ended(&mut self) -> Option<(Id<Snapshot>, Seq<Relay>)> {
        match std::mem::replace(self, Self::Idle) {
            Self::Running(next) => next,
            Self::Idle => None,
        }
    }
}
