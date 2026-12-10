use super::{Opaque, OpaqueKind, OpaqueLength, SealedAtRest, WireOpaque};

enum Candidates {}
impl OpaqueKind for Candidates {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("IceCandidate");
    const LENGTH: OpaqueLength = OpaqueLength::Bytes;
}
impl WireOpaque for Candidates {}

enum Values {}
impl OpaqueKind for Values {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("StoredMarkValue");
    const LENGTH: OpaqueLength = OpaqueLength::Chars;
}

enum Rows {}
impl OpaqueKind for Rows {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("DraftRow");
    const LENGTH: OpaqueLength = OpaqueLength::Bytes;
}
impl SealedAtRest for Rows {}

#[test]
fn debug_prints_the_kind_and_the_length_in_its_unit() {
    let text = "h\u{e9}llo";
    assert_eq!(
        format!("{:?}", Opaque::<Candidates>::new(text)),
        "IceCandidate(6 bytes)"
    );
    assert_eq!(
        format!("{:?}", Opaque::<Values>::new(text)),
        "StoredMarkValue(5 chars)"
    );
}

/// The serde form is the bare string, in a binary frame and in JSON, so
/// the bytes of the hand-written type stay.
#[test]
fn a_wire_text_round_trips_as_the_bare_string() {
    let text = "candidate:1 1 udp";
    let opaque = Opaque::<Candidates>::new(text);
    let frame = postcard::to_allocvec(&opaque).unwrap();
    assert_eq!(frame, postcard::to_allocvec(&text.to_owned()).unwrap());
    assert_eq!(
        postcard::from_bytes::<Opaque<Candidates>>(&frame).unwrap(),
        opaque
    );
    let json = serde_json::to_string(&opaque).unwrap();
    assert_eq!(json, "\"candidate:1 1 udp\"");
    assert_eq!(
        serde_json::from_str::<Opaque<Candidates>>(&json).unwrap(),
        opaque
    );
}

#[test]
fn a_sealed_text_comes_back_from_its_bytes_and_refuses_other_bytes() {
    let row = Opaque::<Rows>::new("{\"text\":\"hi\"}");
    let bytes = row.as_str().as_bytes().to_vec();
    assert_eq!(Opaque::<Rows>::from_bytes(bytes), Some(row.clone()));
    assert_eq!(Opaque::<Rows>::from_bytes(vec![0xff, 0xfe]), None);
    let plaintext = row.into_plaintext();
    plaintext.with_plaintext(|bytes| assert_eq!(bytes, b"{\"text\":\"hi\"}"));
}

/// Two equal texts hash alike, so an opaque text keys a map, and a
/// marker that implements no `Hash` still gets it.
#[test]
fn an_opaque_text_keys_a_map_by_its_text() {
    let mut seen = std::collections::HashMap::new();
    seen.insert(Opaque::<Candidates>::new("candidate:1"), 1);
    seen.insert(Opaque::<Candidates>::new("candidate:2"), 2);
    assert_eq!(
        seen.get(&Opaque::<Candidates>::new("candidate:1")),
        Some(&1)
    );
    assert_eq!(seen.get(&Opaque::<Candidates>::new("candidate:3")), None);
    assert_eq!(
        seen.insert(Opaque::<Candidates>::new("candidate:2"), 4),
        Some(2)
    );
}

#[test]
fn the_default_is_the_empty_text() {
    assert_eq!(Opaque::<Values>::default().as_str(), "");
}
