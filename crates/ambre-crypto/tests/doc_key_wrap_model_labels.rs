//! Ties the ProVerif model of the wrap of a document key to the code (`SYNC-349`).
//!
//! The model `proofs/doc_key_wrap.pv` names each domain label of the code on a `LABEL`
//! line. The test opens a wrap of the code with no code of the crate. It decapsulates,
//! derives and opens under the label bytes of the model. It then digests the wrap the same
//! way. A label changed on one side alone fails here, so the proof never holds for a design
//! the code left.
//!
//! The model is read at compile time, so the test runs wherever the crate builds. It runs on
//! the host alone, as every test of this crate outside `phone_bench.rs` does.
#![cfg(not(target_arch = "wasm32"))]

use ambre_core::id::{Document, Id};
use ambre_core::{FixedBytes, PublicKey};
use ambre_crypto::kem_wrap::{KemWrapper, wrap_digest};
use ambre_crypto::{DocumentKey, MasterSeed};
use blake2::{Blake2b512, Digest};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use hkdf::SimpleHkdf;

/// The model, as CI proves it.
const MODEL: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/proofs/doc_key_wrap.pv"
));

/// The labels the model must name, one for each domain of the code.
const LABELS: [&str; 3] = ["label_kem_wrap", "label_wrap_aad", "label_wrap_digest"];

/// The bytes of an X-Wing ciphertext, and of the nonce of a seal.
const CT_LEN: usize = 1120;
const NONCE_LEN: usize = 24;

/// The bytes of the `LABEL` line of `name`: the text between its two quotes.
fn label(name: &str) -> Vec<u8> {
    MODEL
        .lines()
        .find_map(|line| {
            let rest = line.trim().strip_prefix("LABEL ")?;
            let (named, text) = rest.split_once(' ')?;
            let text = text.trim().strip_prefix('"')?.strip_suffix('"')?;
            (named == name).then(|| text.as_bytes().to_vec())
        })
        .unwrap_or_default()
}

/// The first 32 bytes of BLAKE2b-512 over `parts`.
fn blake32(parts: &[&[u8]]) -> [u8; 32] {
    let mut hasher = Blake2b512::new();
    for part in parts {
        hasher.update(part);
    }
    let mut out = [0u8; 32];
    out.iter_mut()
        .zip(hasher.finalize())
        .for_each(|(out, byte)| *out = byte);
    out
}

/// The model names each label of the code, and no other.
#[test]
fn the_model_names_each_label_of_the_code() {
    let named: Vec<&str> = MODEL
        .lines()
        .filter_map(|line| line.trim().strip_prefix("LABEL ")?.split(' ').next())
        .collect();
    assert_eq!(named, LABELS);
}

/// A wrap the code made opens under the labels of the model, and its digest is the
/// digest of the model.
#[test]
fn a_wrap_of_the_code_opens_under_the_labels_of_the_model() {
    let bob_seed = [0x0b; 32];
    let bob = MasterSeed::from_array(bob_seed).derive_xwing_key();
    let bob_xwing = bob.public_key();
    let wrapper = FixedBytes::<PublicKey>::from_array([0x01; 32]);
    let recipient = FixedBytes::<PublicKey>::from_array([0x02; 32]);
    let document = Id::<Document>::from_bytes([0x0d; 16]);
    let key = DocumentKey::from_array([0x5a; 32]);
    let wrapped = KemWrapper::new(wrapper)
        .wrap(&recipient, &bob_xwing, document, &key, None)
        .unwrap();
    let bytes = wrapped.as_bytes();
    let (version, rest) = bytes.split_first().unwrap();
    let (ct, sealed) = rest.split_at(CT_LEN);
    let (nonce, body) = sealed.split_at(NONCE_LEN);

    // The decapsulation key of Bob, derived as `ZK-063` states it.
    let decap = x_wing::DecapsulationKey::from(blake32(&[b"ambre-xwing-v1", &bob_seed]));
    let ct_array: [u8; CT_LEN] = ct.try_into().unwrap();
    let shared = x_wing::Decapsulate::decapsulate(&decap, &ct_array.into());

    let info = [
        label("label_kem_wrap").as_slice(),
        document.as_bytes(),
        wrapper.as_slice(),
        recipient.as_slice(),
        bob_xwing.as_slice(),
        ct,
    ]
    .concat();
    let mut wrapping = [0u8; 32];
    SimpleHkdf::<Blake2b512>::new(None, &shared)
        .expand(&info, &mut wrapping)
        .unwrap();
    let aad = [
        label("label_wrap_aad").as_slice(),
        &[*version],
        document.as_bytes(),
    ]
    .concat();
    let opened = XChaCha20Poly1305::new(&wrapping.into())
        .decrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: body,
                aad: &aad,
            },
        )
        .unwrap();
    assert_eq!(opened, [0x5a; 32]);

    let digest = blake32(&[label("label_wrap_digest").as_slice(), bytes]);
    assert_eq!(wrap_digest(&wrapped).as_slice(), digest);
}
