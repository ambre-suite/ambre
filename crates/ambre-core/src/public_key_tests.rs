use super::{ExchangePublicKey, MlDsaPublicKey, PublicKey, XWingPublicKey};
use crate::FixedBytes;

#[test]
fn a_key_reads_its_own_width_alone() {
    let slice = [0x99; 32];
    let pk = FixedBytes::<PublicKey>::from_slice(&slice).unwrap();
    assert_eq!(pk.as_slice(), slice);
    assert!(FixedBytes::<PublicKey>::from_slice(&[0x00; 31]).is_err());
    assert!(FixedBytes::<PublicKey>::from_slice(&[0x00; 33]).is_err());
}

#[test]
fn a_key_reads_its_own_hex() {
    let pk = FixedBytes::<PublicKey>::from_array([0x01; 32]);
    assert_eq!(pk.to_hex(), "01".repeat(32));
    assert_eq!(FixedBytes::from_hex(&pk.to_hex()), Ok(pk));
    let key = FixedBytes::<ExchangePublicKey>::from_array([0x0f; 32]);
    assert_eq!(FixedBytes::from_hex(&key.to_hex()), Ok(key));
    assert_eq!(format!("{key:?}"), "ExchangePublicKey(0x0f0f0f0f...)");
}

/// The relay's JSON spells a key as the hexadecimal of its 32 bytes, the
/// text the hexadecimal key types held before.
#[test]
fn a_key_travels_as_its_hex_in_json() {
    let pk = FixedBytes::<PublicKey>::from_array([0xaa; 32]);
    let json = serde_json::to_string(&pk).unwrap();
    assert_eq!(json, format!("\"{}\"", "aa".repeat(32)));
    assert_eq!(
        serde_json::from_str::<FixedBytes<PublicKey>>(&json).unwrap(),
        pk
    );
}

/// The two post-quantum roles read their own width alone, and travel as
/// their hexadecimal, as the classical roles do.
#[test]
fn a_post_quantum_key_reads_its_own_width_alone() {
    assert!(FixedBytes::<XWingPublicKey>::from_slice(&[0x01; 1216]).is_ok());
    assert!(FixedBytes::<XWingPublicKey>::from_slice(&[0x01; 1215]).is_err());
    assert!(FixedBytes::<MlDsaPublicKey>::from_slice(&[0x02; 1952]).is_ok());
    assert!(FixedBytes::<MlDsaPublicKey>::from_slice(&[0x02; 1216]).is_err());
    let key = FixedBytes::<MlDsaPublicKey>::from_array([0x0e; 1952]);
    let json = serde_json::to_string(&key).unwrap();
    assert_eq!(
        serde_json::from_str::<FixedBytes<MlDsaPublicKey>>(&json).unwrap(),
        key
    );
    assert_eq!(format!("{key:?}"), "MlDsaPublicKey(0x0e0e0e0e...)");
}
