use super::{DebugForm, FixedBytes, FixedRole};
use crate::{Count, Octets};

/// A role wider than the 32 bytes serde derives an array for.
enum Wide {}

impl super::sealed::SealedRole for Wide {}

impl FixedRole for Wide {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Wide");
    type Array = [u8; 64];
}

/// A role whose debug form prints its width alone.
enum Short {}

impl super::sealed::SealedRole for Short {}

impl FixedRole for Short {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Short");
    const DEBUG: DebugForm = DebugForm::Length;
    type Array = [u8; 3];
}

#[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
struct Frame {
    head: u8,
    wide: FixedBytes<Wide>,
    tail: u8,
}

/// `BUS-031`: a binary format writes the bytes in order with no length
/// prefix, at any width, and reads back the same value.
#[test]
fn a_binary_format_writes_the_bytes_with_no_length_prefix() {
    let mut bytes = [0u8; 64];
    bytes.iter_mut().zip(0u8..).for_each(|(b, i)| *b = i);
    let frame = Frame {
        head: 0xAA,
        wide: FixedBytes::from_array(bytes),
        tail: 0xBB,
    };
    let wire = postcard::to_allocvec(&frame).unwrap();
    let mut expected = vec![0xAA];
    expected.extend_from_slice(&bytes);
    expected.push(0xBB);
    assert_eq!(wire, expected);
    assert_eq!(postcard::from_bytes::<Frame>(&wire).unwrap(), frame);
    assert!(postcard::from_bytes::<FixedBytes<Wide>>(&wire[..63]).is_err());
}

/// `SRV-242`: a readable format spells the value as lowercase
/// hexadecimal, and refuses a text that is not hexadecimal of its width.
#[test]
fn a_readable_format_spells_hexadecimal_and_refuses_another_width() {
    let value = FixedBytes::<Short>::from_array([0xAB, 0x01, 0xFF]);
    assert_eq!(serde_json::to_string(&value).unwrap(), "\"ab01ff\"");
    let back: FixedBytes<Short> = serde_json::from_str("\"ab01ff\"").unwrap();
    assert_eq!(back, value);
    for refused in [
        "\"ab01\"",
        "\"ab01ff00\"",
        "\"zz01ff\"",
        "\"\"",
        "[171,1,255]",
    ] {
        assert!(
            serde_json::from_str::<FixedBytes<Short>>(refused).is_err(),
            "{refused}"
        );
    }
}

#[test]
fn a_value_reads_from_its_width_alone() {
    assert_eq!(FixedBytes::<Short>::SIZE, Count::<Octets>::new(3));
    assert!(FixedBytes::<Short>::from_slice(&[1, 2]).is_err());
    assert!(FixedBytes::<Short>::from_slice(&[1, 2, 3, 4]).is_err());
    let value = FixedBytes::<Short>::from_slice(&[1, 2, 3]).unwrap();
    assert_eq!(value.as_array(), &[1, 2, 3]);
    assert_eq!(FixedBytes::<Short>::from_hex(&value.to_hex()), Ok(value));
}

#[test]
fn the_debug_form_follows_the_role() {
    let short = FixedBytes::<Short>::from_array([1, 2, 3]);
    assert_eq!(format!("{short:?}"), "Short(3 bytes)");
    let wide = FixedBytes::<Wide>::from_array([0x0f; 64]);
    assert_eq!(format!("{wide:?}"), format!("Wide({})", "0f".repeat(64)));
}
