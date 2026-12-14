use super::*;
use ambre_core::PublicKey;
use ambre_core::id::Snapshot;
use ambre_protocol::messages::{
    Ciphertext, CommitmentTag, DeltaAuthor, Nonce, Seq, Signature, Update,
};
use ambre_protocol::public_data::UpdatePublicData;
use ed25519_dalek::{Signer, SigningKey};

#[test]
fn valid_signature_is_accepted() {
    let secret_bytes: [u8; 32] = [
        0xcd, 0x06, 0x85, 0x43, 0x6b, 0xa1, 0xf7, 0x1e, 0x32, 0xce, 0x9a, 0x84, 0xbd, 0xc6, 0xfe,
        0xa0, 0xb6, 0x49, 0x12, 0x1d, 0x8b, 0xf8, 0x43, 0xa2, 0xdd, 0xc6, 0x9f, 0x14, 0xf3, 0x5a,
        0x3c, 0xb9,
    ];
    let signing_key = SigningKey::from_bytes(&secret_bytes);
    let pubkey_bytes: [u8; 32] = signing_key.verifying_key().to_bytes();
    let pubkey = FixedBytes::<PublicKey>::from_array(pubkey_bytes);

    let public_data = UpdatePublicData {
        document_id: Id::<Document>::from_bytes([0u8; 16]),
        pub_key: pubkey,
        key_id: FixedBytes::<ambre_core::KeyId>::from_array([0u8; 16]),
        snapshot_id: Id::<Snapshot>::from_bytes([1u8; 16]),
        clock: Seq::<DeltaAuthor>::new(1),
        log_head: ambre_protocol::LogHead::EMPTY,
        log_entry: None,
    };
    let nonce = FixedBytes::<Nonce>::from_array([3u8; 24]);
    let ciphertext = ambre_core::Payload::<Ciphertext>::new(vec![4, 5, 6]);
    let commitment_tag = FixedBytes::<CommitmentTag>::from_array([7u8; 32]);

    let public_data_bytes = postcard::to_allocvec(&public_data).unwrap();
    let mut signed_data = Vec::new();
    push_framed(&mut signed_data, nonce.as_slice());
    push_framed(&mut signed_data, ciphertext.as_bytes());
    push_framed(&mut signed_data, &public_data_bytes);
    push_framed(&mut signed_data, commitment_tag.as_slice());

    let sig = signing_key.sign(&signed_data);
    let signature = FixedBytes::<Signature>::from_array(sig.to_bytes());

    let update = Update {
        ciphertext,
        nonce,
        public_data,
        commitment_tag,
        signature,
    };

    verify_update_signature(&pubkey, &update).expect("valid signature must be accepted");
}

/// Holds `SYNC-072` on the relay: the second encoding of a valid signature
/// is refused, and so is a small-order key with its universal forgery.
#[test]
fn only_the_canonical_signature_is_accepted() {
    // The order of the Ed25519 group, little-endian.
    const GROUP_ORDER: [u8; 32] = [
        0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, 0xd6, 0x9c, 0xf7, 0xa2, 0xde, 0xf9, 0xde,
        0x14, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x10,
    ];
    let signing_key = SigningKey::from_bytes(&[9u8; 32]);
    let pubkey = FixedBytes::<PublicKey>::from_array(signing_key.verifying_key().to_bytes());
    let nonce = FixedBytes::<Nonce>::from_array([1; 24]);
    let ciphertext =
        ambre_core::Payload::<ambre_protocol::messages::Ciphertext>::new(b"c".to_vec());
    let tag = FixedBytes::<CommitmentTag>::from_array([2; 32]);
    let mut signed = Vec::new();
    for field in [
        nonce.as_slice(),
        ciphertext.as_bytes(),
        b"p",
        tag.as_slice(),
    ] {
        push_framed(&mut signed, field);
    }
    let sig = signing_key.sign(&signed).to_bytes();
    let check = |key: &FixedBytes<PublicKey>, signature: [u8; 64]| {
        verify_sealed_signature(
            key,
            &nonce,
            &ciphertext,
            &ambre_core::Aad::of(b"p"),
            &tag,
            &FixedBytes::<Signature>::from_array(signature),
        )
    };
    assert!(check(&pubkey, sig).is_ok());

    // The scalar raised by the group order: the same point equation holds.
    let mut malleated = sig;
    let mut carry = 0u16;
    for (s, l) in malleated[32..].iter_mut().zip(GROUP_ORDER) {
        let sum = u16::from(*s) + u16::from(l) + carry;
        *s = sum as u8;
        carry = sum >> 8;
    }
    assert!(check(&pubkey, malleated).is_err());

    // The identity point, and (R = identity, S = 0), valid for any message
    // under a lax check.
    let mut identity = [0u8; 32];
    identity[0] = 1;
    let mut forged = [0u8; 64];
    forged[..32].copy_from_slice(&identity);
    let small = FixedBytes::<PublicKey>::from_array(identity);
    assert!(check(&small, forged).is_err());
}

