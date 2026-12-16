//! BLAKE2b hashing for the snapshot integrity chain.
//!
//! Each snapshot carries a `parent_snapshot_proof` linking it to its parent
//! without decryption. The chain hash folds the parent proof with the new
//! snapshot bytes, so any reordering or substitution breaks the chain.

use ambre_core::FixedBytes;
use blake2::{Blake2b512, Digest};

/// Length of a chain hash, in bytes.
pub const HASH_LEN: usize = 32;

/// Domain-separation tag for the TOFU public-key fingerprint. Distinct from the
/// key-derivation tags in `keys.rs` so a fingerprint can never collide with a
/// derived key digest over the same input. `v2` covers the signing key beside
/// the exchange key (audit `P44`); it reads no `v1` string.
const FINGERPRINT_DOMAIN: &[u8] = b"ambre-fingerprint-v2";

/// Bytes of the fingerprint retained after truncation: 20 bytes = 160 bits, far
/// beyond collision reach yet short enough to read aloud over the phone.
const FINGERPRINT_LEN: usize = 20;

/// The two public keys a user is known by. The exchange key is the one a copy
/// is wrapped for. The signing key is the one the membership log binds to the
/// user. A struct, so a call cannot swap the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdentityKeys {
    /// The X25519 key a wrapped copy is sealed for.
    pub exchange: FixedBytes<ambre_core::ExchangePublicKey>,
    /// The Ed25519 key an invite binds to the member, whose deltas it signs.
    pub signing: FixedBytes<ambre_core::PublicKey>,
}

/// Human-verifiable fingerprint of the public keys of a user for the TOFU
/// trust check (`ambre-spec-key-verification.md`, CHROME-048).
///
/// Computes `BLAKE2b-512(domain || exchange || signing)`, keeps the first 20
/// bytes, and base32-encodes them (RFC 4648, no padding). The 32 output
/// characters are grouped into 4-char blocks separated by spaces, so the
/// string reads cleanly aloud for out-of-band verification. The output is
/// stable for a given pair: the same keys always yield the same string.
///
/// It covers both keys (audit `P44`). Say the relay serves the true exchange
/// key beside a signing key of its own. The string the user compares then
/// changes, so an invite never binds that signing key to the user unseen.
pub fn fingerprint(keys: &IdentityKeys) -> ambre_core::Opaque<ambre_core::KeyFingerprints> {
    let mut hasher = Blake2b512::new();
    hasher.update(FINGERPRINT_DOMAIN);
    hasher.update(keys.exchange.as_array());
    hasher.update(keys.signing.as_array());
    spell_fingerprint(&prefix(&hasher.finalize()))
}

/// Domain-separation tag for the fingerprint of version 3, which covers the
/// two post-quantum keys beside the classical pair (`CHROME-623`). Version 2
/// already names the fingerprint of the classical pair (audit `R-05`).
const FINGERPRINT_V3_DOMAIN: &[u8] = b"ambre-fingerprint-v3";

/// The two post-quantum public keys of an account (`ZK-065`). A struct, so a
/// call cannot swap them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostQuantumKeys {
    /// The X-Wing key a wrap of version 2 encapsulates to.
    pub xwing: FixedBytes<ambre_core::XWingPublicKey>,
    /// The ML-DSA-65 key that verifies a trust anchor.
    pub mldsa: FixedBytes<ambre_core::MlDsaPublicKey>,
}

/// The fingerprint of version 3: `BLAKE2b-512(domain || exchange || signing
/// || xwing || mldsa)`, read as [`fingerprint`] reads its digest (`CHROME-623`).
/// A relay that serves another key of any of the four changes the string the
/// user compares. Each key has a fixed width, so no two sets share an input.
pub fn fingerprint_v3(
    keys: &IdentityKeys,
    post_quantum: &PostQuantumKeys,
) -> ambre_core::Opaque<ambre_core::KeyFingerprints> {
    let mut hasher = Blake2b512::new();
    hasher.update(FINGERPRINT_V3_DOMAIN);
    hasher.update(keys.exchange.as_array());
    hasher.update(keys.signing.as_array());
    hasher.update(post_quantum.xwing.as_slice());
    hasher.update(post_quantum.mldsa.as_slice());
    spell_fingerprint(&prefix(&hasher.finalize()))
}

