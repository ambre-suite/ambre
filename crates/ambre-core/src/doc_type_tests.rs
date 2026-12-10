use super::*;

#[test]
fn test_discriminants() {
    assert_eq!(DocType::Prose as u8, 0);
    assert_eq!(DocType::Trame as u8, 1);
    assert_eq!(DocType::Toile as u8, 2);
    assert_eq!(DocType::Murmure as u8, 3);
}

#[test]
fn test_from_u8() {
    assert_eq!(DocType::from_u8(0), Some(DocType::Prose));
    assert_eq!(DocType::from_u8(1), Some(DocType::Trame));
    assert_eq!(DocType::from_u8(2), Some(DocType::Toile));
    assert_eq!(DocType::from_u8(3), Some(DocType::Murmure));
    assert_eq!(DocType::from_u8(4), Some(DocType::Settings));
    assert_eq!(DocType::from_u8(5), None);
    assert_eq!(DocType::from_u8(255), None);
}

#[test]
fn test_as_u8() {
    assert_eq!(DocType::Prose.as_u8(), 0);
    assert_eq!(DocType::Trame.as_u8(), 1);
    assert_eq!(DocType::Toile.as_u8(), 2);
    assert_eq!(DocType::Murmure.as_u8(), 3);
}

#[test]
fn test_name() {
    assert_eq!(DocType::Prose.name(), "Prose");
    assert_eq!(DocType::Trame.name(), "Trame");
    assert_eq!(DocType::Toile.name(), "Toile");
    assert_eq!(DocType::Murmure.name(), "Murmure");
}

#[test]
fn test_creatable_matches_logic_support() {
    // The picker offers exactly the launcher-creatable types, in order.
    // Murmure is excluded until its Logic state exists.
    assert_eq!(
        DocType::creatable(),
        &[DocType::Trame, DocType::Toile, DocType::Prose]
    );
    assert!(!DocType::creatable().contains(&DocType::Murmure));
}

/// Every document type reads back from its word, and only from it.
#[test]
fn each_type_reads_back_from_its_word_only() {
    for doc_type in [
        DocType::Prose,
        DocType::Trame,
        DocType::Toile,
        DocType::Murmure,
        DocType::Settings,
    ] {
        assert_eq!(doc_type.as_str().parse(), Ok(doc_type));
        assert!(doc_type.name().parse::<DocType>().is_err());
    }
    assert_eq!(
        DocType::try_from("spreadsheet".to_string()),
        Err(DocTypeError::InvalidString("spreadsheet".to_string()))
    );
}

#[test]
fn test_serde() {
    let dt = DocType::Trame;
    let serialized = serde_json::to_string(&dt).unwrap();
    let deserialized: DocType = serde_json::from_str(&serialized).unwrap();
    assert_eq!(dt, deserialized);
}
