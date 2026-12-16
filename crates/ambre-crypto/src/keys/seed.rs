//! The master seed of a user, the store key it derives, and its recovery
//! phrase of 24 words of the BIP39 English list (`ambre-spec-zero-knowledge.md
//! section 2`, `ZK-043`).
//!
//! The seed type lives with the code that reads and builds its bytes, so
//! no other file reaches them (`NEWTYPE-001`).
//!
//! Only the BIP39 mapping between entropy and words is used. The 256 bits of
//! the seed and the first 8 bits of their SHA-256 digest make 264 bits. 24
//! words of 11 bits each spell them. The BIP39 step from a phrase to a seed,
//! PBKDF2 over the words, is not used. The words spell the master seed
//! itself, and the key hierarchy of the spec derives from that seed.

use ambre_core::{
    Confidential, Encoded, FixedBytes, MasterKeySalt, Passphrase, PublicKey, RecoveryWords,
    RecoveryWordsRefusal, Secret, WrappedMasterKey,
};
use ed25519_dalek::SigningKey;
use sha2::{Digest, Sha256};
use x25519_dalek::StaticSecret;

use super::hierarchy::{
    EXCH_DOMAIN, SIGN_DOMAIN, STORE_DOMAIN, STORE_TAG_DOMAIN, derive32, key_of,
};
use crate::aead;
use crate::error::CryptoError;
use crate::random;

/// The root secret of a user, decrypted at login from the server-stored,
/// passphrase-wrapped master key. Source of both keypairs.
///
/// Deliberately not `Clone`: the root seed is the single most sensitive secret
/// (recovery-word equivalent), so silent duplication of copies to zeroize is
/// disallowed. It is moved, never copied.
#[derive(Debug)]
pub struct MasterSeed(Secret<[u8; 32]>);

impl MasterSeed {
    /// Generates a fresh master seed from the platform CSPRNG (account setup).
    pub fn generate() -> Self {
        Self(Secret::filled(|seed: &mut [u8; 32]| random::fill(seed)))
    }

    /// Reconstructs a master seed from raw bytes (for example after decryption).
    pub fn from_array(bytes: [u8; 32]) -> Self {
        Self(Secret::new(bytes))
    }

    /// Derives the Ed25519 signing key (deterministic for a given seed).
    pub fn derive_signing_key(&self) -> SigningKey {
        let sk = derive32(SIGN_DOMAIN, self.0.expose());
        SigningKey::from_bytes(sk.expose())
    }

    /// Derives the X25519 exchange key (deterministic for a given seed).
    pub fn derive_exchange_key(&self) -> StaticSecret {
        let sk = derive32(EXCH_DOMAIN, self.0.expose());
        StaticSecret::from(*sk.expose())
    }

    /// Derives the X-Wing key under `ambre-xwing-v1` (deterministic for a
    /// given seed, `ZK-065`).
    pub fn derive_xwing_key(&self) -> super::XWingKey {
        super::XWingKey::derive(&self.0)
    }

    /// Derives the ML-DSA-65 key under `ambre-mldsa-v1` (deterministic for a
    /// given seed, `ZK-065`).
    pub fn derive_mldsa_key(&self) -> super::MlDsaKey {
        super::MlDsaKey::derive(&self.0)
    }

    /// Derives the key that seals the rows of the local store
    /// (`ambre-spec-residency.md`, `RESID-025`). The same seed derives it on
    /// every device and every sign-in, so nothing of it is ever written down.
    pub fn derive_store_key(&self) -> StoreKey {
        StoreKey(derive32(STORE_DOMAIN, self.0.expose()))
    }

    /// Derives the key that names the rows of the local store, apart from the
    /// key that seals them (`RESID-035`). A row key built from its tags names
    /// no user, document or contact to the next person on the device.
    pub fn derive_store_tag_key(&self) -> StoreTagKey {
        StoreTagKey(derive32(STORE_TAG_DOMAIN, self.0.expose()))
    }

