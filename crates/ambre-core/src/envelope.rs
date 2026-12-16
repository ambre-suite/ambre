//! The byte newtypes of the encrypted envelope: nonce, ciphertext, commitment
//! tag and signature.
//!
//! `ambre-crypto` computes them and `ambre-protocol` carries them on the wire.
//! Both depend on this crate alone, so the types live here. They hold bytes
//! only: no primitive of this module encrypts, hashes or signs.

use crate::fixed_bytes::{DebugForm, FixedRole};

/// The role of a 24-byte nonce used for XChaCha20-Poly1305 encryption:
/// `FixedBytes<Nonce>`.
pub enum Nonce {}

impl FixedRole for Nonce {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Nonce");
    type Array = [u8; 24];
}

/// The role of a 32-byte HMAC-SHA256 commitment tag:
/// `FixedBytes<CommitmentTag>`.
pub enum CommitmentTag {}

impl FixedRole for CommitmentTag {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("CommitmentTag");
    type Array = [u8; 32];
}

/// The role of a 64-byte Ed25519 signature: `FixedBytes<Signature>`.
pub enum Signature {}

impl FixedRole for Signature {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Signature");
    const DEBUG: DebugForm = DebugForm::HexPrefix;
    type Array = [u8; 64];
}

/// The bytes one whole-message signature covers: a domain, then the fields
/// the signature binds.
///
/// The signer and the verifier of `ambre-crypto` take a transcript, never
/// bare bytes. The type that builds the transcript lives in a crate that
/// `ambre-crypto` may not depend on, so the two meet through this trait. A
/// type implements it only for the bytes its own builders write.
pub trait Transcript {
    /// The bytes a signer signs and a verifier checks, as the builder wrote
    /// them.
    fn covered_bytes(&self) -> &[u8];
}

/// The role of AEAD ciphertext: `Payload<Ciphertext>`. `Debug` prints the
/// length and none of the bytes, so a logged message logs no ciphertext
/// (`ZK-006`). Serde sees the bare byte string, as the `serde_bytes` form it
/// replaced: postcard and JSON write the same bytes.
pub enum Ciphertext {}

impl crate::PayloadKind for Ciphertext {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Ciphertext");
}

/// The associated data a seal binds its ciphertext to: the public context
/// (document, place, version) the ciphertext must open under.
///
/// A type of its own, so a call that takes plaintext, ciphertext and
/// associated data side by side cannot take one for another. Every byte
/// string is valid associated data, so the constructor takes any; the bytes
/// are the ones the seal authenticates, unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Aad(Vec<u8>);

impl Aad {
    /// The associated data `bytes` spell.
    pub const fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// The associated data of a fixed domain tag.
    pub fn of(bytes: &[u8]) -> Self {
        Self(bytes.to_vec())
    }

    /// The bytes the seal authenticates.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// The role of one link of the snapshot integrity chain:
/// `FixedBytes<ChainHash>`. It folds a parent proof with the bytes of a sealed
/// snapshot, so a reordered or substituted snapshot breaks the chain. Distinct
/// from [`EntryDigest`] and from any keyless digest, so no call can pass one
/// where the other is meant.
pub enum ChainHash {}

impl FixedRole for ChainHash {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ChainHash");
    type Array = [u8; 32];
}

/// The role of the digest of one sealed snapshot blob, header to last byte:
/// `FixedBytes<SnapshotDigest>`. A confirmation signs it. So the confirmation
/// holds for the blob its confirmer checked, and for no other blob filed
/// under the same snapshot identifier (`AUTHOR-031`, audit `W101`).
pub enum SnapshotDigest {}

impl FixedRole for SnapshotDigest {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("SnapshotDigest");
    type Array = [u8; 32];
}

/// The role of the SHA-256 digest of the bytes an upload link writes:
/// `FixedBytes<ObjectChecksum>`. The link signs it as `x-amz-checksum-sha256`,
/// so the object store refuses any other body through that link (audit
/// `P40`, `SRV-313`).
pub enum ObjectChecksum {}

impl FixedRole for ObjectChecksum {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ObjectChecksum");
    type Array = [u8; 32];
}

impl crate::FixedBytes<ObjectChecksum> {
    /// The text of `x-amz-checksum-sha256`: the digest in the standard
    /// alphabet of base64, padded, as the object store reads it.
    #[must_use]
    pub fn to_base64(&self) -> String {
        crate::base64::encode(crate::base64::Alphabet::Standard, self.as_slice())
    }
}

/// The role of the digest of one membership-log entry, which the next entry
/// names: `FixedBytes<EntryDigest>`. A wrapped document key also seals the
/// digest of the first entry, as the anchor of the log (`SYNC-104`).
pub enum EntryDigest {}

impl FixedRole for EntryDigest {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("EntryDigest");
    type Array = [u8; 32];
}

/// The role of the digest of one wrap of a document key, which the signed
/// entry that carries the wrap commits to: `FixedBytes<WrapDigest>`.
pub enum WrapDigest {}

impl FixedRole for WrapDigest {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("WrapDigest");
    type Array = [u8; 32];
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "envelope_tests.rs"]
mod tests;
