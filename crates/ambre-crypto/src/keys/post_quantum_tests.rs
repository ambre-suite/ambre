use sha2::{Digest, Sha256};
use x_wing::KeyExport as _;

use super::{MLDSA_DOMAIN, XWING_DOMAIN};
use crate::MasterSeed;
use crate::keys::hierarchy::derive32;

/// The seed `[0x07; 32]`, the one the classical vectors of `ZK-009` take.
fn seed() -> MasterSeed {
    MasterSeed::from_array([0x07; 32])
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `ZK-065`: the seed of each post-quantum key is the first 32 bytes of
/// BLAKE2b-512 over its domain, then the Master Seed. The two seeds were
/// computed outside this crate, by Python's `hashlib.blake2b`. The digest of
/// each public key was computed by a program that calls `x-wing` and `ml-dsa`
/// on those seeds. A renamed domain, a reordered input, another hash or
/// another key generation gives every account other keys, and fails here.
#[test]
fn the_post_quantum_keys_match_the_frozen_domains() {
    const XWING_SEED: [u8; 32] = [
        0x81, 0x76, 0xae, 0xfe, 0xd3, 0x26, 0x5e, 0xe6, 0x41, 0x9f, 0x80, 0xb1, 0xb2, 0x2c, 0x08,
        0xeb, 0x1a, 0x9c, 0xfe, 0x4e, 0x45, 0xb6, 0x1e, 0x1f, 0x34, 0x2e, 0x97, 0x0a, 0xd1, 0xe6,
        0xef, 0xcf,
    ];
    const MLDSA_SEED: [u8; 32] = [
        0x12, 0x75, 0x45, 0x43, 0xd2, 0x81, 0x47, 0x78, 0x91, 0x77, 0x0f, 0x7a, 0xb0, 0xd2, 0xdc,
        0x0c, 0xbb, 0x7b, 0xd6, 0x1b, 0x88, 0x4f, 0x1e, 0x0a, 0x92, 0x87, 0x9c, 0x06, 0x91, 0x4a,
        0xa8, 0x81,
    ];
    let root = [0x07; 32];
    assert_eq!(derive32(XWING_DOMAIN, &root).expose(), &XWING_SEED);
    assert_eq!(derive32(MLDSA_DOMAIN, &root).expose(), &MLDSA_SEED);

    let xwing = seed().derive_xwing_key().public_key();
    assert_eq!(
        hex(&Sha256::digest(xwing.as_slice())),
        "a3f832b9935238776b452682eca9d8babe13b7f983bdd7393b33759be00c3b51"
    );
    let mldsa = seed().derive_mldsa_key().public_key();
    assert_eq!(
        hex(&Sha256::digest(mldsa.as_slice())),
        "635da4c4ef261633d044dbc5ef9c3100817134fe38a60af2427164a26b1d394b"
    );
}

/// One seed derives the same keys twice, and another seed derives others.
#[test]
fn one_seed_derives_one_pair_of_post_quantum_keys() {
    assert_eq!(
        seed().derive_xwing_key().public_key(),
        seed().derive_xwing_key().public_key()
    );
    let other = MasterSeed::from_array([0x08; 32]);
    assert_ne!(
        seed().derive_xwing_key().public_key(),
        other.derive_xwing_key().public_key()
    );
    assert_ne!(
        seed().derive_mldsa_key().public_key(),
        other.derive_mldsa_key().public_key()
    );
}

/// The debug form of a post-quantum key prints none of its bytes.
#[test]
fn a_post_quantum_key_prints_no_byte() {
    assert_eq!(
        format!("{:?}", seed().derive_xwing_key()),
        "XWingKey([REDACTED])"
    );
    assert_eq!(
        format!("{:?}", seed().derive_mldsa_key()),
        "MlDsaKey([REDACTED])"
    );
}

/// The bytes of a hexadecimal fixture.
fn unhex(text: &str) -> Vec<u8> {
    let text = text.trim();
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(text.get(at..at + 2).expect("two digits"), 16).expect("hex"))
        .collect()
}

