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

/// The master seed and the keys it derives: signing, exchange, document, store and file.
mod hierarchy;
pub use hierarchy::*;
/// The recovery phrase of a master seed, 24 words of the BIP39 English list.
mod recovery;
