//! The roles of a public key.
//!
//! One role per use: `FixedBytes<PublicKey>` verifies an Ed25519 signature,
//! and `FixedBytes<ExchangePublicKey>` receives an X25519 key exchange. The
//! two post-quantum keys of an account take two roles more:
//! `FixedBytes<XWingPublicKey>` and `FixedBytes<MlDsaPublicKey>`. One type
//! per role, so an exchange key never stands where a signing key is read. The
//! relay's JSON spells each as lowercase hexadecimal, the readable form of
//! [`FixedBytes`](crate::FixedBytes).
//!
//! Public keys are not secret, so no role here wipes its bytes on drop.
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

/// The role of a 1 216-byte X-Wing encapsulation key: the post-quantum key a
/// document key is wrapped to (`ambre-spec-zero-knowledge.md` section 2).
/// `FixedBytes<XWingPublicKey>`.
pub enum XWingPublicKey {}

impl FixedRole for XWingPublicKey {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("XWingPublicKey");
    const DEBUG: DebugForm = DebugForm::HexPrefix;
    type Array = [u8; 1216];
}

/// The role of a 1 952-byte ML-DSA-65 verifying key: the post-quantum key that
/// verifies a trust anchor of the account (`ambre-spec-zero-knowledge.md`
/// section 2). `FixedBytes<MlDsaPublicKey>`.
pub enum MlDsaPublicKey {}

impl FixedRole for MlDsaPublicKey {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("MlDsaPublicKey");
    const DEBUG: DebugForm = DebugForm::HexPrefix;
    type Array = [u8; 1952];
}

/// The role of a 3 309-byte ML-DSA-65 signature: the post-quantum half of
/// the composite signature of a call join (`CALL-169`).
/// `FixedBytes<MlDsaSignature>`.
pub enum MlDsaSignature {}

impl FixedRole for MlDsaSignature {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("MlDsaSignature");
    const DEBUG: DebugForm = DebugForm::HexPrefix;
    type Array = [u8; 3309];
}

/// The role of a 1 120-byte X-Wing ciphertext: one encapsulation to an X-Wing
/// key, as a call pair key takes one each way (`CALL-169`).
/// `FixedBytes<XWingCiphertext>`.
pub enum XWingCiphertext {}

impl FixedRole for XWingCiphertext {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("XWingCiphertext");
    const DEBUG: DebugForm = DebugForm::HexPrefix;
    type Array = [u8; 1120];
}

/// The role of the digest of the three exchange keys of an account: its X25519
/// key, its X-Wing key and its ML-DSA-65 key. A signed membership entry names
/// a member's keys by it, so the log binds every key a wrap goes to
/// (`SYNC-369`). `FixedBytes<MemberKeysDigest>`.
pub enum MemberKeysDigest {}

impl FixedRole for MemberKeysDigest {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("MemberKeysDigest");
    const DEBUG: DebugForm = DebugForm::HexPrefix;
    type Array = [u8; 32];
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "public_key_tests.rs"]
mod tests;
