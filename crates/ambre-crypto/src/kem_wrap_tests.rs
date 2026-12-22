use ambre_core::id::{Document, Id};
use ambre_core::{EntryDigest, FixedBytes, PublicKey};

use super::{KemWrapper, WrapEnds, open_kem_wrap, wrap_digest};
use crate::error::CryptoError;
use crate::{DocumentKey, MasterSeed, WrapVersion};

fn signing(byte: u8) -> FixedBytes<PublicKey> {
    FixedBytes::from_array([byte; 32])
}

fn doc(byte: u8) -> Id<Document> {
    Id::<Document>::from_bytes([byte; 16])
}

/// `SYNC-345`: a wrap of version 2 opens to the key and the anchor it sealed.
/// It opens under the X-Wing key of its recipient alone, for its document alone.
#[test]
fn a_kem_wrap_opens_for_its_recipient_and_document_alone() {
    let bob = MasterSeed::from_array([0x0b; 32]).derive_xwing_key();
    let carol = MasterSeed::from_array([0x0c; 32]).derive_xwing_key();
    let (alice_sign, bob_sign) = (signing(1), signing(2));
    let bob_xwing = bob.public_key();
    let key = DocumentKey::from_array([0x5a; 32]);
    let anchor = FixedBytes::<EntryDigest>::from_array([0x66; 32]);
    let wrapped = KemWrapper::new(alice_sign)
        .wrap(&bob_sign, &bob_xwing, doc(1), &key, Some(&anchor))
        .unwrap();
    assert_eq!(wrapped.as_bytes()[0], WrapVersion::V2.byte());
    let ends = WrapEnds {
        wrapper: &alice_sign,
        recipient: &bob_sign,
        recipient_xwing: &bob_xwing,
    };
    let (opened, opened_anchor) = open_kem_wrap(&bob, ends, doc(1), &wrapped).unwrap();
    assert_eq!(opened.as_bytes(), key.as_bytes());
    assert_eq!(opened_anchor, Some(anchor));

    assert!(matches!(
        open_kem_wrap(&carol, ends, doc(1), &wrapped),
        Err(CryptoError::AeadFailed)
    ));
    assert!(matches!(
        open_kem_wrap(&bob, ends, doc(2), &wrapped),
        Err(CryptoError::AeadFailed)
    ));
    // The signing keys are inputs of the wrapping key: a wrap read under
    // another wrapper opens nothing.
    let other = signing(9);
    let moved = WrapEnds {
        wrapper: &other,
        ..ends
    };
    assert!(open_kem_wrap(&bob, moved, doc(1), &wrapped).is_err());
}

/// The opener of version 2 refuses a wrap of version 1 and a byte no version
/// names. It refuses bytes with no version byte too (`SYNC-289`, `SYNC-347`).
#[test]
fn a_wrap_of_the_other_version_is_refused() {
    let bob = MasterSeed::from_array([0x0b; 32]).derive_xwing_key();
    let bob_xwing = bob.public_key();
    let key = DocumentKey::from_array([0x5a; 32]);
    let (alice_sign, bob_sign) = (signing(1), signing(2));
    let ends = || WrapEnds {
        wrapper: &alice_sign,
        recipient: &bob_sign,
        recipient_xwing: &bob_xwing,
    };
    let v2 = KemWrapper::new(alice_sign)
        .wrap(&bob_sign, &bob_xwing, doc(1), &key, None)
        .unwrap();
    assert!(open_kem_wrap(&bob, ends(), doc(1), &v2).is_ok());
    let with_byte = |byte: u8| {
        let mut bytes = v2.as_bytes().to_vec();
        bytes[0] = byte;
        ambre_core::Encoded::new(bytes)
    };
    for byte in [WrapVersion::V1.byte(), 0, 3, 0xff] {
        assert!(
            matches!(
                open_kem_wrap(&bob, ends(), doc(1), &with_byte(byte)),
                Err(CryptoError::UnversionedWrap)
            ),
            "byte {byte}"
        );
    }
    let stripped = ambre_core::Encoded::new(v2.as_bytes()[1..].to_vec());
    assert!(open_kem_wrap(&bob, ends(), doc(1), &stripped).is_err());
}

