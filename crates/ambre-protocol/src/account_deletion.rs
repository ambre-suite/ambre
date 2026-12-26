//! What a deletion of an account sends, and what its proof signs (`SRV-476`).
//!
//! A session alone does not authorize it: a stolen session would erase the
//! account of its owner. The client opens the sealed seed with the passphrase.
//! The signing key of the account then signs the account and the salt of that
//! seal. No sign-in at a provider is asked, so an account whose
//! provider is gone can still be deleted.

use ambre_core::id::{Id, User};
use ambre_core::{FixedBytes, MasterKeySalt, Signature};

use crate::transcript::SignedTranscript;

/// The domain the transcript opens with, so the signature serves no other use.
pub const DELETION_DOMAIN: &[u8] = b"ambre-account-deletion-v1";

/// The body of a deletion of an account.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct AccountDeletion {
    /// The salt of the sealed seed the passphrase opened. Each seal draws a
    /// fresh salt, so a proof made before a passphrase change deletes nothing.
    pub sealed_under: FixedBytes<MasterKeySalt>,
    /// The Ed25519 signature of the account's signing key over
    /// [`deletion_transcript`], hex.
    pub signature: FixedBytes<Signature>,
}

/// The bytes a deletion signs: the domain, the account, then the salt. The two
/// last have one length each, so no two inputs share a transcript.
#[must_use]
pub fn deletion_transcript(
    account: &Id<User>,
    sealed_under: &FixedBytes<MasterKeySalt>,
) -> SignedTranscript {
    SignedTranscript::new([DELETION_DOMAIN, account.as_bytes(), sealed_under.as_slice()].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SRV-476`: the proof names the account and the seal, under a domain of
    /// its own.
    #[test]
    fn the_transcript_names_the_account_and_the_seal() {
        let id = |b| Id::<User>::from_bytes([b; 16]);
        let salt = |b| FixedBytes::<MasterKeySalt>::from_array([b; 32]);
        let base = deletion_transcript(&id(1), &salt(2));
        assert!(base.as_bytes().starts_with(DELETION_DOMAIN));
        assert_eq!(base.as_bytes().len(), DELETION_DOMAIN.len() + 16 + 32);
        assert_ne!(base, deletion_transcript(&id(9), &salt(2)));
        assert_ne!(base, deletion_transcript(&id(1), &salt(9)));
    }
}
