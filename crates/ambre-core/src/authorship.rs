//! The types that bind a Loro PeerID to the signing key of its author
//! (`ambre-spec-op-authorship.md`).
//!
//! A session draws a [`SessionNonce`] each time it opens a document. Its PeerID
//! is a hash of the author's signing key and that nonce, computed in
//! `ambre-crypto`. The document carries a peer registry, one [`PeerEntry`] per
//! PeerID, so a reader can resolve an operation to its user.

use serde::{Deserialize, Serialize};

use crate::envelope::Signature;
use crate::fixed_bytes::{FixedBytes, FixedRole};
use crate::id::{Id, User};
use crate::payload::Payload;

/// Length of a session nonce, in bytes.
pub const SESSION_NONCE_LEN: usize = 16;

/// Length of an Ed25519 signature, in bytes.
pub const ENTRY_SIGNATURE_LEN: usize = 64;

/// Length of an encoded [`PeerEntry`]: the user, the nonce, the signature.
pub const PEER_ENTRY_LEN: usize = 16 + SESSION_NONCE_LEN + ENTRY_SIGNATURE_LEN;

/// The Loro PeerID of one writing session (`AUTHOR-001`). A distinct type,
/// so an op counter, a sequence number or a lamport stamp never takes its
/// place. `#[serde(transparent)]`, so it reads and writes the bare integer.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct PeerId(u64);

impl PeerId {
    /// Wraps a raw value. The constructor checks nothing.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the raw value.
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for PeerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// The spelling an element id and a registry key carry.
impl std::fmt::LowerHex for PeerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::LowerHex::fmt(&self.0, f)
    }
}

/// The counter of one operation under a PeerID: a Loro `ID` is the pair of
/// the two. A distinct type, so a PeerID, a sequence number or a length never
/// takes its place. `#[serde(transparent)]`, so it reads and writes the bare
/// integer.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct OpCounter(i32);

impl OpCounter {
    /// Wraps a raw value. The constructor checks nothing.
    pub const fn new(value: i32) -> Self {
        Self(value)
    }

    /// Returns the raw value.
    pub const fn get(self) -> i32 {
        self.0
    }
}

/// The part of a minted id after its PeerID: a Toile element or connector
/// id, or a Trame row or column uid. One session mints each value once, so
/// the pair with its PeerID names one thing.
///
/// An id part, not a count: two mints of one value would give two things
/// one id. So it has no step that holds at the top or wraps, only
/// [`next`](Self::next), which ends at `u32::MAX`.
/// `#[serde(transparent)]`, so it reads and writes the bare integer.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct IdCounter(u32);

impl IdCounter {
    /// The first value of a session.
    pub const ZERO: Self = Self(0);

    /// The id part `n`, as a stored id spells it.
    pub const fn new(n: u32) -> Self {
        Self(n)
    }

    /// The value itself, for the hex an id spells.
    pub const fn get(self) -> u32 {
        self.0
    }

    /// The value after this one, or `None` past `u32::MAX`: the session has
    /// no fresh id part left.
    #[must_use]
    pub const fn next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(n) => Some(Self(n)),
            None => None,
        }
    }
}

/// The role of the 128 random bits drawn when a client opens a document
/// (`AUTHOR-002`): `FixedBytes<SessionNonce>`.
pub enum SessionNonce {}

impl FixedRole for SessionNonce {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("SessionNonce");
    type Array = [u8; SESSION_NONCE_LEN];
}

/// The role of the 16 bytes that stand for a user, a document or a contact
/// in a row key of the local store (`RESID-035`). The
/// Sync worker derives each one, so the Main thread never holds the key.
pub enum RowTag {}

impl FixedRole for RowTag {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("RowTag");
    type Array = [u8; 16];
}

/// One row of the peer registry: who wrote under a PeerID, and with which
/// nonce. It carries that user's signature over the document, the PeerID and
/// the nonce (`AUTHOR-019`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PeerEntry {
    /// The user the entry claims.
    pub user: Id<User>,
    /// The nonce the PeerID derives from.
    pub nonce: FixedBytes<SessionNonce>,
    /// The signature of `user` over the document, the PeerID and the nonce.
    pub signature: FixedBytes<Signature>,
}

impl PeerEntry {
    /// The entry as the registry stores it: the user, the nonce, then the
    /// signature.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(PEER_ENTRY_LEN);
        out.extend_from_slice(self.user.as_bytes());
        self.nonce.push_to(&mut out);
        self.signature.push_to(&mut out);
        out
    }

    /// Reads an entry back. `None` when `bytes` is not exactly one entry, which
    /// a reader treats as an absent entry (`AUTHOR-006`).
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (user, rest) = bytes.split_first_chunk::<16>()?;
        let (nonce, rest) = FixedBytes::<SessionNonce>::split_from(rest)?;
        let signature = FixedBytes::<Signature>::from_slice(rest).ok()?;
        Some(Self {
            user: Id::<User>::from_bytes(*user),
            nonce,
            signature,
        })
    }
}

/// Crosses the bus as the bytes [`PeerEntry::to_bytes`] writes, so the event
/// carries one length-prefixed byte string. Bytes that are not exactly one
/// entry fail to deserialize.
impl Serialize for PeerEntry {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serde_bytes::Bytes::new(&self.to_bytes()).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for PeerEntry {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let bytes = serde_bytes::ByteBuf::deserialize(deserializer)?;
        Self::from_bytes(&bytes).ok_or_else(|| serde::de::Error::custom("not one peer entry"))
    }
}

/// The role of a registry entry as a snapshot holds it, not read yet:
/// `Payload<PeerEntryBytes>`. The snapshot came from another writer, so its
/// bytes may not be an entry at all. The reader that verifies the entry is
/// the one that reads it (`AUTHOR-021`), and a malformed one fails there.
/// Serde sees the bare byte string.
pub enum PeerEntryBytes {}

impl crate::PayloadKind for PeerEntryBytes {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("PeerEntryBytes");
}

impl Payload<PeerEntryBytes> {
    /// The entry, or `None` when the bytes are not exactly one.
    #[must_use]
    pub fn read(&self) -> Option<PeerEntry> {
        PeerEntry::from_bytes(self.as_bytes())
    }
}

impl From<&PeerEntry> for Payload<PeerEntryBytes> {
    fn from(entry: &PeerEntry) -> Self {
        Self::new(entry.to_bytes())
    }
}

/// The key of a PeerID in the peer registry,
/// [`crate::crdt::FoundationRoot::Peers`]: sixteen lowercase hex digits
/// (`AUTHOR-004`). Built from the PeerID alone, so no call site spells the
/// format.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PeerKey(String);

impl PeerKey {
    /// The registry key of `peer`.
    #[must_use]
    pub fn of(peer: PeerId) -> Self {
        Self(format!("{peer:016x}"))
    }

    /// The key as the registry stores it, for the call into the map.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "authorship_tests.rs"]
mod tests;
