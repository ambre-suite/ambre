use std::sync::Arc;

use ambre_core::{EntryDigest, FileSalt, FixedBytes, KeyId, SALT_LEN, Secret};
use blake2::{Blake2b512, Digest};
use ed25519_dalek::SigningKey;

use crate::error::CryptoError;
use crate::random;

/// Domain-separation tag for the Ed25519 signing key derivation.
pub(super) const SIGN_DOMAIN: &[u8] = b"ambre-sign-v1";
/// Domain-separation tag for the X25519 exchange key derivation.
pub(super) const EXCH_DOMAIN: &[u8] = b"ambre-exch-v1";
/// Domain-separation tag for the passphrase-sealed file key.
const FILE_DOMAIN: &[u8] = b"ambre-file-v1";
/// Domain-separation tag for the identifier of a document key.
const KEY_ID_DOMAIN: &[u8] = b"ambre-key-id-v1";
/// Domain-separation tag for the key that seals the local store.
pub(super) const STORE_DOMAIN: &[u8] = b"ambre-store-v1";
/// Domain-separation tag for the key that names the rows of the local store.
pub(super) const STORE_TAG_DOMAIN: &[u8] = b"ambre-store-tag-v1";

/// Derives 32 bytes from `domain || seed` via BLAKE2b, truncating the 64-byte
/// digest. Distinct domains yield independent keys from the same seed. The
/// bytes are secret, so they are wiped when the caller drops them.
pub(super) fn derive32(domain: &[u8], seed: &[u8; 32]) -> Secret<[u8; 32]> {
    let mut hasher = Blake2b512::new();
    hasher.update(domain);
    hasher.update(seed);
    Secret::filled(|out: &mut [u8; 32]| *out = crate::hash::prefix(&hasher.finalize()))
}

/// A 32-byte key copied out of `bytes` in place, or `None` when `bytes` is
/// not 32 bytes long.
pub(super) fn key_of(bytes: &[u8]) -> Option<Secret<[u8; 32]>> {
    Secret::try_filled(|key: &mut [u8; 32]| {
        bytes
            .get(..32)
            .filter(|_| bytes.len() == 32)
            .map(|from| key.copy_from_slice(from))
            .ok_or(())
    })
    .ok()
}

/// Splits what a key wrap opens into the key and the anchor of the
/// membership log, when the wrapper sealed one beside it (`SYNC-104`).
///
/// # Errors
///
/// [`CryptoError::InvalidKeyLength`] when `plain` is neither a key nor a key
/// and an anchor.
pub(crate) fn split_anchored(
    plain: &[u8],
) -> Result<(DocumentKey, Option<FixedBytes<EntryDigest>>), CryptoError> {
    let (key, anchor) = match plain.len() {
        32 => (plain.get(..32), None),
        64 => (plain.get(..32), plain.get(32..)),
        _ => (None, None),
    };
    let key = key.and_then(key_of).ok_or(CryptoError::InvalidKeyLength)?;
    let anchor = anchor
        .and_then(|a| <[u8; 32]>::try_from(a).ok())
        .map(FixedBytes::from_array);
    Ok((DocumentKey::from_secret(key), anchor))
}

/// A 32-byte symmetric key scoped to a single document. Used for AEAD encryption
/// and to compute the HMAC-SHA256 key-commitment tag.
///
/// Several owners hold one key: the session cache, the tasks that seal and
/// open under it. So it shares one [`Secret`] behind an [`Arc`], and a clone
/// copies the pointer, never the bytes. The bytes are wiped when the last
/// owner drops.
#[derive(Clone, Debug)]
pub struct DocumentKey(Arc<Secret<[u8; 32]>>);

impl DocumentKey {
    /// Generates a fresh document key from the platform CSPRNG.
    pub fn generate() -> Self {
        Self(Arc::new(Secret::filled(|key: &mut [u8; 32]| {
            random::fill(key);
        })))
    }

    /// Builds a document key from raw bytes (for example after X25519 unwrap).
    pub fn from_array(bytes: [u8; 32]) -> Self {
        Self(Arc::new(Secret::new(bytes)))
    }

    /// Takes a key built in place by this crate, such as a key-encryption key.
    pub(crate) fn from_secret(key: Secret<[u8; 32]>) -> Self {
        Self(Arc::new(key))
    }

    /// Returns the raw key bytes. Restricted to crate use (AEAD, HMAC, wrap).
    pub(crate) fn as_bytes(&self) -> &[u8; 32] {
        self.0.expose()
    }

    /// The identifier of this key: `BLAKE2b(domain || key)`, truncated
    /// (`SYNC-115`). It is derived from the key, so two keys never share one
    /// in practice, and it reveals nothing of the key it names.
    pub fn id(&self) -> FixedBytes<KeyId> {
        let digest = Blake2b512::new()
            .chain_update(KEY_ID_DOMAIN)
            .chain_update(self.0.expose())
            .finalize();
        FixedBytes::from_array(crate::hash::prefix(&digest))
    }

