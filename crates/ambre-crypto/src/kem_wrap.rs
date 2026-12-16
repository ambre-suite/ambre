//! The wrap of a document key under an X-Wing encapsulation: the wrap of
//! version 2 (`SYNC-345`).
//!
//! A wrap of version 1 derives its key from a static X25519 exchange. A copy of
//! the relay's rows then opens once a quantum computer exists. A wrap of
//! version 2 encapsulates to the X-Wing key of the recipient instead:
//!
//! 1. the wrapper encapsulates once to the recipient and gets a ciphertext and
//!    a shared secret;
//! 2. HKDF-BLAKE2b derives the wrapping key from that secret. Its info holds
//!    the domain, the document, the two signing keys, the recipient's X-Wing
//!    key and the ciphertext;
//! 3. XChaCha20-Poly1305 seals the document key under it, with the additional
//!    data of every wrap: the wrap domain, the version byte and the document.
//!
//! A batch encapsulates once per recipient (`SYNC-346`). Each later wrap for
//! that recipient derives its own key from the one secret and its document. A KEM authenticates no wrapper, since anyone encapsulates to a
//! public key. So an open of version 2 proves the key reached this recipient,
//! never who wrapped it: the signed entry that commits to [`wrap_digest`] does.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use ambre_core::id::{Document, Id};
use ambre_core::{
    Encoded, EntryDigest, FixedBytes, Nonce, Payload, PublicKey, Secret, WrapDigest, WrappedDocKey,
    XWingPublicKey,
};
use blake2::{Blake2b512, Digest};
use hkdf::SimpleHkdf;

use crate::ecdh::{WrapVersion, wrap_aad};
use crate::error::CryptoError;
use crate::keys::{DocumentKey, XWingKey};
use crate::{aead, random};

/// The domain of the HKDF info that derives a wrapping key of version 2.
pub(crate) const KEM_WRAP_DOMAIN: &[u8] = b"ambre-kem-wrap-v1";

/// The domain of the digest a signed entry commits to.
pub(crate) const WRAP_DIGEST_DOMAIN: &[u8] = b"ambre-wrap-digest-v1";

/// The bytes of an X-Wing ciphertext.
const KEM_CT_LEN: usize = x_wing::CIPHERTEXT_SIZE;

/// The two ends of one wrap. The signing keys name the wrapper and the
/// recipient in the log, and the recipient published its X-Wing key.
#[derive(Debug, Clone, Copy)]
pub struct WrapEnds<'a> {
    /// The signing key of the member who wraps.
    pub wrapper: &'a FixedBytes<PublicKey>,
    /// The signing key of the member the wrap is for.
    pub recipient: &'a FixedBytes<PublicKey>,
    /// The X-Wing key of the member the wrap is for.
    pub recipient_xwing: &'a FixedBytes<XWingPublicKey>,
}

/// The wrapping key of one wrap: HKDF-BLAKE2b over the shared secret. The info
/// holds the domain, the document, the two signing keys, the recipient's
/// X-Wing key and the ciphertext.
#[expect(
    clippy::expect_used,
    reason = "HKDF expands up to 255 digests, and 32 bytes is far below that"
)]
fn wrapping_key(
    shared: &Secret<[u8; 32]>,
    ends: WrapEnds<'_>,
    document: Id<Document>,
    ct: &[u8; KEM_CT_LEN],
) -> DocumentKey {
    let hk = SimpleHkdf::<Blake2b512>::new(None, shared.expose());
    let info = [
        KEM_WRAP_DOMAIN,
        document.as_bytes(),
        ends.wrapper.as_slice(),
        ends.recipient.as_slice(),
        ends.recipient_xwing.as_slice(),
        ct,
    ]
    .concat();
    DocumentKey::from_secret(Secret::filled(|key: &mut [u8; 32]| {
        hk.expand(&info, key)
            .expect("HKDF-BLAKE2b expand of 32 bytes is within the output limit");
    }))
}

/// One encapsulation the batch holds for a recipient: its ciphertext and its
/// shared secret, wiped when the batch drops.
struct Encapsulated {
    ct: Box<[u8; KEM_CT_LEN]>,
    shared: Secret<[u8; 32]>,
}

/// The recipients a [`KemWrapper`] encapsulated to.
pub enum Encapsulations {}

impl ambre_core::NarrowCount for Encapsulations {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Encapsulations");
}

/// The wrapper of one batch: it encapsulates once to each recipient, and
/// derives the key of each wrap from that one secret (`SYNC-346`).
///
/// A space leave wraps one key per channel for each member who stays. So it
/// pays one encapsulation per member, never one per channel and member. Each
/// shared secret is a [`Secret`], so the batch wipes them all when it drops.
/// Its `Debug` form prints no secret.
pub struct KemWrapper {
    wrapper: FixedBytes<PublicKey>,
    held: HashMap<FixedBytes<XWingPublicKey>, Encapsulated>,
}

impl std::fmt::Debug for KemWrapper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KemWrapper")
            .field("wrapper", &self.wrapper)
            .field("encapsulations", &self.held.len())
            .finish_non_exhaustive()
    }
}

impl KemWrapper {
    /// A batch that `wrapper` signs for, with no encapsulation yet.
    #[must_use]
    pub fn new(wrapper: FixedBytes<PublicKey>) -> Self {
        Self {
            wrapper,
            held: HashMap::new(),
        }
    }

    /// The count of recipients the batch encapsulated to.
    #[must_use]
    pub fn encapsulations(&self) -> ambre_core::Count<Encapsulations> {
        ambre_core::Count::of(self.held.len())
    }