    /// Seals the raw seed under `key`, for storage as the server-side
    /// passphrase-wrapped master key. The raw seed never leaves this crate on
    /// this path.
    ///
    /// The key is a [`SealingKey`](crate::passphrase::SealingKey). A
    /// passphrase derives one only once the strength floor admitted it. So
    /// no seed is stored under a passphrase an offline guess finds (`ZK-035`).
    ///
    /// The result is the byte of [`SeedVersion::V1`], then the nonce and the
    /// ciphertext.
    /// The additional data binds that byte, `salt` and the signing key this
    /// seed derives (`ZK-047`). So the relay can neither name other Argon2id
    /// parameters for the seal nor serve it as the seed of another account.
    ///
    /// # Errors
    ///
    /// [`CryptoError::EncryptionFailed`] from the AEAD.
    pub fn wrap_for_storage(
        &self,
        key: &crate::passphrase::SealingKey,
        salt: &FixedBytes<MasterKeySalt>,
    ) -> Result<Encoded<WrappedMasterKey>, CryptoError> {
        let account = self.signing_public_key();
        let aad = seed_aad(salt, &account);
        let (nonce, ciphertext) = aead::seal(self.0.expose(), &aad, &key.document_key())?;
        let mut wrapped = Vec::with_capacity(SEED_V1_LEN);
        wrapped.push(SeedVersion::V1.byte());
        wrapped.extend_from_slice(nonce.as_slice());
        wrapped.extend_from_slice(ciphertext.as_bytes());
        Ok(Encoded::new(wrapped))
    }

    /// Opens a seed that [`Self::wrap_for_storage`] sealed under `key`. The
    /// seed opens into a [`Secret`] and is copied from there into its own, so
    /// no bare copy of it is left behind.
    ///
    /// One layout opens: [`SeedVersion::V1`], its nonce and its ciphertext,
    /// under the additional data of `salt` and `account` (`ZK-047`). The
    /// opened seed must derive `account`. MVP has not shipped, so no reader
    /// accepts the layout before the version byte (audit `P59`).
    ///
    /// # Errors
    ///
    /// * [`CryptoError::AeadFailed`] when `key`, `salt` or `account` is not
    ///   the one that sealed the seed, or the bytes were changed.
    /// * [`CryptoError::UnboundSeed`] when the seed comes with no `account`,
    ///   or opens to a seed that derives another signing key.
    /// * [`CryptoError::UnversionedWrap`] when the first byte names no
    ///   version.
    /// * [`CryptoError::InvalidKeyLength`] when `wrapped` is not the length
    ///   of the versioned layout, or the opened seed is not 32 bytes long.
    pub fn open_from_storage(
        wrapped: &Encoded<WrappedMasterKey>,
        key: &crate::passphrase::UserKey,
        salt: &FixedBytes<MasterKeySalt>,
        account: Option<&FixedBytes<PublicKey>>,
    ) -> Result<Self, CryptoError> {
        let bytes = wrapped.as_bytes();
        if bytes.len() != SEED_V1_LEN {
            return Err(CryptoError::InvalidKeyLength);
        }
        let (&byte, sealed) = bytes.split_first().ok_or(CryptoError::InvalidKeyLength)?;
        match SeedVersion::from_byte(byte) {
            Some(SeedVersion::V1) => {}
            None => return Err(CryptoError::UnversionedWrap),
        }
        let account = account.ok_or(CryptoError::UnboundSeed)?;
        let (nonce, ciphertext) = sealed
            .split_first_chunk::<{ aead::NONCE_LEN }>()
            .ok_or(CryptoError::InvalidKeyLength)?;
        let opened = aead::open(
            &FixedBytes::from_array(*nonce),
            &ambre_core::Payload::<ambre_core::Ciphertext>::new(ciphertext.to_vec()),
            &seed_aad(salt, account),
            &key.document_key(),
        )?;
        let seed = key_of(opened.secret().expose())
            .map(Self)
            .ok_or(CryptoError::InvalidKeyLength)?;
        if seed.signing_public_key() == *account {
            Ok(seed)
        } else {
            Err(CryptoError::UnboundSeed)
        }
    }