/// A message an ML-DSA-65 known answer signs.
struct KnownMessage(&'static [u8]);

impl ambre_core::Transcript for KnownMessage {
    fn covered_bytes(&self) -> &[u8] {
        self.0
    }
}

/// `ZK-069`: the X-Wing key of the seed opens a stored ciphertext to its
/// stored secret. The same randomness encapsulates to that ciphertext again.
/// The ML-DSA-65 key verifies a stored signature, and signs the message to the
/// same bytes. Both crates are pinned. So a release that moved the combiner
/// or the signing fails here before any wrap or anchor turns unreadable.
#[test]
fn the_post_quantum_schemes_hold_their_known_answers() {
    const SHARED: &str = "7dc62a939db136931d6189a0fa2bae2ead8233abc34ac869f519ea60a047330f";
    let stored = unhex(include_str!(
        "../../tests/fixtures/post_quantum/xwing_ciphertext.hex"
    ));
    let ct: [u8; x_wing::CIPHERTEXT_SIZE] = stored.as_slice().try_into().expect("a ciphertext");
    let key = seed().derive_xwing_key();
    assert_eq!(hex(key.decapsulate(&ct).expose()), SHARED);
    let encapsulation = x_wing::EncapsulationKey::try_from(key.public_key().as_slice())
        .expect("an encapsulation key");
    let randomness = x_wing::kem::common::array::ArrayN::<u8, 64>::from([0x42; 64]);
    let (again, shared) = encapsulation.encapsulate_deterministic(&randomness);
    let again: [u8; x_wing::CIPHERTEXT_SIZE] = again.into();
    assert_eq!(again, ct);
    assert_eq!(hex(&shared), SHARED);

    let message = KnownMessage(b"ambre-mldsa-known-answer");
    let signature = ambre_core::FixedBytes::<ambre_core::MlDsaSignature>::from_slice(&unhex(
        include_str!("../../tests/fixtures/post_quantum/mldsa_signature.hex"),
    ))
    .expect("a signature");
    let signer = seed().derive_mldsa_key();
    assert_eq!(
        super::verify_ml_dsa(&signer.public_key(), &message, &signature),
        Ok(())
    );
    assert_eq!(signer.sign(&message).expect("a signature"), signature);
}

/// A hexadecimal field of an official vector.
fn field(case: &serde_json::Value, name: &str) -> Vec<u8> {
    unhex(
        case[name]
            .as_str()
            .unwrap_or_else(|| panic!("a vector with no `{name}`")),
    )
}

/// `ZK-070`: X-Wing conforms to the first vector of its draft
/// (`fixtures/THIRD_PARTY.md`). The seed expands to its public key, its
/// randomness encapsulates to its ciphertext and secret, and the ciphertext
/// opens to that secret.
#[test]
fn x_wing_answers_the_vector_of_its_draft() {
    let cases: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/post_quantum/xwing_test_vectors.json"
    ))
    .expect("the vectors parse");
    let cases = cases.as_array().expect("a list");
    assert!(!cases.is_empty(), "no vector");
    for case in cases {
        let sk: [u8; 32] = field(case, "sk").as_slice().try_into().expect("a seed");
        let key = <x_wing::DecapsulationKey as x_wing::KeyInit>::new(&sk.into());
        let public = x_wing::Decapsulator::encapsulation_key(&key).to_bytes();
        assert_eq!(public.0.as_slice(), field(case, "pk").as_slice());
        let encapsulation = x_wing::EncapsulationKey::try_from(field(case, "pk").as_slice())
            .expect("an encapsulation key");
        let randomness =
            x_wing::kem::common::array::ArrayN::<u8, 64>::try_from(field(case, "eseed").as_slice())
                .expect("64 bytes");
        let (made, shared) = encapsulation.encapsulate_deterministic(&randomness);
        let made: [u8; x_wing::CIPHERTEXT_SIZE] = made.into();
        assert_eq!(made.as_slice(), field(case, "ct").as_slice());
        assert_eq!(shared.as_slice(), field(case, "ss").as_slice());
        let opened = x_wing::Decapsulate::decapsulate(&key, &made.into());
        assert_eq!(opened.as_slice(), field(case, "ss").as_slice());
    }
}

/// The ML-DSA-65 tests of an ACVP file, each group of the cut.
fn acvp_tests(text: &str) -> Vec<serde_json::Value> {
    let file: serde_json::Value = serde_json::from_str(text).expect("the vectors parse");
    assert_eq!(file["algorithm"], "ML-DSA");
    let tests: Vec<serde_json::Value> = file["testGroups"]
        .as_array()
        .into_iter()
        .flatten()
        .inspect(|group| assert_eq!(group["parameterSet"], "ML-DSA-65"))
        .flat_map(|group| group["tests"].as_array().cloned().unwrap_or_default())
        .collect();
    assert!(!tests.is_empty(), "no vector");
    tests
}

/// `ZK-070`: ML-DSA-65 conforms to the ACVP vectors of NIST
/// (`fixtures/THIRD_PARTY.md`). A seed generates its public key. Two
/// signatures verify in their context, and a signature with a modified hint
/// is refused, through the empty context [`super::verify_ml_dsa`] checks.
#[test]
fn ml_dsa_answers_the_vectors_of_nist() {
    use ml_dsa::{Keypair as _, MlDsa65};
    for case in acvp_tests(include_str!(
        "../../tests/fixtures/post_quantum/ml_dsa_65_keygen.json"
    )) {
        let seed: [u8; 32] = field(&case, "seed").as_slice().try_into().expect("a seed");
        let signer = ml_dsa::SigningKey::<MlDsa65>::from_seed(&seed.into());
        assert_eq!(
            signer.verifying_key().encode().0.as_slice(),
            field(&case, "pk").as_slice()
        );
    }
    for case in acvp_tests(include_str!(
        "../../tests/fixtures/post_quantum/ml_dsa_65_sigver.json"
    )) {
        let passed = case["testPassed"].as_bool().expect("a verdict");
        let (pk, signature, message, context) = (
            field(&case, "pk"),
            field(&case, "signature"),
            field(&case, "message"),
            field(&case, "context"),
        );
        let encoded =
            ml_dsa::EncodedVerifyingKey::<MlDsa65>::try_from(pk.as_slice()).expect("a key");
        let key = ml_dsa::VerifyingKey::<MlDsa65>::decode(&encoded);
        let encoded = ml_dsa::EncodedSignature::<MlDsa65>::try_from(signature.as_slice())
            .expect("a signature");
        let verified = ml_dsa::Signature::<MlDsa65>::decode(&encoded)
            .is_some_and(|signed| key.verify_with_context(&message, &context, &signed));
        assert_eq!(verified, passed, "vector {}", case["tcId"]);
        if context.is_empty() {
            let key = ambre_core::FixedBytes::from_slice(&pk).expect("a key");
            let signature = ambre_core::FixedBytes::from_slice(&signature).expect("bytes");
            let message = KnownMessage(Box::leak(message.into_boxed_slice()));
            assert_eq!(
                super::verify_ml_dsa(&key, &message, &signature).is_ok(),
                passed
            );
        }
    }
}