/// `SYNC-346`: a batch encapsulates once per recipient. Two documents for one
/// recipient share the ciphertext, and each still opens to its own key. A
/// second recipient costs a second encapsulation.
#[test]
fn a_batch_encapsulates_once_per_recipient() {
    let bob = MasterSeed::from_array([0x0b; 32]).derive_xwing_key();
    let carol = MasterSeed::from_array([0x0c; 32]).derive_xwing_key();
    let (alice_sign, bob_sign, carol_sign) = (signing(1), signing(2), signing(3));
    let (bob_xwing, carol_xwing) = (bob.public_key(), carol.public_key());
    let mut batch = KemWrapper::new(alice_sign);
    let keys = [
        DocumentKey::from_array([0x01; 32]),
        DocumentKey::from_array([0x02; 32]),
    ];
    let wraps: Vec<_> = keys
        .iter()
        .zip([doc(1), doc(2)])
        .map(|(key, document)| {
            batch
                .wrap(&bob_sign, &bob_xwing, document, key, None)
                .unwrap()
        })
        .collect();
    assert_eq!(batch.encapsulations().get(), 1);
    let ct = |w: &ambre_core::Encoded<ambre_core::WrappedDocKey>| w.as_bytes()[1..1121].to_vec();
    assert_eq!(ct(&wraps[0]), ct(&wraps[1]));
    let ends = WrapEnds {
        wrapper: &alice_sign,
        recipient: &bob_sign,
        recipient_xwing: &bob_xwing,
    };
    for ((wrapped, key), document) in wraps.iter().zip(&keys).zip([doc(1), doc(2)]) {
        let (opened, _) = open_kem_wrap(&bob, ends, document, wrapped).unwrap();
        assert_eq!(opened.as_bytes(), key.as_bytes());
    }
    batch
        .wrap(&carol_sign, &carol_xwing, doc(1), &keys[0], None)
        .unwrap();
    assert_eq!(batch.encapsulations().get(), 2);
}

/// The digest of a wrap changes with each byte of it. Two wraps of one key
/// are two digests, since each seal draws its own nonce.
#[test]
fn the_wrap_digest_covers_every_byte() {
    let bob = MasterSeed::from_array([0x0b; 32]).derive_xwing_key();
    let mut batch = KemWrapper::new(signing(1));
    let key = DocumentKey::from_array([0x5a; 32]);
    let a = batch
        .wrap(&signing(2), &bob.public_key(), doc(1), &key, None)
        .unwrap();
    let b = batch
        .wrap(&signing(2), &bob.public_key(), doc(1), &key, None)
        .unwrap();
    assert_ne!(wrap_digest(&a), wrap_digest(&b));
    let mut bytes = a.as_bytes().to_vec();
    if let Some(last) = bytes.last_mut() {
        *last ^= 1;
    }
    assert_ne!(
        wrap_digest(&a),
        wrap_digest(&ambre_core::Encoded::new(bytes))
    );
    assert_eq!(wrap_digest(&a), wrap_digest(&a));
}

/// An X-Wing key that is no valid key is refused before any encapsulation.
#[test]
fn an_invalid_x_wing_key_is_refused() {
    let bad = FixedBytes::<ambre_core::XWingPublicKey>::from_array([0xff; 1216]);
    let wrapped = KemWrapper::new(signing(1)).wrap(
        &signing(2),
        &bad,
        doc(1),
        &DocumentKey::from_array([0x5a; 32]),
        None,
    );
    assert!(matches!(wrapped, Err(CryptoError::WeakPublicKey)));
}

/// The debug form of a wrapper names the account it wraps for and how many
/// encapsulations it holds, and no secret of them.
#[test]
fn the_debug_form_of_a_wrapper_names_its_account_and_its_count() {
    let wrapper = KemWrapper::new(signing(1));
    let shown = format!("{wrapper:?}");
    assert!(shown.starts_with("KemWrapper {"), "{shown}");
    assert!(shown.contains("encapsulations: 0"), "{shown}");
}

/// Each version a wrap writes reads back from its byte, and the byte of no
/// version reads as none. The version 1 byte reads as V1, which the reader
/// then refuses by name, not as an unknown byte.
#[test]
fn each_wrap_version_reads_back_from_its_byte_alone() {
    for version in [WrapVersion::V1, WrapVersion::V2] {
        assert_eq!(WrapVersion::from_byte(version.byte()), Some(version));
    }
    assert_eq!(WrapVersion::from_byte(1), Some(WrapVersion::V1));
    assert_eq!(WrapVersion::from_byte(0), None);
    assert_eq!(WrapVersion::from_byte(3), None);
}
