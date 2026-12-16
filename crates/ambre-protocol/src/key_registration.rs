//! What the first key store of an account signs (`SRV-294`).
//!
//! The first key store registers the four public keys of the account
//! (`SRV-398`). They are the signing key, the exchange key, the X-Wing key and
//! the ML-DSA-65 key. A session alone does not prove that the caller holds the
//! signing key it names: an outsider could register the key of a member. The
//! client therefore signs the account and the four keys with that signing
//! key. The relay verifies the signature under the key the body names, before
//! it writes anything.

use ambre_core::id::{Id, User};
use ambre_core::{ExchangePublicKey, FixedBytes, MlDsaPublicKey, PublicKey, XWingPublicKey};

use crate::transcript::SignedTranscript;

/// The domain the transcript opens with, so the signature serves no other use.
/// Version 2 covers the two post-quantum keys; a proof of version 1 names two
/// keys alone, and verifies under no transcript of this version.
pub const REGISTRATION_DOMAIN: &[u8] = b"ambre-key-registration-v2";

/// The four public keys a first key store registers on an account.
#[derive(Debug, Clone, Copy)]
pub struct RegisteredKeys<'a> {
    /// The Ed25519 key that signs the proof.
    pub signing: &'a FixedBytes<PublicKey>,
    /// The X25519 exchange key.
    pub exchange: &'a FixedBytes<ExchangePublicKey>,
    /// The X-Wing encapsulation key.
    pub xwing: &'a FixedBytes<XWingPublicKey>,
    /// The ML-DSA-65 verifying key.
    pub mldsa: &'a FixedBytes<MlDsaPublicKey>,
}

/// The bytes a first key store signs: the domain, the account, then the
/// signing key, the exchange key, the X-Wing key and the ML-DSA-65 key.
///
/// Each part has a fixed width, so no two inputs share a transcript. The
/// account binds the proof to one account, so a proof read on the wire
/// registers the key nowhere else.
#[must_use]
pub fn registration_transcript(account: &Id<User>, keys: RegisteredKeys<'_>) -> SignedTranscript {
    let parts: [&[u8]; 6] = [
        REGISTRATION_DOMAIN,
        account.as_bytes(),
        keys.signing.as_slice(),
        keys.exchange.as_slice(),
        keys.xwing.as_slice(),
        keys.mldsa.as_slice(),
    ];
    SignedTranscript::new(parts.concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One set of keys, each filled with its own byte.
    struct Keys {
        signing: FixedBytes<PublicKey>,
        exchange: FixedBytes<ExchangePublicKey>,
        xwing: FixedBytes<XWingPublicKey>,
        mldsa: FixedBytes<MlDsaPublicKey>,
    }

    impl Keys {
        fn new(signing: u8, exchange: u8, xwing: u8, mldsa: u8) -> Self {
            Self {
                signing: FixedBytes::from_array([signing; 32]),
                exchange: FixedBytes::from_array([exchange; 32]),
                xwing: FixedBytes::from_array([xwing; 1216]),
                mldsa: FixedBytes::from_array([mldsa; 1952]),
            }
        }

        fn view(&self) -> RegisteredKeys<'_> {
            RegisteredKeys {
                signing: &self.signing,
                exchange: &self.exchange,
                xwing: &self.xwing,
                mldsa: &self.mldsa,
            }
        }
    }

    /// `SRV-294`: the proof names the account and the four keys.
    /// Changing any of the five changes what is signed, and the domain sets it
    /// apart from every other signature of the account.
    #[test]
    fn the_transcript_names_the_account_and_the_four_keys() {
        let account = Id::<User>::from_bytes([1; 16]);
        let keys = Keys::new(2, 3, 4, 5);
        let base = registration_transcript(&account, keys.view());
        assert!(base.as_bytes().starts_with(REGISTRATION_DOMAIN));
        assert_eq!(
            base.as_bytes().len(),
            REGISTRATION_DOMAIN.len() + 16 + 32 + 32 + 1216 + 1952
        );
        assert_ne!(
            base,
            registration_transcript(&Id::<User>::from_bytes([9; 16]), keys.view())
        );
        for other in [
            Keys::new(9, 3, 4, 5),
            Keys::new(2, 9, 4, 5),
            Keys::new(2, 3, 9, 5),
            Keys::new(2, 3, 4, 9),
            // The keys sit at fixed offsets: swapping two is another
            // transcript.
            Keys::new(3, 2, 4, 5),
        ] {
            assert_ne!(base, registration_transcript(&account, other.view()));
        }
    }
}
