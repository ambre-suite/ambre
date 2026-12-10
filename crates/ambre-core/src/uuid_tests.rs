use super::*;

#[test]
fn the_simple_form_is_the_hyphenated_one_without_hyphens() {
    let uuid = Uuid::from_bytes([0xab; 16]);
    assert_eq!(uuid.to_simple(), uuid.to_hyphenated().replace('-', ""));
    assert_eq!(Uuid::parse_str(&uuid.to_simple()).unwrap(), uuid);
}

#[test]
fn test_new() {
    let uuid = Uuid::new();
    let bytes = uuid.as_bytes();
    // UUID v7 has version bits 0b0111 in byte 6 (index 6)
    assert_eq!(bytes[6] >> 4, 0b0111);
    // Variant bits must be RFC 4122 (0b10xx)
    assert_eq!(bytes[8] >> 6, 0b10);
}

#[test]
fn test_from_bytes() {
    let bytes = [0x00; 16];
    let uuid = Uuid::from_bytes(bytes);
    assert_eq!(uuid.as_bytes(), &bytes);
}

#[test]
fn test_parse_and_to_hyphenated() {
    let s = "12345678-1234-5678-1234-567812345678";
    let uuid = Uuid::parse_str(s).unwrap();
    assert_eq!(uuid.to_hyphenated(), s);
}

proptest::proptest! {
    /// The tuple read reads the bytes the derive of `[u8; 16]` reads,
    /// and refuses what it refuses, in postcard and in JSON.
    #[test]
    fn the_tuple_read_reads_as_the_array_derive(
        bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..24),
        json in proptest::collection::vec(0_u16..300, 0..20),
    ) {
        proptest::prop_assert_eq!(
            postcard::from_bytes::<Uuid>(&bytes).ok().map(|uuid| uuid.0),
            postcard::from_bytes::<[u8; 16]>(&bytes).ok()
        );
        let text = serde_json::to_string(&json).unwrap();
        proptest::prop_assert_eq!(
            serde_json::from_str::<Uuid>(&text).ok().map(|uuid| uuid.0),
            serde_json::from_str::<[u8; 16]>(&text).ok()
        );
    }

    /// A uuid writes and reads back the bytes of the array.
    #[test]
    fn a_uuid_travels_as_its_array(bytes in proptest::prelude::any::<[u8; 16]>()) {
        let wire = postcard::to_allocvec(&Uuid(bytes)).unwrap();
        proptest::prop_assert_eq!(&wire, &postcard::to_allocvec(&bytes).unwrap());
        proptest::prop_assert_eq!(postcard::from_bytes::<Uuid>(&wire).unwrap(), Uuid(bytes));
    }
}

#[test]
fn test_serde() {
    let uuid = Uuid::new();
    let serialized = serde_json::to_string(&uuid).unwrap();
    let deserialized: Uuid = serde_json::from_str(&serialized).unwrap();
    assert_eq!(uuid, deserialized);
}