    /// Wraps `doc_key` of `document` for `recipient`, with the anchor of the
    /// log sealed beside it when there is one (`SYNC-104`). The first wrap
    /// for a recipient encapsulates, and every later one reuses that secret.
    ///
    /// # Errors
    ///
    /// [`CryptoError::WeakPublicKey`] when the X-Wing key is no valid key, and
    /// [`CryptoError::EncryptionFailed`] from the AEAD.
    pub fn wrap(
        &mut self,
        recipient: &FixedBytes<PublicKey>,
        recipient_xwing: &FixedBytes<XWingPublicKey>,
        document: Id<Document>,
        doc_key: &DocumentKey,
        anchor: Option<&FixedBytes<EntryDigest>>,
    ) -> Result<Encoded<WrappedDocKey>, CryptoError> {
        let held = match self.held.entry(*recipient_xwing) {
            Entry::Occupied(held) => held.into_mut(),
            Entry::Vacant(slot) => slot.insert(encapsulate(recipient_xwing)?),
        };
        let ends = WrapEnds {
            wrapper: &self.wrapper,
            recipient,
            recipient_xwing,
        };
        let key = wrapping_key(&held.shared, ends, document, &held.ct);
        let plaintext = Secret::filled(|plain: &mut Vec<u8>| {
            plain.reserve_exact(64);
            plain.extend_from_slice(doc_key.as_bytes());
            if let Some(anchor) = anchor {
                plain.extend_from_slice(anchor.as_slice());
            }
        });
        let version = WrapVersion::V2;
        let (nonce, ciphertext) =
            aead::seal(plaintext.expose(), &wrap_aad(version, document), &key)?;
        let mut wrapped =
            Vec::with_capacity(1 + KEM_CT_LEN + aead::NONCE_LEN + ciphertext.as_bytes().len());
        wrapped.push(version.byte());
        wrapped.extend_from_slice(held.ct.as_slice());
        nonce.push_to(&mut wrapped);
        wrapped.extend_from_slice(ciphertext.as_bytes());
        Ok(Encoded::new(wrapped))
    }
}

/// One fresh encapsulation to `recipient_xwing`.
fn encapsulate(recipient_xwing: &FixedBytes<XWingPublicKey>) -> Result<Encapsulated, CryptoError> {
    let key = x_wing::EncapsulationKey::try_from(recipient_xwing.as_slice())
        .map_err(|_| CryptoError::WeakPublicKey)?;
    // X-Wing takes 64 uniform bytes per encapsulation: 32 for ML-KEM and 32
    // for X25519. They come from the platform source, fresh each time, and
    // are wiped once the encapsulation used them.
    let draw = Secret::filled(|draw: &mut Vec<u8>| {
        draw.resize(x_wing::ENCAPSULATION_RANDOMNESS_SIZE, 0);
        random::fill(draw);
    });
    let randomness =
        <&x_wing::kem::common::array::ArrayN<u8, 64>>::try_from(draw.expose().as_slice())
            .map_err(|_| CryptoError::InvalidKeyLength)?;
    let (ct, shared) = key.encapsulate_deterministic(randomness);
    let held = Secret::filled(|out: &mut [u8; 32]| out.copy_from_slice(&shared));
    Secret::wipe(shared);
    Ok(Encapsulated {
        ct: Box::new(ct.into()),
        shared: held,
    })
}

/// Opens a wrap of version 2 of `document` with `own`, the X-Wing key of this
/// client. It answers the key, and the anchor of the log the wrapper sealed.
///
/// # Errors
///
/// * [`CryptoError::UnversionedWrap`] when the first byte is not the one of
///   version 2: a wrap of version 1 is refused here.
/// * [`CryptoError::InvalidKeyLength`] when the bytes are too short, or the
///   plaintext is neither a key nor a key and an anchor.
/// * [`CryptoError::AeadFailed`] when the seal does not verify: another
///   recipient, another wrapper, another document or a modified byte.
pub fn open_kem_wrap(
    own: &XWingKey,
    ends: WrapEnds<'_>,
    document: Id<Document>,
    wrapped: &Encoded<WrappedDocKey>,
) -> Result<(DocumentKey, Option<FixedBytes<EntryDigest>>), CryptoError> {
    let (&byte, rest) = wrapped
        .as_bytes()
        .split_first()
        .ok_or(CryptoError::InvalidKeyLength)?;
    if WrapVersion::from_byte(byte) != Some(WrapVersion::V2) {
        return Err(CryptoError::UnversionedWrap);
    }
    let (ct, sealed) = rest
        .split_first_chunk::<KEM_CT_LEN>()
        .ok_or(CryptoError::InvalidKeyLength)?;
    let (nonce, ciphertext) =
        FixedBytes::<Nonce>::split_from(sealed).ok_or(CryptoError::InvalidKeyLength)?;
    let shared = own.decapsulate(ct);
    let key = wrapping_key(&shared, ends, document, ct);
    let bytes = aead::open(
        &nonce,
        &Payload::new(ciphertext.to_vec()),
        &wrap_aad(WrapVersion::V2, document),
        &key,
    )?;
    crate::keys::split_anchored(bytes.secret().expose())
}

/// The digest of one wrap, which the signed entry that carries the wrap
/// commits to: `BLAKE2b(domain || wrap)`, truncated to 32 bytes.
pub fn wrap_digest(wrapped: &Encoded<WrappedDocKey>) -> FixedBytes<WrapDigest> {
    let mut hasher = Blake2b512::new();
    hasher.update(WRAP_DIGEST_DOMAIN);
    hasher.update(wrapped.as_bytes());
    FixedBytes::from_array(crate::hash::prefix(&hasher.finalize()))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "kem_wrap_tests.rs"]
mod tests;