#[test]
fn invalid_signature_is_rejected() {
    let pubkey = FixedBytes::<PublicKey>::from_array([42u8; 32]);

    let update = Update {
        ciphertext: ambre_core::Payload::<Ciphertext>::new(vec![1u8]),
        nonce: FixedBytes::<Nonce>::from_array([0u8; 24]),
        public_data: UpdatePublicData {
            document_id: Id::<Document>::from_bytes([0u8; 16]),
            pub_key: pubkey,
            key_id: FixedBytes::<ambre_core::KeyId>::from_array([0u8; 16]),
            snapshot_id: Id::<Snapshot>::from_bytes([0u8; 16]),
            clock: Seq::<DeltaAuthor>::new(0),
            log_head: ambre_protocol::LogHead::EMPTY,
            log_entry: None,
        },
        commitment_tag: FixedBytes::<CommitmentTag>::from_array([0u8; 32]),
        signature: FixedBytes::<Signature>::from_array([0u8; 64]),
    };

    assert!(verify_update_signature(&update.public_data.pub_key, &update).is_err());
}

#[test]
fn tampered_ciphertext_rejects_signature() {
    let secret_bytes: [u8; 32] = [
        0xab, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66,
        0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05,
        0x06, 0x07,
    ];
    let signing_key = SigningKey::from_bytes(&secret_bytes);
    let pubkey = FixedBytes::<PublicKey>::from_array(signing_key.verifying_key().to_bytes());

    let public_data = UpdatePublicData {
        document_id: Id::<Document>::from_bytes([0u8; 16]),
        pub_key: pubkey,
        key_id: FixedBytes::<ambre_core::KeyId>::from_array([0u8; 16]),
        snapshot_id: Id::<Snapshot>::from_bytes([0u8; 16]),
        clock: Seq::<DeltaAuthor>::new(0),
        log_head: ambre_protocol::LogHead::EMPTY,
        log_entry: None,
    };
    let nonce = FixedBytes::<Nonce>::from_array([0u8; 24]);
    let ciphertext = ambre_core::Payload::<Ciphertext>::new(vec![1, 2, 3]);
    let commitment_tag = FixedBytes::<CommitmentTag>::from_array([0u8; 32]);

    let public_data_bytes = postcard::to_allocvec(&public_data).unwrap();
    let mut signed_data = vec![];
    push_framed(&mut signed_data, nonce.as_slice());
    push_framed(&mut signed_data, ciphertext.as_bytes());
    push_framed(&mut signed_data, &public_data_bytes);
    push_framed(&mut signed_data, commitment_tag.as_slice());

    let sig = signing_key.sign(&signed_data);

    let tampered = Update {
        ciphertext: ambre_core::Payload::<Ciphertext>::new(vec![9, 9, 9]),
        nonce,
        public_data,
        commitment_tag,
        signature: FixedBytes::<Signature>::from_array(sig.to_bytes()),
    };

    assert!(verify_update_signature(&pubkey, &tampered).is_err());
}

