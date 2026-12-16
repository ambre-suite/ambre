//! X25519 key exchange and document-key wrapping.
//!
//! To share a document, its [`DocumentKey`] is wrapped for each member. An
//! ephemeral-free static ECDH yields a shared secret. A key-encryption key (KEK)
//! is derived from it via HKDF-BLAKE2b, bound to both parties' public keys. The
//! document key is then sealed under the KEK with XChaCha20-Poly1305. This module
//! provides the primitive only; the share/rotation flow lives in the Sync thread.
//!
//! A wrap opens with the byte of its [`WrapVersion`]. Its additional data is
//! the wrap domain, that byte and the document it is for (audit `P59`). So a
//! genuine wrap of one document never opens as a wrap of another. A reader
//! refuses bytes no version names before it derives anything. MVP has not
//! shipped, so no reader accepts the unversioned layout before it.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use ambre_core::id::{Document, Id};
use ambre_core::{
    Ciphertext, Encoded, EntryDigest, ExchangePublicKey, FixedBytes, Nonce, Payload, Secret,
    WrappedDocKey,
};
use blake2::Blake2b512;
use hkdf::SimpleHkdf;
use x25519_dalek::{PublicKey, StaticSecret};

use crate::aead;
use crate::error::CryptoError;
use crate::keys::DocumentKey;

/// Domain-separation tag for the KEK derived from an X25519 shared secret. `v2`
/// binds the transcript to both public keys (see [`derive_kek`]); it is not
/// wire-compatible with the `v1` bare-BLAKE2b derivation.
const KEK_DOMAIN: &[u8] = b"ambre-kek-v2";

/// The domain the additional data of a wrap opens with. It is no other
/// seal's, so the bytes of a wrap never open as an update, a snapshot or a
/// sealed seed (audit `P59`).
const WRAP_AAD_DOMAIN: &[u8] = b"ambre-wrap";

/// The layout a wrap opens with, as its first byte (audit `P59`). A second
/// derivation or a second plaintext layout takes a second variant, and the
/// byte names it before any exchange runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrapVersion {
    /// The KEK of `KEK_DOMAIN`, and the additional data of `wrap_aad`.
    V1,
    /// The X-Wing encapsulation of `crate::kem_wrap`, and the additional data
    /// of `wrap_aad`.
    V2,
}

impl WrapVersion {
    /// The byte the wrap spells the version with.
    #[must_use]
    pub const fn byte(self) -> u8 {
        match self {
            Self::V1 => 1,
            Self::V2 => 2,
        }
    }

    /// The version `byte` spells, or `None` for a byte no wrap writes.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::V1),
            2 => Some(Self::V2),
            _ => None,
        }
    }
}

/// The additional data of a wrap of `version` for `document`: the wrap
/// domain, the version byte, then the 16 bytes of the document id.
pub(crate) fn wrap_aad(version: WrapVersion, document: Id<Document>) -> ambre_core::Aad {
    let mut aad = Vec::with_capacity(WRAP_AAD_DOMAIN.len() + 1 + 16);
    aad.extend_from_slice(WRAP_AAD_DOMAIN);
    aad.push(version.byte());
    aad.extend_from_slice(document.as_bytes());
    ambre_core::Aad::new(aad)
}

/// The version, the nonce and the ciphertext of `wrapped`.
///
/// # Errors
///
/// [`CryptoError::UnversionedWrap`] when the first byte names no version: an
/// unversioned wrap, or bytes the relay made up. [`CryptoError::InvalidKeyLength`]
/// when the bytes past it are shorter than a nonce.
fn split_wrap(
    wrapped: &Encoded<WrappedDocKey>,
) -> Result<(WrapVersion, FixedBytes<Nonce>, Payload<Ciphertext>), CryptoError> {
    let (&byte, sealed) = wrapped
        .as_bytes()
        .split_first()
        .ok_or(CryptoError::InvalidKeyLength)?;
    // A wrap of version 2 opens through `crate::kem_wrap` alone.
    let version = WrapVersion::from_byte(byte)
        .filter(|version| *version == WrapVersion::V1)
        .ok_or(CryptoError::UnversionedWrap)?;
    let (nonce, ciphertext) =
        FixedBytes::<Nonce>::split_from(sealed).ok_or(CryptoError::InvalidKeyLength)?;
    Ok((version, nonce, Payload::new(ciphertext.to_vec())))
}

/// The raw X25519 output between two parties, the input of the KEK.
///
/// Wiped on drop and never cloned, like the keys of `keys.rs`. Its `Debug`
/// form prints none of the bytes.
#[derive(Debug)]
pub struct SharedSecret(Secret<[u8; 32]>);

impl SharedSecret {
    /// Returns the raw secret bytes, for the KEK derivation and the tests.
    pub(crate) fn as_bytes(&self) -> &[u8; 32] {
        self.0.expose()
    }
}