/// The readable form of a fingerprint digest: base32 (RFC 4648, no padding)
/// in eight groups of four characters.
fn spell_fingerprint(
    digest: &[u8; FINGERPRINT_LEN],
) -> ambre_core::Opaque<ambre_core::KeyFingerprints> {
    // Each 5-byte block gives 8 base32 characters, so the 20 bytes give 4
    // blocks, and each block is two groups of 4. A hand-written encoder links
    // a few hundred bytes, where the generic one of `data-encoding` linked
    // 18 KB into the Sync worker.
    let mut out = String::new();
    for block in digest.as_chunks::<5>().0 {
        let bits = block.iter().fold(0u64, |acc, b| (acc << 8) | u64::from(*b));
        for i in 0..8 {
            if !out.is_empty() && i % 4 == 0 {
                out.push(' ');
            }
            // The mask keeps 5 bits, so the cast loses nothing. The alphabet is
            // RFC 4648, section 6: 0 to 25 give `A` to `Z`, 26 to 31 give `2` to `7`.
            let value = ((bits >> (35 - 5 * i)) & 0x1f) as u8;
            out.push(char::from(if value < 26 {
                b'A' + value
            } else {
                b'2' + (value - 26)
            }));
        }
    }
    ambre_core::Opaque::<ambre_core::KeyFingerprints>::new(out)
}

/// The BLAKE2b-256 digest of the converter module's bytes (`ARCH-080`). The
/// build computes it over the module it ships. The Sync worker computes it
/// over the bytes it fetched. Keyless and unsalted, so any copy of the same
/// bytes gives the same digest.
pub fn module_digest<K: ambre_core::PayloadKind>(
    bytes: &ambre_core::Payload<K>,
) -> FixedBytes<ambre_core::ModuleDigest> {
    let digest = blake2::Blake2b::<blake2::digest::consts::U32>::digest(bytes.as_bytes());
    FixedBytes::from_array(prefix(&digest))
}

/// The first `N` bytes of `digest`, zero-filled past its end. Every caller
/// truncates a 64-byte BLAKE2b digest, so the fill never happens; it keeps the
/// copy free of a length check that could panic.
pub(crate) fn prefix<const N: usize>(digest: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    for (o, d) in out.iter_mut().zip(digest) {
        *o = *d;
    }
    out
}

/// Domain-separation tag for the digest of a membership log entry.
const ENTRY_DIGEST_DOMAIN: &[u8] = b"ambre-membership-digest-v1";

/// The digest of one encoded membership entry, which the next entry names
/// (`SYNC-102`): `BLAKE2b(domain || entry)`, truncated to 32 bytes.
pub fn entry_digest(
    encoded_entry: &ambre_core::Encoded<ambre_core::EncodedLogEntry>,
) -> FixedBytes<ambre_core::EntryDigest> {
    let mut hasher = Blake2b512::new();
    hasher.update(ENTRY_DIGEST_DOMAIN);
    hasher.update(encoded_entry.as_bytes());
    FixedBytes::from_array(prefix(&hasher.finalize()))
}

/// Domain-separation tag for the digest of a sealed snapshot blob.
const SNAPSHOT_DIGEST_DOMAIN: &[u8] = b"ambre-snapshot-blob-v1";

/// The digest of one sealed snapshot blob, header to last byte, which a
/// confirmation signs (`AUTHOR-031`, audit `W101`): `BLAKE2b(domain || blob)`,
/// truncated to 32 bytes. The relay sees each byte of the blob (`ZK-007`), so
/// the digest tells it nothing new.
pub fn snapshot_digest(object: &[u8]) -> FixedBytes<ambre_core::SnapshotDigest> {
    let mut hasher = Blake2b512::new();
    hasher.update(SNAPSHOT_DIGEST_DOMAIN);
    hasher.update(object);
    FixedBytes::from_array(prefix(&hasher.finalize()))
}

/// The SHA-256 digest of the bytes an upload link writes, as the object store
/// checks them under `x-amz-checksum-sha256` (audit `P40`, `SRV-313`). The
/// store computes the same digest, so no domain tag precedes the bytes.
pub fn object_checksum(object: &[u8]) -> FixedBytes<ambre_core::ObjectChecksum> {
    use sha2::Digest as _;
    FixedBytes::from_array(sha2::Sha256::digest(object).into())
}

/// Domain-separation tag for the pin of an inviter's signing key.
const INVITER_PIN_DOMAIN: &[u8] = b"ambre-inviter-pin-v1";

/// The pin of the signing key `signing_key` that an invite link carries
/// (`SYNC-205`): `BLAKE2b(domain || key)`, truncated to 32 bytes. The tag keeps
/// it apart from the readable fingerprint of an exchange key, so a pin never
/// passes for a fingerprint or the reverse.
pub fn inviter_pin(
    signing_key: &FixedBytes<ambre_core::PublicKey>,
) -> FixedBytes<ambre_core::InviterPin> {
    let mut hasher = Blake2b512::new();
    hasher.update(INVITER_PIN_DOMAIN);
    hasher.update(signing_key.as_array());
    FixedBytes::from_array(prefix(&hasher.finalize()))
}