    /// The public half of the signing key this seed derives: the account the
    /// seal binds.
    fn signing_public_key(&self) -> FixedBytes<PublicKey> {
        FixedBytes::from_array(self.derive_signing_key().verifying_key().to_bytes())
    }
}

/// The version a sealed seed opens with, as its first byte (`ZK-047`). A
/// second Argon2id cost takes a second variant, and the byte names the cost
/// before any derivation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedVersion {
    /// Argon2id under the v1 cost of `crate::passphrase`, and the additional
    /// data of `seed_aad`.
    V1,
}

impl SeedVersion {
    /// The byte the sealed seed spells the version with.
    #[must_use]
    pub const fn byte(self) -> u8 {
        match self {
            Self::V1 => 1,
        }
    }

    /// The version `byte` spells, or `None` for a byte no seal writes.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::V1),
            _ => None,
        }
    }
}

/// The domain the additional data of a versioned seal opens with.
const SEED_AAD_DOMAIN: &[u8] = b"ambre-sealed-seed";

/// A versioned seed: the version byte, a nonce, the seed and the 16 bytes of
/// the XChaCha20-Poly1305 tag.
const SEED_V1_LEN: usize = 1 + aead::NONCE_LEN + 32 + 16;

/// The additional data of a versioned seal: its domain, the version, the
/// salt and the signing key of the account. Each field has a fixed width.
fn seed_aad(salt: &FixedBytes<MasterKeySalt>, account: &FixedBytes<PublicKey>) -> ambre_core::Aad {
    let mut aad = Vec::with_capacity(SEED_AAD_DOMAIN.len() + 1 + 32 + 32);
    aad.extend_from_slice(SEED_AAD_DOMAIN);
    aad.push(SeedVersion::V1.byte());
    aad.extend_from_slice(salt.as_slice());
    aad.extend_from_slice(account.as_slice());
    ambre_core::Aad::new(aad)
}

/// The 32-byte key that seals the rows of this user's local store, derived
/// from the [`MasterSeed`] and never stored.
///
/// A type of its own, like [`FileKey`](crate::FileKey). A row sealed under a document key
/// would stop opening at the next rotation, and no AEAD entry point takes the
/// other's key. It carries no [`Clone`], so the one copy is the one wiped.
#[derive(Debug)]
pub struct StoreKey(Secret<[u8; 32]>);

impl StoreKey {
    /// Returns the raw key bytes. Restricted to crate use (AEAD).
    pub(crate) fn as_bytes(&self) -> &[u8; 32] {
        self.0.expose()
    }
}

/// The 32-byte key that names the rows of this user's local store, derived
/// from the [`MasterSeed`] and never stored (`RESID-035`).
///
/// A type of its own, apart from [`StoreKey`]. A tag lies in the clear as a
/// row key, so the key behind it never seals anything.
#[derive(Debug)]
pub struct StoreTagKey(Secret<[u8; 32]>);

impl StoreTagKey {
    /// The tag of `label`: HMAC-SHA256 under this key, cut to its first 16
    /// bytes. Two labels or two seeds tag apart, and one seed tags one label
    /// alike on every device.
    #[must_use]
    pub fn tag(&self, label: &[u8]) -> ambre_core::FixedBytes<ambre_core::RowTag> {
        use hmac::{Mac as _, digest::FixedOutput as _};
        let mut mac = crate::commitment::keyed(self.0.expose());
        mac.update(label);
        ambre_core::FixedBytes::<ambre_core::RowTag>::from_array(crate::hash::prefix(
            &mac.finalize_fixed(),
        ))
    }
}

