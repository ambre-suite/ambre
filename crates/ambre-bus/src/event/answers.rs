//! The answers of the relay and the verdicts of a check that a `LogicEvent`
//! carries.

use super::*;

/// A removal from a channel, as a census that set threads apart names it
/// back (`SYNC-333`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelRemoval {
    /// This user's departure of the channel.
    Leave,
    /// The revoke of `user_id` from the log of `document_id`, the `meta`,
    /// under the request id `id`.
    Revoke {
        id: Seq<Request>,
        document_id: Id<Document>,
        user_id: Id<User>,
    },
}

/// The relay's answer to a finalize lease request (the Murmure segments
/// spec).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LeaseAnswer {
    /// This client holds the lease for `expires_in` milliseconds. Its
    /// snapshot covers the deltas up to `horizon`.
    Granted {
        lease: Id<Lease>,
        horizon: Seq<Relay>,
        expires_in: TimeSpan<Ms>,
    },
    /// No lease yet: ask again in `retry_in` milliseconds. The grace period
    /// runs, or another member holds the lease.
    Deferred { retry_in: TimeSpan<Ms> },
    /// The segment is final already, so `meta` only has to say it
    /// (`SRV-499`).
    Final,
}

/// The relay's answer to a fold lease request (`SRV-204`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FoldAnswer {
    /// This client holds the lease for `expires_in` milliseconds. Its
    /// snapshot covers the deltas of the segment up to `horizon`, and folds
    /// `amendments` up to at least `amendments_seq`.
    Granted {
        lease: Id<Lease>,
        horizon: Seq<Relay>,
        amendments: Id<Document>,
        amendments_seq: Seq<Relay>,
        expires_in: TimeSpan<Ms>,
    },
    /// No lease yet: ask again in `retry_in` milliseconds. The fold delay
    /// runs, or another member holds the lease.
    Deferred { retry_in: TimeSpan<Ms> },
}

/// Why a snapshot is checked (`ambre-spec-op-authorship.md` section 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SnapshotPurpose {
    /// A pending snapshot, which a match confirms (`AUTHOR-016`). Every delta
    /// it covers must be held, or the check proves nothing.
    Confirm,
    /// A snapshot only its author confirmed, read on open (`AUTHOR-022`). The
    /// relay trimmed that author's deltas, so gaps in the seqs are expected.
    Open,
}

/// What the Logic thread found when it checked a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SnapshotVerdict {
    /// Every operation both sides hold is the same. `extras` names each PeerID
    /// only the snapshot holds, with its registry entry. The snapshot passes
    /// only if each entry resolves to its author (`AUTHOR-021`).
    Match {
        extras: Vec<(
            ambre_core::PeerId,
            ambre_core::Payload<ambre_core::PeerEntryBytes>,
        )>,
    },
    /// The snapshot contradicts a delta it covers (`AUTHOR-017`).
    Mismatch,
    /// The client lacks what a verdict needs, and says nothing.
    Unchecked,
}
