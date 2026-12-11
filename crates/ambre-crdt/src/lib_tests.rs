use super::{FieldValues, Fields};
use loro::{LoroDoc, LoroValue};

ambre_core::crdt_names! {
    /// Two keys of a test schema, one spelled apart from its variant name.
    enum Key: FieldKey {
        Width = "w",
        Title = "title",
    }
}

/// The handle writes under the stored spelling, so a document that a
/// bare string wrote reads the same through it.
#[test]
fn a_key_reaches_loro_as_its_stored_spelling() {
    let doc = LoroDoc::new();
    let fields = Fields::<Key>::new(doc.get_map("board"));
    assert!(fields.insert(Key::Width, 3_i64).is_ok());
    assert_eq!(
        doc.get_map("board")
            .get("w")
            .and_then(|v| v.into_value().ok()),
        Some(LoroValue::I64(3))
    );
    assert!(fields.contains(Key::Width));
    assert!(!fields.contains(Key::Title));
    assert!(fields.delete(Key::Width).is_ok());
    assert_eq!(fields.value(Key::Width), None);
}

/// The deep value of a map reads through the same keys as the live map.
#[test]
fn a_deep_value_reads_through_the_schema_keys() {
    let doc = LoroDoc::new();
    assert!(doc.get_map("board").insert("title", "plan").is_ok());
    let LoroValue::Map(deep) = doc.get_map("board").get_deep_value() else {
        panic!("a map reads as a map");
    };
    let values = FieldValues::<Key>::new(&deep);
    assert_eq!(values.get(Key::Title), Some(&LoroValue::from("plan")));
    assert_eq!(values.get(Key::Width), None);
}
