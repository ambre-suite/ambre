use super::*;

#[test]
fn wire_transparent_over_inner_uuid() {
    // A typed id must serialize exactly like its inner Uuid (wire compat).
    let uuid = Uuid::new();
    let id = Id::<Document>::from_uuid(uuid);
    assert_eq!(
        serde_json::to_string(&id).unwrap(),
        serde_json::to_string(&uuid).unwrap(),
    );
    assert_eq!(
        postcard::to_allocvec(&id).unwrap(),
        postcard::to_allocvec(&uuid).unwrap(),
    );
}

#[test]
fn roundtrip() {
    let id = Id::<Document>::mint();
    let bytes = serde_json::to_vec(&id).unwrap();
    let back: Id<Document> = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(id, back);
    let frame = postcard::to_allocvec(&id).unwrap();
    assert_eq!(postcard::from_bytes::<Id<Document>>(&frame).unwrap(), id);
}

/// A minted text identifier travels as its plain string, both ways.
#[test]
fn a_minted_id_travels_as_its_text() {
    let id = Id::<Element>::mint_from(PeerId::new(0xab), IdCounter::new(7));
    assert_eq!(id.as_str(), "00000000000000ab_00000007");
    let json = serde_json::to_string(&id).unwrap();
    assert_eq!(json, "\"00000000000000ab_00000007\"");
    assert_eq!(serde_json::from_str::<Id<Element>>(&json).unwrap(), id);
    let frame = postcard::to_allocvec(&id).unwrap();
    assert_eq!(frame, postcard::to_allocvec(id.as_str()).unwrap());
    assert_eq!(postcard::from_bytes::<Id<Element>>(&frame).unwrap(), id);
}

/// A map keyed by a text identifier finds an entry by the bare text.
#[test]
fn a_text_id_keys_a_map_by_its_bare_text() {
    let mut names = std::collections::HashMap::new();
    names.insert(Id::<Sheet>::from_text("s0".to_owned()), 1);
    assert_eq!(names.get("s0"), Some(&1));
    let mut sorted = std::collections::BTreeMap::new();
    sorted.insert(Id::<Sheet>::from_text("b".to_owned()), 2);
    sorted.insert(Id::<Sheet>::from_text("a".to_owned()), 1);
    assert_eq!(sorted.get("a"), Some(&1));
    assert_eq!(
        format!("{:?}", Id::<CondFormat>::from_text("c".to_owned())),
        "CondFormatId(\"c\")"
    );
}

/// A frame becomes the element it is, with the same text.
#[test]
fn a_frame_is_the_element_of_the_same_text() {
    let frame = Id::<Frame>::from_text("f".to_owned());
    let element: Id<Element> = frame.into();
    assert_eq!(element, Id::<Element>::from_text("f".to_owned()));
}

/// A document-scoped entity names its document by the same bytes.
#[test]
fn a_document_scoped_id_is_its_document() {
    let doc = Id::<Document>::from_bytes([0x3c; 16]);
    let space = Id::<Space>::from_document(doc);
    assert_eq!(space.document_id(), doc);
    assert_eq!(Id::<Segment>::from_document(doc).as_bytes(), doc.as_bytes());
}

/// Holds `SYNC-026`: the parent of a document never snapshotted is the
/// document's own bytes. A peer derives it from the id alone, so the
/// derivation is pinned: changing it would strand every peer's first deltas.
#[test]
fn every_client_derives_the_same_genesis_parent() {
    let bytes = [0x5a; 16];
    let doc = Id::<Document>::from_bytes(bytes);
    assert_eq!(
        Id::<Snapshot>::genesis(doc),
        Id::<Snapshot>::from_bytes(bytes)
    );
    // A second client, holding the id only through its text, agrees.
    let parsed = Id::<Document>::parse_str(&doc.to_string()).unwrap();
    assert_eq!(
        Id::<Snapshot>::genesis(parsed),
        Id::<Snapshot>::genesis(doc)
    );
    assert_ne!(
        Id::<Snapshot>::genesis(Id::<Document>::from_bytes([0x5b; 16])),
        Id::<Snapshot>::genesis(doc)
    );
}

#[test]
fn debug_carries_type_name() {
    let id = Id::<User>::from_bytes([0; 16]);
    assert_eq!(
        format!("{id:?}"),
        "UserId(00000000-0000-0000-0000-000000000000)"
    );
    let element = Id::<Element>::from_text("e1".to_owned());
    assert_eq!(format!("{element:?}"), "ElementId(\"e1\")");
}