fn sign_ephemeral(
    signing_key: &SigningKey,
    pubkey: &FixedBytes<PublicKey>,
    doc_id: Id<Document>,
    ciphertext: Vec<u8>,
) -> ambre_protocol::Ephemeral {
    use ambre_protocol::messages::{Ephemerals, Seq};
    use ambre_protocol::public_data::EphemeralPublicData;
    let public_data = EphemeralPublicData {
        document_id: doc_id,
        pub_key: *pubkey,
        key_id: FixedBytes::<ambre_core::KeyId>::from_array([0u8; 16]),
        counter: Seq::<Ephemerals>::new(1),
        log_head: ambre_protocol::LogHead::EMPTY,
        log_entry: None,
    };
    let nonce = FixedBytes::<Nonce>::from_array([2u8; 24]);
    let commitment_tag = FixedBytes::<CommitmentTag>::from_array([3u8; 32]);
    let public_data_bytes = postcard::to_allocvec(&public_data).unwrap();
    let mut signed_data = Vec::new();
    push_framed(&mut signed_data, nonce.as_slice());
    push_framed(&mut signed_data, &ciphertext);
    push_framed(&mut signed_data, &public_data_bytes);
    push_framed(&mut signed_data, commitment_tag.as_slice());
    let sig = signing_key.sign(&signed_data);
    ambre_protocol::Ephemeral {
        ciphertext: ambre_core::Payload::<Ciphertext>::new(ciphertext),
        nonce,
        public_data,
        commitment_tag,
        signature: FixedBytes::<Signature>::from_array(sig.to_bytes()),
    }
}

#[test]
fn valid_ephemeral_signature_is_accepted() {
    let signing_key = SigningKey::from_bytes(&[11u8; 32]);
    let pubkey = FixedBytes::<PublicKey>::from_array(signing_key.verifying_key().to_bytes());
    let doc_id = Id::<Document>::from_bytes([9u8; 16]);
    let eph = sign_ephemeral(&signing_key, &pubkey, doc_id, vec![1, 2, 3, 4]);
    verify_ephemeral_signature(&pubkey, &eph).expect("valid ephemeral signature accepted");
}

#[test]
fn tampered_ephemeral_ciphertext_rejects_signature() {
    let signing_key = SigningKey::from_bytes(&[12u8; 32]);
    let pubkey = FixedBytes::<PublicKey>::from_array(signing_key.verifying_key().to_bytes());
    let doc_id = Id::<Document>::from_bytes([9u8; 16]);
    let mut eph = sign_ephemeral(&signing_key, &pubkey, doc_id, vec![1, 2, 3, 4]);
    // Flip the ciphertext after signing: the signature must no longer verify.
    eph.ciphertext = ambre_core::Payload::<Ciphertext>::new(vec![9, 9, 9, 9]);
    assert!(verify_ephemeral_signature(&pubkey, &eph).is_err());
}

#[test]
fn unsigned_ephemeral_is_rejected() {
    // The old handler broadcast this (all-zero signature) unverified.
    let pubkey = FixedBytes::<PublicKey>::from_array([7u8; 32]);
    let eph = ambre_protocol::Ephemeral {
        ciphertext: ambre_core::Payload::<Ciphertext>::new(vec![1, 2, 3]),
        nonce: FixedBytes::<Nonce>::from_array([0u8; 24]),
        public_data: ambre_protocol::public_data::EphemeralPublicData {
            document_id: Id::<Document>::from_bytes([0u8; 16]),
            pub_key: pubkey,
            key_id: FixedBytes::<ambre_core::KeyId>::from_array([0u8; 16]),
            counter: ambre_protocol::messages::Seq::<ambre_protocol::messages::Ephemerals>::new(1),
            log_head: ambre_protocol::LogHead::EMPTY,
            log_entry: None,
        },
        commitment_tag: FixedBytes::<CommitmentTag>::from_array([0u8; 32]),
        signature: FixedBytes::<Signature>::from_array([0u8; 64]),
    };
    assert!(verify_ephemeral_signature(&pubkey, &eph).is_err());
}
