use super::{
    Encoded, EncodedKind, FixedBytes, MASTER_KEY_SALT_LEN, MasterKeySalt, SealedDevice, SealedName,
    WrappedDocKey, WrappedMasterKey,
};

fn wire(len: usize) -> String {
    serde_json::to_string(&Encoded::<SealedName>::new(vec![7; len])).unwrap()
}

fn reads<K: EncodedKind>(len: usize) -> bool {
    serde_json::from_str::<Encoded<K>>(&wire(len)).is_ok()
}

#[test]
fn an_encoded_value_travels_as_its_url_safe_base64() {
    let name = Encoded::<SealedName>::new(vec![0xab, 0xcd, 0xef]);
    assert_eq!(serde_json::to_string(&name).unwrap(), "\"q83v\"");
    let parsed: Encoded<SealedName> = serde_json::from_str("\"q83v\"").unwrap();
    assert_eq!(parsed.as_bytes(), &[0xab, 0xcd, 0xef]);
    assert_eq!(format!("{parsed:?}"), "SealedName(3 bytes)");
}

#[test]
fn a_value_that_is_not_base64_refuses_the_read() {
    assert!(serde_json::from_str::<Encoded<SealedName>>("\"not base64!\"").is_err());
    assert!(serde_json::from_str::<Encoded<SealedName>>("\"q83\"").is_err());
}

/// `SRV-226`: each role whose layout fixes its length reads that length
/// alone. An empty value, one byte short and one byte past are refused.
#[test]
fn a_fixed_role_refuses_any_other_length() {
    fn only<K: EncodedKind>(lengths: &[usize]) {
        for &len in lengths {
            assert!(reads::<K>(len), "{len}");
            for near in [len - 1, len + 1] {
                assert_eq!(reads::<K>(near), lengths.contains(&near), "{near}");
            }
        }
        assert!(!reads::<K>(0));
    }
    only::<WrappedDocKey>(Encoded::<WrappedDocKey>::LENGTHS);
    only::<WrappedMasterKey>(Encoded::<WrappedMasterKey>::LENGTHS);
    // Audit `P59`: no unversioned layout of either is read.
    assert_eq!(Encoded::<WrappedDocKey>::LENGTHS, [73, 105, 1193, 1225]);
    assert_eq!(Encoded::<WrappedMasterKey>::LENGTHS, [73]);
    assert!(reads::<SealedDevice>(43) && !reads::<SealedDevice>(44));
    for unversioned in [72, 104] {
        assert!(!reads::<WrappedDocKey>(unversioned), "{unversioned}");
    }
    assert!(!reads::<WrappedMasterKey>(72));
    assert!(reads::<SealedName>(0) && reads::<SealedName>(Encoded::<SealedName>::MAX_LEN));
}

/// A salt of any width but its own is refused when it is built, from a
/// slice or from the JSON wire. So a short one never reaches the
/// passphrase derivation at unlock.
#[test]
fn a_master_key_salt_of_another_width_is_refused_when_built() {
    for width in [16, 33, 0] {
        assert!(FixedBytes::<MasterKeySalt>::from_slice(&vec![0xAB; width]).is_err());
    }
    let salt = FixedBytes::<MasterKeySalt>::from_slice(&[0xAB; MASTER_KEY_SALT_LEN]).unwrap();
    assert_eq!(salt, FixedBytes::from_array([0xAB; 32]));
    let json = serde_json::to_string(&salt).unwrap();
    assert_eq!(json, format!("\"{}\"", "ab".repeat(32)));
    let back: FixedBytes<MasterKeySalt> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, salt);
    let short = format!("\"{}\"", "ab".repeat(31));
    assert!(serde_json::from_str::<FixedBytes<MasterKeySalt>>(&short).is_err());
    assert_eq!(format!("{salt:?}"), "MasterKeySalt(32 bytes)");
}

/// `SRV-230`: a sealed name reads up to the longest name in four-byte
/// characters, and a byte past it is refused.
#[test]
fn a_sealed_name_past_the_longest_name_is_refused() {
    assert_eq!(Encoded::<SealedName>::MAX_LEN, 185 + 4 * 128);
    assert!(reads::<SealedName>(Encoded::<SealedName>::MAX_LEN));
    assert!(!reads::<SealedName>(Encoded::<SealedName>::MAX_LEN + 1));
}
