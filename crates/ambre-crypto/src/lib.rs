//! Cryptographic primitives for Ambre.
//!
//! Provides AEAD (XChaCha20-Poly1305), signatures (Ed25519), hashing (BLAKE2b),
//! key derivation (Argon2id), Diffie-Hellman (X25519), and key storage with
//! zeroization.
//!
//! The crate is deliberately standalone: it does **not** depend on
//! `ambre-protocol`. Envelope functions operate on raw byte slices (`aad` =
//! serialized public metadata supplied by the caller). The three wire messages
//! (Update, Snapshot, Ephemeral) are covered by a single seal/open pair.
//! Assembly into protocol types and the compression version byte live in the
//! Sync thread.

/// Authenticated encryption under XChaCha20-Poly1305.
pub mod aead;
/// The sender keys of a call and the chunk seal.
pub mod call;
/// The key-commitment tag of an envelope.
pub mod commitment;
/// The one seal and open pair of every wire message.
pub mod envelope;
/// The errors a cryptographic operation returns.
pub mod error;
/// The BLAKE2b digests and the key fingerprints.
pub mod hash;
/// The wrap of a document key under an X-Wing encapsulation.
pub mod kem_wrap;
/// The secret key types and the derivation from the Master Seed.
pub mod keys;
/// The passphrase the Sync worker offers: six words the floor admits.
pub mod offer;
/// The Argon2id derivation of a key from a passphrase.
pub mod passphrase;
/// The PeerID of a session.
pub mod peer;
/// The source of random bytes.
mod random;
/// The Ed25519 signature of an envelope.
pub mod signature;
/// The strength floor of a new passphrase.
pub mod strength;
/// The version byte and the additional data of a wrapped document key.
pub mod wrap;

pub use envelope::{Sealed, open, seal};
pub use error::CryptoError;
pub use hash::{
    IdentityKeys, PostQuantumKeys, fingerprint, fingerprint_v3, inviter_pin, inviter_pin_v2,
};
pub use keys::{DocumentKey, FileKey, MasterSeed, MlDsaKey, StoreKey, StoreTagKey, XWingKey};
pub use wrap::WrapVersion;

/// The host tests of the primitives and the envelope.
#[cfg(test)]
mod tests;
