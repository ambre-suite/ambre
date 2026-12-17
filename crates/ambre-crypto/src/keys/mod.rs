//! Secret key types and master-seed derivation.
//!
//! [`MasterSeed`] is the single root secret derived from the user's passphrase
//! at login. It deterministically yields the Ed25519 signing key and the X25519
//! exchange key via domain-separated BLAKE2b. [`DocumentKey`] is the symmetric
//! per-document key used for AEAD and the HMAC commitment tag.
//!
//! [`FileKey`] is the symmetric key of one passphrase-sealed `.ambre` file,
//! derived from the passphrase the user typed and the file's own salt. It is a
//! type of its own, so that no local file takes the document key the server
//! rotates.
//!
//! Each one holds an [`ambre_core::Secret`]: its bytes sit on the heap, are
//! wiped when the last owner drops them, and never print.

/// The derivations and the document and file keys.
mod hierarchy;
pub(super) use hierarchy::split_anchored;
pub use hierarchy::{DocumentKey, FileKey};
/// The X-Wing key and the ML-DSA-65 key the Master Seed derives.
mod post_quantum;
pub use post_quantum::{MlDsaKey, XWingKey, verify_ml_dsa};
/// The master seed, the store key it derives, and its recovery phrase.
mod seed;
pub(crate) use seed::spell_offer;
pub use seed::{MasterSeed, SeedVersion, StoreKey, StoreTagKey};