/// The BIP39 English word list, verbatim from `bitcoin/bips`
/// (`bip-0039/english.txt`): 2048 words, one per line, sorted. A test pins
/// its SHA-256 digest, so an edit of one byte fails the build.
const WORD_LIST: &str = include_str!("bip39-english.txt");

/// Spells the passphrase the Sync worker offers: one word of the BIP39
/// English list per two bytes of `draw`, one space apart (`ZK-062`). The low
/// 11 bits of each pair, big-endian, name the word. The list holds 2^11
/// words, so two uniform bytes name each word alike.
pub(crate) fn spell_offer(draw: &Secret<[u8; 12]>) -> Confidential<Passphrase> {
    // Sized once for six words of at most 8 letters and their spaces: no
    // reallocation leaves a copy of a prefix behind.
    let mut text = String::with_capacity(6 * 9);
    for pair in draw.expose().as_chunks::<2>().0 {
        let index = usize::from(u16::from_be_bytes(*pair)) & ((1 << WORD_BITS) - 1);
        if let Some(word) = WORD_LIST.lines().nth(index) {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(word);
        }
    }
    Confidential::<Passphrase>::new(text)
}

/// The words of a phrase: 264 bits at 11 bits per word.
const PHRASE_WORDS: usize = 24;

/// The bits that one word carries: the list holds 2^11 words.
const WORD_BITS: usize = 11;

impl MasterSeed {
    /// The recovery phrase of the seed: 24 BIP39 English words, lowercase,
    /// one space apart, as the screen of a new account shows them once. The
    /// one way out of the root seed, and it hands out a secret that is wiped
    /// in turn.
    pub fn recovery_words(&self) -> Confidential<RecoveryWords> {
        let seed = self.0.expose();
        // The checksum of BIP39 for 256 bits: the first byte of their SHA-256
        // digest. The rest of the digest stays on the stack, unwiped, as the
        // working state of a primitive does (spec section 2).
        let check = Sha256::digest(seed).first().copied().unwrap_or_default();
        // Sized once for 24 words of at most 8 letters and their spaces.
        // No reallocation leaves a copy behind, and the move into the wrapper
        // moves the buffer, not the bytes.
        let mut text = String::with_capacity(PHRASE_WORDS * 9);
        for word in 0..PHRASE_WORDS {
            // The 264 bits the words spell: the seed, then the checksum.
            let index = (0..WORD_BITS).fold(0_usize, |index, bit| {
                let place = word * WORD_BITS + bit;
                let byte = seed.get(place / 8).copied().unwrap_or(check);
                (index << 1) | usize::from((byte >> (7 - place % 8)) & 1)
            });
            if let Some(entry) = WORD_LIST.lines().nth(index) {
                if !text.is_empty() {
                    text.push(' ');
                }
                text.push_str(entry);
            }
        }
        Confidential::<RecoveryWords>::new(text)
    }