/// Domain-separation tag for the pin of version 2, which covers every public
/// key of the inviter (`SYNC-358`, audit `R-05`).
const INVITER_PIN_V2_DOMAIN: &[u8] = b"ambre-inviter-pin-v2";

/// The pin of version 2 of an inviter: `BLAKE2b(domain || exchange ||
/// signing || xwing || mldsa)`, truncated to 32 bytes (`SYNC-358`). It covers
/// the keys of the fingerprint of version 3. A pin over the signing key alone
/// stands for an account a quantum computer can forge.
pub fn inviter_pin_v2(
    keys: &IdentityKeys,
    post_quantum: &PostQuantumKeys,
) -> FixedBytes<ambre_core::InviterPin> {
    let mut hasher = Blake2b512::new();
    hasher.update(INVITER_PIN_V2_DOMAIN);
    hasher.update(keys.exchange.as_array());
    hasher.update(keys.signing.as_array());
    hasher.update(post_quantum.xwing.as_slice());
    hasher.update(post_quantum.mldsa.as_slice());
    FixedBytes::from_array(prefix(&hasher.finalize()))
}

/// Computes the chain hash `BLAKE2b(len(parent) || parent || snapshot)`,
/// truncated to 32 bytes. The first snapshot of a document has no parent, and
/// its parent field is empty. The length prefix makes the field boundary
/// unambiguous, so a parent and a snapshot never read as another pair.
pub fn chain_hash(
    parent: Option<&FixedBytes<ambre_core::ChainHash>>,
    snapshot: &ambre_core::Payload<ambre_core::Ciphertext>,
) -> FixedBytes<ambre_core::ChainHash> {
    let parent: &[u8] = parent.map_or(&[], |p| p.as_slice());
    FixedBytes::from_array(length_prefixed(Head(parent), Tail(snapshot.as_bytes())))
}

/// The field that [`length_prefixed`] bounds with its length.
struct Head<'a>(&'a [u8]);

/// The bytes that [`length_prefixed`] hashes after the bounded field.
///
/// The chain hash rests on the order of the two inputs. Each takes a type of
/// its own, so a swap does not compile.
struct Tail<'a>(&'a [u8]);

/// `BLAKE2b(len(head) || head || tail)`, truncated to 32 bytes: the one
/// construction behind the chain hash and the two keyless digests below.
fn length_prefixed(head: Head<'_>, tail: Tail<'_>) -> [u8; HASH_LEN] {
    let mut hasher = Blake2b512::new();
    hasher.update((head.0.len() as u64).to_le_bytes());
    hasher.update(head.0);
    hasher.update(tail.0);
    prefix(&hasher.finalize())
}

/// Domain-separation tag of the dev-login seed. The post-build hook reads
/// these bytes in a release wasm as the mark of the development sign-in
/// (`ZK-045`), so a rename moves `scripts/trunk_post_build.py` too.
#[cfg(any(test, feature = "dev-login"))]
const DEV_SEED_DOMAIN: &[u8] = b"ambre-dev-seed";

/// The seed a dev login derives from a username. The same username always
/// yields the same keys, so a refresh re-derives the identity with no
/// server-side key storage. Dev login only; a real account draws its seed
/// from the CSPRNG. Behind the `dev-login` feature, which no release build
/// turns on (`ZK-045`). The unit tests of this crate compile it too: the
/// mutation run builds no feature, and still reaches its golden test.
/// `cfg(test)` never holds in a build that depends on this crate.
#[cfg(any(test, feature = "dev-login"))]
pub fn dev_seed(
    username: &ambre_core::Validated<ambre_core::DisplayName>,
) -> crate::keys::MasterSeed {
    crate::keys::MasterSeed::from_array(length_prefixed(
        Head(DEV_SEED_DOMAIN),
        Tail(username.as_str().as_bytes()),
    ))
}

/// A keyless 32-byte digest of a whole container file, for the fixture
/// sidecar that catches a flipped byte. Not a link of the snapshot chain: its head is
/// empty, which keeps the digests of the committed corpus.
pub fn file_digest<F: ambre_client_core::ContainerFile>(
    file: &F,
) -> FixedBytes<ambre_core::FileDigest> {
    FixedBytes::from_array(length_prefixed(Head(&[]), Tail(file.as_ref())))
}