/// Computes the raw X25519 shared secret between `own_secret` and `peer_public`.
///
/// Rejects a non-contributory exchange: a low-order `peer_public` drives the
/// shared secret to an all-zero (predictable) value, which we refuse rather than
/// derive a KEK from.
///
/// # Errors
///
/// [`CryptoError::WeakPublicKey`] when `peer_public` is a low-order point, so
/// the exchange is non-contributory.
pub fn shared_secret(
    own_secret: &StaticSecret,
    peer_public: &FixedBytes<ExchangePublicKey>,
) -> Result<SharedSecret, CryptoError> {
    let peer = PublicKey::from(*peer_public.as_array());
    // `x25519_dalek::SharedSecret` wipes itself on drop; its bytes are copied
    // in place into the wiping wrapper.
    let shared = own_secret.diffie_hellman(&peer);
    if !shared.was_contributory() {
        return Err(CryptoError::WeakPublicKey);
    }
    Ok(SharedSecret(Secret::filled(|out: &mut [u8; 32]| {
        out.copy_from_slice(shared.as_bytes());
    })))
}

/// Derives the key-encryption key via HKDF-BLAKE2b, binding the transcript to
/// both parties' public keys (`info = KEK_DOMAIN || sender_pk || recipient_pk`).
/// `sender_pk` is the wrapper's public key, `recipient_pk` the holder's; both
/// sides must agree on the ordering to reconstruct the same KEK.
#[expect(
    clippy::expect_used,
    reason = "HKDF expands up to 255 digests, and 32 bytes is far below that"
)]
fn derive_kek(
    shared: &SharedSecret,
    sender_pk: &FixedBytes<ExchangePublicKey>,
    recipient_pk: &FixedBytes<ExchangePublicKey>,
) -> DocumentKey {
    // `SimpleHkdf` (SimpleHmac-based) is required: BLAKE2b's variable-output core
    // is not the "eager" hash the default `Hkdf<H>` (raw `Hmac`) demands.
    let hk = SimpleHkdf::<Blake2b512>::new(None, shared.as_bytes());
    let mut info = Vec::with_capacity(KEK_DOMAIN.len() + 64);
    info.extend_from_slice(KEK_DOMAIN);
    info.extend_from_slice(sender_pk.as_slice());
    info.extend_from_slice(recipient_pk.as_slice());
    let kek = Secret::filled(|kek: &mut [u8; 32]| {
        hk.expand(&info, kek)
            .expect("HKDF-BLAKE2b expand of 32 bytes is within the output limit");
    });
    DocumentKey::from_secret(kek)
}

/// Wraps `doc_key` of `document` for the holder of `peer_public`, using
/// `own_secret`. Here the caller is the sender, `peer_public` the recipient.
/// The result is the byte of [`WrapVersion::V1`], the nonce and the
/// ciphertext, under the additional data of `wrap_aad`.
///
/// # Errors
///
/// [`CryptoError::WeakPublicKey`] from [`shared_secret`], and
/// [`CryptoError::EncryptionFailed`] from the AEAD.
pub fn wrap_document_key(
    own_secret: &StaticSecret,
    peer_public: &FixedBytes<ExchangePublicKey>,
    document: Id<Document>,
    doc_key: &DocumentKey,
) -> Result<Encoded<WrappedDocKey>, CryptoError> {
    wrap_anchored(own_secret, peer_public, document, doc_key, None)
}

/// Wraps `doc_key` as [`wrap_document_key`] does, with the digest of the
/// document's first membership entry sealed beside it (`SYNC-104`). So the
/// recipient learns where the log starts from the member who wrapped, never
/// from the relay alone.
///
/// # Errors
///
/// Every error of [`wrap_document_key`].
pub fn wrap_anchored(
    own_secret: &StaticSecret,
    peer_public: &FixedBytes<ExchangePublicKey>,
    document: Id<Document>,
    doc_key: &DocumentKey,
    anchor: Option<&FixedBytes<EntryDigest>>,
) -> Result<Encoded<WrappedDocKey>, CryptoError> {
    KeyWrapper::new(own_secret).wrap(peer_public, document, doc_key, anchor)
}

/// The recipients a [`KeyWrapper`] holds a key-encryption key for.
pub enum Recipients {}

impl ambre_core::NarrowCount for Recipients {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Recipients");
}

/// The sender side of [`wrap_anchored`], held across many wraps from one
/// exchange key.
///
/// The key-encryption key of a pair depends on the two exchange keys alone. So
/// the wrapper derives it once per recipient, and every later wrap for that
/// recipient costs one AEAD seal. A space leave wraps one key per public
/// channel for each member who stays, and pays one exchange per member
/// (`SYNC-264`). A wrap through it opens as one through [`wrap_anchored`]
/// does, since [`wrap_anchored`] is a wrapper of one wrap.
///
/// Each key-encryption key is a [`DocumentKey`], so the wrapper wipes them
/// all when it drops (`SYNC-265`). Its `Debug` form prints no key.
pub struct KeyWrapper {
    own_secret: StaticSecret,
    own_pub: FixedBytes<ExchangePublicKey>,
    keks: HashMap<FixedBytes<ExchangePublicKey>, DocumentKey>,
}

