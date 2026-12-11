//! The roles of a public key: 32 bytes each.
//!
//! One role per use: `FixedBytes<PublicKey>` verifies an Ed25519 signature,
//! and `FixedBytes<ExchangePublicKey>` receives an X25519 key exchange. Two
//! types, so an exchange key never stands where a signing key is read. The
//! relay's JSON spells both as lowercase hexadecimal, the readable form of
//! [`FixedBytes`](crate::FixedBytes).
//!
//! Public keys are not secret, so neither role wipes its bytes on drop.
//! Doing so would add a memset to a hot, frequently copied type, and would
//! imply a confidentiality the type does not have. Wiping is reserved for
//! the secret key types.

use crate::fixed_bytes::{DebugForm, FixedRole};

/// The role of a 32-byte Ed25519 public key: the one that verifies a user's
/// signatures. `FixedBytes<PublicKey>`.
pub enum PublicKey {}

impl FixedRole for PublicKey {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("PublicKey");
    const DEBUG: DebugForm = DebugForm::HexPrefix;
    type Array = [u8; 32];
}

/// The role of a 32-byte X25519 public key: the one a document key is
/// wrapped to. `FixedBytes<ExchangePublicKey>`.
pub enum ExchangePublicKey {}

impl FixedRole for ExchangePublicKey {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ExchangePublicKey");
    const DEBUG: DebugForm = DebugForm::HexPrefix;
    type Array = [u8; 32];
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "public_key_tests.rs"]
mod tests;