    /// Seals `previous` under this key and signs it: one link of the key
    /// chain (`SYNC-116`). The full envelope, so the link opens only under this
    /// key and names its author.
    ///
    /// # Errors
    ///
    /// [`CryptoError::EncryptionFailed`] from the AEAD, which a 32-byte
    /// plaintext never reaches.
    pub fn seal_previous(
        &self,
        previous: &DocumentKey,
        aad: &ambre_core::Aad,
        signing_key: &SigningKey,
    ) -> Result<crate::Sealed, CryptoError> {
        let plaintext =
            ambre_core::Confidential::<ambre_core::Plaintext>::new(previous.as_bytes().to_vec());
        crate::envelope::seal(&plaintext, aad, self, signing_key)
    }

    /// Opens what [`Self::seal_previous`] sealed, against the author's key.
    /// The caller still checks the key against the identifier the link names
    /// (`SYNC-120`). This proves who sealed it under which key, not which key
    /// it is.
    ///
    /// # Errors
    ///
    /// Every error of [`crate::envelope::open`], and
    /// [`CryptoError::InvalidKeyLength`] when what opens is not a key.
    pub fn open_previous(
        &self,
        sealed: &crate::Sealed,
        aad: &ambre_core::Aad,
        author: &FixedBytes<ambre_core::PublicKey>,
    ) -> Result<DocumentKey, CryptoError> {
        let bytes = crate::envelope::open(sealed, aad, self, author)?;
        key_of(bytes.secret().expose())
            .map(Self::from_secret)
            .ok_or(CryptoError::InvalidKeyLength)
    }
}

/// A 32-byte symmetric key derived from a passphrase, scoped to a single sealed
/// `.ambre` file. Used for AEAD and nothing else.
///
/// **A distinct type from [`DocumentKey`], and that is a rule rather than a
/// preference** (`ambre-spec-docfile.md section 5`). Sealing a local file under
/// the key Sync holds for that document would tie its readability to a
/// server-side lifecycle. Every revocation rotates the document key, so a
/// backup under a since-rotated key stops opening, silently and months late.
/// Two types with no conversion between them means the mistake does not
/// compile -- neither AEAD entry point accepts the other's key.
///
/// It carries no [`Clone`]: a file key exists for one seal or one open, and a
/// copy is one more buffer to wipe.
#[derive(Debug)]
pub struct FileKey(Secret<[u8; 32]>);

impl FileKey {
    /// Derives the key that seals one file, from `passphrase` and that file's
    /// own random `salt`.
    ///
    /// Argon2id v1 at the login work factor (`crate::passphrase`), then one
    /// domain-separated BLAKE2b pass. The second step is what makes this key
    /// *not* the account's user key, which the same inputs would otherwise
    /// produce. Sealing a file under the account passphrase would put a value
    /// derived from the login secret on the disk, beside the ciphertext it
    /// protects.
    ///
    /// The cost is the point and it is not small: ~64 MiB and a few hundred
    /// milliseconds per call. It runs in the Sync worker, which holds an event
    /// loop of its own, so the interface keeps painting while it works
    /// (`ARCH-004`).
    ///
    /// # Errors
    ///
    /// [`CryptoError::Argon2Failed`] from the first step, on a `salt` Argon2id
    /// refuses. The BLAKE2b pass is infallible.
    pub fn from_passphrase(
        passphrase: &ambre_core::Confidential<ambre_core::Passphrase>,
        salt: &FixedBytes<FileSalt>,
    ) -> Result<Self, CryptoError> {
        let intermediate = crate::passphrase::argon2id(passphrase, salt.as_array())?;
        Ok(Self(derive32(FILE_DOMAIN, intermediate.expose())))
    }

    /// Draws a fresh salt from the platform CSPRNG, derives the key of a file
    /// about to go out, and returns both. The sealed header carries the salt in
    /// the clear, and the caller needs it there.
    ///
    /// Sealing needs a salt no caller may choose, so the draw belongs on this
    /// side of the crate boundary, not behind a public CSPRNG accessor.
    /// The length is [`ambre_core::SALT_LEN`], the header field it fills.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Argon2Failed`] from [`Self::from_passphrase`]. The salt it
    /// draws is [`SALT_LEN`] bytes wide, which Argon2id accepts.
    ///
    /// The passphrase is a [`crate::strength::ChosenPassphrase`]: whoever
    /// holds the file guesses offline, so a seal takes the floor of the
    /// account passphrase (`DOCFILE-022`, `ZK-035`). The open takes any text.
    pub fn for_new_file(
        passphrase: &crate::strength::ChosenPassphrase,
    ) -> Result<(Self, FixedBytes<FileSalt>), CryptoError> {
        let salt = FixedBytes::from_array(random::bytes::<SALT_LEN>());
        let key = Self::from_passphrase(passphrase.passphrase(), &salt)?;
        Ok((key, salt))
    }

    /// Returns the raw key bytes. Restricted to crate use (AEAD).
    pub(crate) fn as_bytes(&self) -> &[u8; 32] {
        self.0.expose()
    }
}
