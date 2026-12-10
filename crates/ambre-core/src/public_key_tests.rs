use super::{ExchangePublicKey, PublicKey};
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
