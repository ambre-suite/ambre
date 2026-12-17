//! The shape of the local store: its version, its object stores, and
//! the decoding of a row it holds.

use ambre_core::{FixedBytes, OpenRange, SessionNonce, Version, VersionKind};

#[cfg(doc)]
use super::store::IdbKey;

/// The versions of the database's shape. The browser runs the upgrade when
/// the version rises, and the upgrade adds every store the version holds.
/// IndexedDB reads any `u32` as a version.
pub(super) enum IdbShape {}

impl VersionKind for IdbShape {
    type Repr = u32;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("DbVersion");
}

impl OpenRange for IdbShape {}

// The upgrade handler creates each store only if absent, so a later version
// adds its new store without touching the ones a browser already holds.
pub(super) const DB_VERSION: Version<IdbShape> = Version::new(1);

/// The object stores of the database, one variant each. Each user has a
/// database of its own, and every key below holds a tag, never an
/// identifier (`RESID-036`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum IdbStore {
    /// Each document's latest snapshot, keyed by [`IdbKey::tagged`].
    Snapshots,
    /// The deltas written since each document's snapshot, keyed by the
    /// document's tag and a fresh suffix. A Loro import does not depend on
    /// the order it is fed, so the suffix only has to be unique.
    Deltas,
    /// This user's earlier sessions on each document, keyed by the
    /// document's tag and the PeerID. The value is the PeerID's eight
    /// little-endian bytes and then the nonce, so what a session left
    /// unsent travels at the next open (`AUTHOR-028`).
    Sessions,
    /// The sealed records that are no copy, each keyed by
    /// [`IdbKey::record`]. A pin holds the keys of a contact (`RESID-038`).
    /// An inviter holds what an open proved (`SYNC-238`), and a log where it
    /// stood (`SYNC-290`). The settings record names the settings document
    /// (`SETTINGS-031`). No eviction of a copy reaches them.
    TrustedKeys,
    /// The sealed row of the store's ledger for each document, keyed by
    /// [`IdbKey::tagged`]. A boot reads it back with its document
    /// (`RESID-008`).
    Meta,
    /// The drafts the user has not sent, one sealed row per channel or
    /// thread, keyed by the tag of the composer's key. No document row
    /// names them, so no eviction reaches them
    /// (`ambre-spec-murmure-composer.md`).
    Drafts,
}

impl IdbStore {
    /// Every store, in the order the upgrade creates them.
    pub(super) const ALL: [Self; 6] = [
        Self::Snapshots,
        Self::TrustedKeys,
        Self::Deltas,
        Self::Sessions,
        Self::Meta,
        Self::Drafts,
    ];

    /// The store's name, for the call into IndexedDB.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Snapshots => "snapshots",
            Self::Deltas => "deltas",
            Self::Sessions => "sessions",
            Self::TrustedKeys => "trusted_keys",
            Self::Meta => "meta",
            Self::Drafts => "drafts",
        }
    }
}

/// Parse one `sessions` row: the PeerID's eight little-endian bytes, then
/// the bytes of the nonce. `None` for any other length.
pub(super) fn session_of(row: &[u8]) -> Option<(ambre_core::PeerId, FixedBytes<SessionNonce>)> {
    let (peer, rest) = row.split_first_chunk::<{ size_of::<u64>() }>()?;
    let (nonce, rest) = FixedBytes::<SessionNonce>::split_from(rest)?;
    if !rest.is_empty() {
        return None;
    }
    Some((ambre_core::PeerId::new(u64::from_le_bytes(*peer)), nonce))
}
