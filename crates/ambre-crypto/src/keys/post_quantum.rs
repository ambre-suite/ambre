//! The two post-quantum keys of an account: an X-Wing key and an ML-DSA-65
//! key, each derived from the Master Seed under a frozen domain (`ZK-065`).
//!
//! The seed of each key is 32 bytes of the BLAKE2b derivation the classical
//! keys take. X-Wing expands its seed into the X25519 half and the ML-KEM-768
//! half, as the CFRG draft states. ML-DSA-65 takes its seed as the `xi` of
//! FIPS 204 key generation. So one seed gives one key pair of each scheme, on
//! every device, with nothing more to store.

use ambre_core::{FixedBytes, MlDsaPublicKey, MlDsaSignature, Secret, Transcript, XWingPublicKey};
use ml_dsa::{Keypair, MlDsa65};
use x_wing::KeyExport;

use super::hierarchy::derive32;

/// Domain-separation tag for the X-Wing decapsulation seed.
pub(super) const XWING_DOMAIN: &[u8] = b"ambre-xwing-v1";
/// Domain-separation tag for the ML-DSA-65 key generation seed.
pub(super) const MLDSA_DOMAIN: &[u8] = b"ambre-mldsa-v1";

/// The X-Wing key of an account: the post-quantum key a document key is
/// wrapped to. The decapsulation key wipes its seed when it drops, and this
/// type implements no `Clone`, so no copy outlives its owner.
pub struct XWingKey(x_wing::DecapsulationKey);

impl XWingKey {
    /// Derives the X-Wing key of `seed` under its frozen domain.
    pub(super) fn derive(seed: &Secret<[u8; 32]>) -> Self {
        let derived = derive32(XWING_DOMAIN, seed.expose());
        // The key reads the derived bytes by reference, so the one copy of
        // the seed is the key's own, which it wipes on drop.
        Self(<x_wing::DecapsulationKey as x_wing::KeyInit>::new(
            derived.expose().into(),
        ))
    }

    /// The public half: the 1 216-byte encapsulation key the account
    /// publishes.
    pub fn public_key(&self) -> FixedBytes<XWingPublicKey> {
        let encoded = x_wing::Decapsulator::encapsulation_key(&self.0).to_bytes();
        FixedBytes::from_array(encoded.0)
    }
}

impl XWingKey {
    /// The shared secret of the X-Wing ciphertext `ct`, under this key. X-Wing
    /// rejects nothing: a ciphertext made for another key gives another secret,
    /// which the seal of the wrap then refuses.
    pub(crate) fn decapsulate(&self, ct: &[u8; x_wing::CIPHERTEXT_SIZE]) -> Secret<[u8; 32]> {
        let ct: x_wing::Ciphertext = (*ct).into();
        let shared = x_wing::Decapsulate::decapsulate(&self.0, &ct);
        let held = Secret::filled(|out: &mut [u8; 32]| out.copy_from_slice(&shared));
        Secret::wipe(shared);
        held
    }
}

impl std::fmt::Debug for XWingKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("XWingKey([REDACTED])")
    }
}

/// The ML-DSA-65 key of an account: the post-quantum key that signs a trust
/// anchor. The expanded key wipes itself when it drops, and this type
/// implements no `Clone`.
pub struct MlDsaKey(ml_dsa::SigningKey<MlDsa65>);

impl MlDsaKey {
    /// Derives the ML-DSA-65 key of `seed` under its frozen domain.
    pub(super) fn derive(seed: &Secret<[u8; 32]>) -> Self {
        let derived = derive32(MLDSA_DOMAIN, seed.expose());
        Self(ml_dsa::SigningKey::<MlDsa65>::from_seed(
            derived.expose().into(),
        ))
    }

    /// The public half: the 1 952-byte verifying key the account publishes.
    pub fn public_key(&self) -> FixedBytes<MlDsaPublicKey> {
        FixedBytes::from_array(Keypair::verifying_key(&self.0).encode().0)
    }
}

impl MlDsaKey {
    /// The ML-DSA-65 signature of `message`, under the empty context of FIPS
    /// 204: the transcript opens with its own domain. The signature is the
    /// deterministic variant, so one message signs to one value.
    ///
    /// # Errors
    ///
    /// [`crate::error::CryptoError::InvalidSignature`] when the scheme refuses
    /// the message, which it does for a context past 255 bytes alone.
    pub fn sign<T: Transcript>(
        &self,
        message: &T,
    ) -> Result<FixedBytes<MlDsaSignature>, crate::error::CryptoError> {
        let signature = self
            .0
            .expanded_key()
            .sign_deterministic(message.covered_bytes(), &[])
            .map_err(|_| crate::error::CryptoError::InvalidSignature)?;
        Ok(FixedBytes::from_array(signature.encode().0))
    }
}

/// Whether `signature` is the ML-DSA-65 signature of `message` under `key`,
/// in the empty context [`MlDsaKey::sign`] uses.
///
/// # Errors
///
/// [`crate::error::CryptoError::InvalidSignature`] when the signature does not
/// decode or does not verify.
pub fn verify_ml_dsa<T: Transcript>(
    key: &FixedBytes<MlDsaPublicKey>,
    message: &T,
    signature: &FixedBytes<MlDsaSignature>,
) -> Result<(), crate::error::CryptoError> {
    let refused = || crate::error::CryptoError::InvalidSignature;
    let encoded =
        ml_dsa::EncodedVerifyingKey::<MlDsa65>::try_from(key.as_slice()).map_err(|_| refused())?;
    let verifying = ml_dsa::VerifyingKey::<MlDsa65>::decode(&encoded);
    let encoded = ml_dsa::EncodedSignature::<MlDsa65>::try_from(signature.as_slice())
        .map_err(|_| refused())?;
    let signature = ml_dsa::Signature::<MlDsa65>::decode(&encoded).ok_or_else(refused)?;
    verifying
        .verify_with_context(message.covered_bytes(), &[], &signature)
        .then_some(())
        .ok_or_else(refused)
}

impl std::fmt::Debug for MlDsaKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MlDsaKey([REDACTED])")
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "post_quantum_tests.rs"]
mod tests;
