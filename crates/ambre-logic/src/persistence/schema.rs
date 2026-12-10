//! The shape of the local store: its name, its version, its object stores, and
//! the decoding of a row it holds.

use super::*;

/// The name of a database the store opens: the production one, or the one a
/// test opens apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DbName<'a>(pub(super) &'a str);

/// The database every session opens.
pub(super) const DB_NAME: DbName<'static> = DbName("ambre-persistence");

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

/// The object stores of the database, one variant each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum IdbStore {
    /// Each document's latest snapshot, keyed by [`IdbKey::document`].
    Snapshots,
    /// The deltas written since each document's snapshot, keyed by
    /// [`IdbKey::fresh_delta`]. A Loro import does not depend on the order it
    /// is fed, so the suffix only has to be unique.
    Deltas,
    /// This user's earlier sessions on each document, keyed by
    /// [`IdbKey::session`]. The value is the PeerID's eight little-endian
    /// bytes and then the nonce, so what a session left unsent travels at the
    /// next open (`AUTHOR-028`).
    Sessions,
    /// The trust pins. A TOFU pinned exchange key is keyed by
    /// [`IdbKey::user`]: the 32 raw bytes of the X25519 key confirmed on
    /// first invitation (`ambre-spec-key-verification.md`). The inviter an
    /// open proved is keyed by [`IdbKey::inviter`]: the 32 bytes of its pin
    /// (`SYNC-238`). No eviction of a copy reaches either.
    TrustedKeys,
    /// What the store's ledger knows of each document it holds, keyed by
    /// [`IdbKey::document`]: one [`Meta`] row, read back at boot
    /// (`RESID-008`).
    Meta,
    /// The drafts the user has not sent, one text row per channel or thread.
    /// The composer builds the key from the user (the Murmure composer spec,
    /// section 3). No document row names them, so no eviction reaches them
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

/// Parse one `trusted_keys` row: the 32 bytes of the exchange key, then the
/// 32 of the signing key. `None` for any other length, a pin of the exchange
/// key alone included (`CHROME-141`).
pub(super) fn pinned_keys(row: &[u8]) -> Option<ambre_bus::RecipientKeys> {
    let (exchange, rest) = FixedBytes::<ambre_core::ExchangePublicKey>::split_from(row)?;
    let (signing, rest) = FixedBytes::<ambre_core::PublicKey>::split_from(rest)?;
    if !rest.is_empty() {
        return None;
    }
    Some(ambre_bus::RecipientKeys { exchange, signing })
}
