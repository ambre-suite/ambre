//! One opened update with what its signature proves, and the successor of a
//! closed segment.

use super::*;

/// One opened update and what its signature proves about it
/// (`ambre-spec-sealed-envelope.md`, `SYNC-114`).
///
/// The Sync worker derives `peer` from the signer key and `nonce`. The Logic
/// thread refuses the delta when one of its operations carries another PeerID
/// (`ambre-spec-op-authorship.md`, `AUTHOR-012`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedDelta {
    /// The number the relay gave it. The Logic thread's snapshot check reads
    /// which deltas a horizon covers from it (`AUTHOR-016`).
    pub seq: Seq<Relay>,
    /// The Loro update, decrypted and decompressed.
    pub payload: ambre_core::Payload<ambre_core::DeltaBytes>,
    /// The session nonce of its author, opened from inside the ciphertext.
    pub nonce: FixedBytes<SessionNonce>,
    /// The only PeerID its operations may carry.
    pub peer: ambre_core::PeerId,
    /// The member the signing key resolves to, `None` when the directory does
    /// not name it (`AUTHOR-013`).
    pub user: Option<Id<User>>,
    /// What the update says of itself, when its author wrote a summary
    /// (`ambre-spec-sealed-envelope.md`, `SYNC-144`).
    pub summary: Option<crate::ActivitySummary>,
}

/// Who registered the segment a close moves to.
///
/// The variant that was `false`, when the relay's answer said whether this
/// client created it, comes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Successor {
    /// Another member won the race: the successor is fetched as they wrote
    /// it.
    Fetched,
    /// This client registered it: the channel holds it at once.
    Created,
}