    /// Reads a master seed back from its recovery phrase. Words match the
    /// list without regard to ASCII case, and any run of whitespace parts
    /// them.
    ///
    /// The phrase is checked whole before the seed leaves this function, so a
    /// refused phrase derives no key (`ZK-043`).
    ///
    /// # Errors
    ///
    /// * [`RecoveryWordsRefusal::WrongWordCount`] when the phrase does not
    ///   hold 24 words.
    /// * [`RecoveryWordsRefusal::UnknownWord`] when a word is not on the list,
    ///   with its place (`CHROME-569`).
    /// * [`RecoveryWordsRefusal::BadChecksum`] when the last 8 bits do not
    ///   match the digest of the first 256.
    pub fn from_recovery_words(
        words: &Confidential<RecoveryWords>,
    ) -> Result<Self, RecoveryWordsRefusal> {
        let phrase = words.secret().expose();
        if phrase.split_whitespace().count() != PHRASE_WORDS {
            return Err(RecoveryWordsRefusal::WrongWordCount);
        }
        let mut check = 0_u8;
        // The seed is written in place inside its secret, so a refusal wipes
        // the bits read so far.
        let seed = Secret::<[u8; 32]>::try_filled(|seed| {
            for (word, text) in phrase.split_whitespace().enumerate() {
                let index = WORD_LIST
                    .lines()
                    .position(|entry| entry.eq_ignore_ascii_case(text))
                    .ok_or_else(|| {
                        RecoveryWordsRefusal::UnknownWord(ambre_core::Ordinal::from_position(word))
                    })?;
                for bit in 0..WORD_BITS {
                    if (index >> (WORD_BITS - 1 - bit)) & 1 == 1 {
                        let place = word * WORD_BITS + bit;
                        let mask = 0x80_u8 >> (place % 8);
                        match seed.get_mut(place / 8) {
                            Some(byte) => *byte |= mask,
                            None => check |= mask,
                        }
                    }
                }
            }
            Ok(())
        })?;
        if Sha256::digest(seed.expose()).first() != Some(&check) {
            return Err(RecoveryWordsRefusal::BadChecksum);
        }
        Ok(Self(seed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Holds the 24-word vectors of the reference implementation
    /// (`trezor/python-mnemonic`, `vectors.json`): the entropy in hex, then
    /// the phrase. The PBKDF2 seed of each vector is left out: Ambre does
    /// not use it.
    const VECTORS: [(&str, &str); 8] = [
        (
            "0000000000000000000000000000000000000000000000000000000000000000",
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art",
        ),
        (
            "7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f",
            "legal winner thank year wave sausage worth useful legal winner thank year wave sausage worth useful legal winner thank year wave sausage worth title",
        ),
        (
            "8080808080808080808080808080808080808080808080808080808080808080",
            "letter advice cage absurd amount doctor acoustic avoid letter advice cage absurd amount doctor acoustic avoid letter advice cage absurd amount doctor acoustic bless",
        ),
        (
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo vote",
        ),
        (
            "68a79eaca2324873eacc50cb9c6eca8cc68ea5d936f98787c60c7ebc74e6ce7c",
            "hamster diagram private dutch cause delay private meat slide toddler razor book happy fancy gospel tennis maple dilemma loan word shrug inflict delay length",
        ),
        (
            "9f6a2878b2520799a44ef18bc7df394e7061a224d2c33cd015b157d746869863",
            "panda eyebrow bullet gorilla call smoke muffin taste mesh discover soft ostrich alcohol speed nation flash devote level hobby quick inner drive ghost inside",
        ),
        (
            "066dca1a2bb7e8a1db2832148ce9933eea0f3ac9548d793112d9a95c9407efad",
            "all hour make first leader extend hole alien behind guard gospel lava path output census museum junior mass reopen famous sing advance salt reform",
        ),
        (
            "f585c11aec520db57dd353c69554b21a89b20fb0650966fa0a9d6f74fd989d8f",
            "void come effort suffer camp survey warrior heavy shoot primary clutch crush open amazing screen patrol group space point ten exist slush involve unfold",
        ),
    ];

    fn seed_of(hex: &str) -> MasterSeed {
        let bytes = data_encoding::HEXLOWER.decode(hex.as_bytes()).unwrap();
        MasterSeed::from_array(bytes.try_into().unwrap())
    }

    fn words(text: &str) -> Confidential<RecoveryWords> {
        Confidential::<RecoveryWords>::new(text.to_owned())
    }

    /// The list is the official one: its SHA-256 digest, 2048 words, sorted
    /// and unique, so the binary search of a reader elsewhere agrees.
    #[test]
    fn the_word_list_is_the_bip39_english_list() {
        assert_eq!(
            data_encoding::HEXLOWER.encode(&Sha256::digest(WORD_LIST.as_bytes())),
            "2f5eed53a4727b4bf8880d8f3f199efc90e58503646d9ff8eff3a2ed3b24dbda"
        );
        let entries: Vec<&str> = WORD_LIST.lines().collect();
        assert_eq!(entries.len(), 1 << WORD_BITS);
        assert!(entries.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(entries.iter().all(|entry| entry.len() <= 8));
    }

    /// `ZK-043`: the seed spells the phrase of the official vectors, and the
    /// phrase reads back to the same seed.
    #[test]
    fn the_recovery_words_match_the_bip39_vectors() {
        for (entropy, phrase) in VECTORS {
            let seed = seed_of(entropy);
            assert_eq!(seed.recovery_words().secret().expose(), phrase);
            let back = MasterSeed::from_recovery_words(&words(phrase)).unwrap();
            assert_eq!(back.0.expose(), seed.0.expose(), "{entropy}");
        }
    }

    /// The reader takes any ASCII case and any run of whitespace.
    #[test]
    fn the_recovery_words_read_back_in_any_case_and_spacing() {
        let (entropy, phrase) = VECTORS[5];
        let loose = format!("  {}\n", phrase.to_ascii_uppercase().replace(' ', " \t "));
        let back = MasterSeed::from_recovery_words(&words(&loose)).unwrap();
        assert_eq!(back.0.expose(), seed_of(entropy).0.expose());
    }

    /// `ZK-043`, `CHROME-569`: a word off the list is refused, whatever its
    /// place, and the refusal names that place.
    #[test]
    fn a_mistyped_recovery_word_is_refused() {
        let (_, phrase) = VECTORS[4];
        let mut list: Vec<&str> = phrase.split(' ').collect();
        for place in [0, 11, 23] {
            let kept = list[place];
            list[place] = "hamstr";
            let refusal = MasterSeed::from_recovery_words(&words(&list.join(" "))).err();
            assert_eq!(
                refusal,
                Some(RecoveryWordsRefusal::UnknownWord(
                    ambre_core::Ordinal::from_position(place)
                )),
                "{place}"
            );
            list[place] = kept;
        }
    }

    /// `ZK-043`: a valid word in the wrong place breaks the checksum.
    #[test]
    fn a_recovery_phrase_with_a_bad_checksum_is_refused() {
        let (_, phrase) = VECTORS[0];
        let refusal =
            MasterSeed::from_recovery_words(&words(&phrase.replace("art", "abandon"))).err();
        assert_eq!(refusal, Some(RecoveryWordsRefusal::BadChecksum));
        let (_, phrase) = VECTORS[6];
        let swapped = phrase.replacen("all hour", "hour all", 1);
        let refusal = MasterSeed::from_recovery_words(&words(&swapped)).err();
        assert_eq!(refusal, Some(RecoveryWordsRefusal::BadChecksum));
    }

    /// A phrase of 23 or 25 words is refused, and so is the old hex form.
    #[test]
    fn a_recovery_phrase_of_the_wrong_length_is_refused() {
        let (_, phrase) = VECTORS[1];
        let short = phrase.rsplit_once(' ').unwrap().0;
        let long = format!("{phrase} title");
        for text in [short, long.as_str(), &"00".repeat(32), ""] {
            let refusal = MasterSeed::from_recovery_words(&words(text)).err();
            assert_eq!(refusal, Some(RecoveryWordsRefusal::WrongWordCount));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    proptest::proptest! {
        /// `ZK-043`: every seed spells 24 listed words that read back to it.
        #[test]
        fn any_seed_round_trips_through_its_recovery_words(bytes: [u8; 32]) {
            let seed = MasterSeed::from_array(bytes);
            let phrase = seed.recovery_words();
            proptest::prop_assert_eq!(phrase.secret().expose().split(' ').count(), PHRASE_WORDS);
            let back = MasterSeed::from_recovery_words(&phrase).unwrap();
            proptest::prop_assert_eq!(back.0.expose(), &bytes);
        }
    }
}
