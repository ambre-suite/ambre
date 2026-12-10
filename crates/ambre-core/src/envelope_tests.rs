use super::{Ciphertext, CommitmentTag, Nonce, Signature};
use crate::authorship::SessionNonce;
use crate::{Count, FixedBytes, KeyId, Octets, Payload, PublicKey};

/// A ciphertext prints its length and none of its bytes (`ZK-006`).
#[test]
fn a_ciphertext_debug_prints_no_byte() {
    let ciphertext = Payload::<Ciphertext>::new(vec![0xab; 3]);
    let debug = format!("{ciphertext:?}");
    assert_eq!(debug, "Ciphertext(3 bytes)");
    assert!(!debug.contains("171") && !debug.contains("ab"));
}

/// A ciphertext writes the bytes the `serde_bytes` form wrote, in postcard
/// and in JSON, and reads that form back.
#[test]
fn a_ciphertext_keeps_its_serde_bytes() {
    let bytes = vec![0, 1, 0xfe, 0xff];
    let old = serde_bytes::Bytes::new(&bytes);
    let ciphertext = Payload::<Ciphertext>::new(bytes.clone());
    let wire = postcard::to_allocvec(&ciphertext).unwrap();
    assert_eq!(wire, postcard::to_allocvec(&old).unwrap());
    let back: Payload<Ciphertext> = postcard::from_bytes(&wire).unwrap();
    assert_eq!(back, ciphertext);
    let json = serde_json::to_string(&ciphertext).unwrap();
    assert_eq!(json, serde_json::to_string(&old).unwrap());
    let back: Payload<Ciphertext> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, ciphertext);
}

/// Each fixed-size type states the size it frames, the length of its
/// array.
#[test]
fn a_fixed_size_type_states_the_length_of_its_array() {
    assert_eq!(FixedBytes::<Nonce>::SIZE, Count::<Octets>::new(24));
    assert_eq!(FixedBytes::<CommitmentTag>::SIZE, Count::<Octets>::new(32));
    assert_eq!(FixedBytes::<Signature>::SIZE, Count::<Octets>::new(64));
    assert_eq!(FixedBytes::<KeyId>::SIZE, Count::<Octets>::new(16));
    assert_eq!(FixedBytes::<SessionNonce>::SIZE, Count::<Octets>::new(16));
    assert_eq!(FixedBytes::<PublicKey>::SIZE, Count::<Octets>::new(32));
}

/// A split reads one value from the front and hands back the bytes after
/// it. Bytes short of one value give nothing.
#[test]
fn a_split_reads_one_value_from_the_front_and_refuses_short_bytes() {
    let nonce = FixedBytes::<Nonce>::from_array([7; 24]);
    let mut bytes = vec![7; 24];
    bytes.extend_from_slice(b"rest");
    assert_eq!(
        FixedBytes::<Nonce>::split_from(&bytes),
        Some((nonce, &b"rest"[..]))
    );
    assert_eq!(
        FixedBytes::<Nonce>::split_from(&[7; 24]),
        Some((nonce, &[][..]))
    );
    assert_eq!(FixedBytes::<Nonce>::split_from(&[7; 23]), None);
    let (key_id, rest) = FixedBytes::<KeyId>::split_from(&[3; 20]).unwrap();
    assert_eq!(
        (key_id, rest),
        (FixedBytes::from_array([3; 16]), &[3; 4][..])
    );
    assert_eq!(FixedBytes::<PublicKey>::split_from(&[1; 31]), None);
    assert_eq!(FixedBytes::<Signature>::split_from(&[]), None);
}

/// A push appends the bytes a split reads back, after what `out` held.
#[test]
fn a_push_appends_the_bytes_a_split_reads_back() {
    let nonce = FixedBytes::<Nonce>::from_array([7; 24]);
    let mut out = b"head".to_vec();
    FixedBytes::<KeyId>::from_array([3; 16]).push_to(&mut out);
    nonce.push_to(&mut out);
    let rest = out.strip_prefix(b"head").unwrap();
    let (key_id, rest) = FixedBytes::<KeyId>::split_from(rest).unwrap();
    assert_eq!(key_id, FixedBytes::from_array([3; 16]));
    assert_eq!(
        FixedBytes::<Nonce>::split_from(rest),
        Some((nonce, &[][..]))
    );
}