impl std::fmt::Debug for KeyWrapper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyWrapper")
            .field("own_pub", &self.own_pub)
            .field("recipients", &self.keks.len())
            .finish_non_exhaustive()
    }
}

impl KeyWrapper {
    /// A wrapper that wraps from `own_secret`, with no recipient yet.
    #[must_use]
    pub fn new(own_secret: &StaticSecret) -> Self {
        Self {
            own_secret: own_secret.clone(),
            own_pub: FixedBytes::from_array(PublicKey::from(own_secret).to_bytes()),
            keks: HashMap::new(),
        }
    }

    /// The exchange key this wrapper wraps from.
    #[must_use]
    pub fn own_public(&self) -> FixedBytes<ExchangePublicKey> {
        self.own_pub
    }

    /// The count of recipients whose key-encryption key the wrapper holds.
    #[must_use]
    pub fn recipients(&self) -> ambre_core::Count<Recipients> {
        ambre_core::Count::of(self.keks.len())
    }

    /// Wraps `doc_key` of `document` for the holder of `peer_public`, as
    /// [`wrap_anchored`] does. The first wrap for a recipient derives its
    /// key-encryption key, and every later one reuses it.
    ///
    /// # Errors
    ///
    /// Every error of [`wrap_anchored`]. A refused recipient leaves nothing
    /// held, so a later wrap for it fails the same way.
    pub fn wrap(
        &mut self,
        peer_public: &FixedBytes<ExchangePublicKey>,
        document: Id<Document>,
        doc_key: &DocumentKey,
        anchor: Option<&FixedBytes<EntryDigest>>,
    ) -> Result<Encoded<WrappedDocKey>, CryptoError> {
        let kek = match self.keks.entry(*peer_public) {
            Entry::Occupied(held) => held.into_mut(),
            Entry::Vacant(slot) => {
                let shared = shared_secret(&self.own_secret, peer_public)?;
                slot.insert(derive_kek(&shared, &self.own_pub, peer_public))
            }
        };
        let plaintext = Secret::filled(|plain: &mut Vec<u8>| {
            plain.reserve_exact(64);
            plain.extend_from_slice(doc_key.as_bytes());
            if let Some(anchor) = anchor {
                plain.extend_from_slice(anchor.as_slice());
            }
        });
        let version = WrapVersion::V1;
        let (nonce, ciphertext) =
            aead::seal(plaintext.expose(), &wrap_aad(version, document), kek)?;
        let mut wrapped = Vec::with_capacity(1 + aead::NONCE_LEN + ciphertext.as_bytes().len());
        wrapped.push(version.byte());
        nonce.push_to(&mut wrapped);
        wrapped.extend_from_slice(ciphertext.as_bytes());
        Ok(Encoded::new(wrapped))
    }
}

/// Unwraps a key of `document` sent by the holder of `peer_public`, using
/// `own_secret`. Here `peer_public` is the sender and the caller the recipient,
/// so the identity binding is fed to `derive_kek` in that order.
///
/// # Errors
///
/// * [`CryptoError::UnversionedWrap`] when the first byte names no
///   [`WrapVersion`]. No exchange runs on such bytes.
/// * [`CryptoError::WeakPublicKey`] from [`shared_secret`].
/// * [`CryptoError::AeadFailed`] when the wrapped key does not verify under the
///   derived key-encryption key, or was wrapped for another document.
/// * [`CryptoError::InvalidKeyLength`] when the bytes are too short for a
///   version and a nonce. The same error comes when the plaintext inside is
///   neither a key nor a key and an anchor.
pub fn unwrap_document_key(
    own_secret: &StaticSecret,
    peer_public: &FixedBytes<ExchangePublicKey>,
    document: Id<Document>,
    wrapped: &Encoded<WrappedDocKey>,
) -> Result<DocumentKey, CryptoError> {
    unwrap_anchored(own_secret, peer_public, document, wrapped).map(|(key, _)| key)
}

/// Unwraps what [`wrap_anchored`] sealed: the key, and the anchor of the
/// membership log when the wrapper sealed one.
///
/// # Errors
///
/// Every error of [`unwrap_document_key`].
pub fn unwrap_anchored(
    own_secret: &StaticSecret,
    peer_public: &FixedBytes<ExchangePublicKey>,
    document: Id<Document>,
    wrapped: &Encoded<WrappedDocKey>,
) -> Result<(DocumentKey, Option<FixedBytes<EntryDigest>>), CryptoError> {
    let (version, nonce, ciphertext) = split_wrap(wrapped)?;
    let shared = shared_secret(own_secret, peer_public)?;
    let own_pub =
        FixedBytes::<ExchangePublicKey>::from_array(PublicKey::from(own_secret).to_bytes());
    let kek = derive_kek(&shared, peer_public, &own_pub);
    let bytes = aead::open(&nonce, &ciphertext, &wrap_aad(version, document), &kek)?;
    crate::keys::split_anchored(bytes.secret().expose())
}
