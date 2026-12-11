use super::*;

#[test]
fn a_formatting_mark_swallows_an_insertion_at_its_edge() {
    for key in [
        "b", "i", "u", "s", "sup", "sub", "c", "fg", "bg", "fs", "ff",
    ] {
        assert_eq!(expand_type_for(&key.into()), ExpandType::After, "{key}");
    }
}

#[test]
fn an_anchor_mark_never_swallows_an_insertion() {
    for root in ANCHOR_KEYS {
        assert_eq!(expand_type_for(&root.key()), ExpandType::None, "{root:?}");
    }
}

#[test]
fn a_header_field_is_read_under_its_own_root() {
    for key in ["f:pn", "f:pc", "f:dt", "f:ti"] {
        assert_eq!(expand_type_for(&key.into()), ExpandType::None, "{key}");
        assert!(is_registered(&key.into()), "{key}");
    }
}

#[test]
fn an_unknown_key_answers_the_default_and_never_panics() {
    assert_eq!(
        expand_type_for(&"a-key-no-build-knows".into()),
        ExpandType::After
    );
    assert_eq!(expand_type_for(&"".into()), ExpandType::After);
    assert_eq!(expand_type_for(&":".into()), ExpandType::After);
    assert!(!is_registered(&"a-key-no-build-knows".into()));
}

#[test]
fn two_peers_spell_one_size_the_same_way() {
    assert_eq!(
        canonical_value(&"fs".into(), "11.0")
            .as_ref()
            .map(MarkValue::as_str),
        Some("11")
    );
    assert_eq!(
        canonical_value(&"fs".into(), "11")
            .as_ref()
            .map(MarkValue::as_str),
        Some("11")
    );
    assert_eq!(
        canonical_value(&"fs".into(), "11.50")
            .as_ref()
            .map(MarkValue::as_str),
        Some("11.5")
    );
    let half = ambre_core::FontSize::new(0.5).expect("a finite size");
    assert_eq!(canonical_number(half), "0.5");
    assert_eq!(canonical_value(&"fs".into(), "NaN"), None);
    assert_eq!(canonical_value(&"fs".into(), "inf"), None);
}

#[test]
fn a_value_that_is_not_a_number_is_its_own_canonical_form() {
    assert_eq!(
        canonical_value(&"a".into(), "https://example.org/a")
            .as_ref()
            .map(MarkValue::as_str),
        Some("https://example.org/a")
    );
    assert_eq!(
        canonical_value(&"fg".into(), "#ff8800")
            .as_ref()
            .map(MarkValue::as_str),
        Some("#ff8800")
    );
}

/// A value under a key the registry spells as text reaches the document as
/// the user wrote it. Each of these reads as a number to the float parser,
/// and re-spelling it would name another anchor or another font.
#[test]
fn a_textual_value_that_reads_as_a_number_is_left_alone() {
    assert_eq!(
        canonical_value(&"ref".into(), "1.10")
            .as_ref()
            .map(MarkValue::as_str),
        Some("1.10")
    );
    assert_eq!(
        canonical_value(&"fn".into(), "007")
            .as_ref()
            .map(MarkValue::as_str),
        Some("007")
    );
    assert_eq!(
        canonical_value(&"cm".into(), "1e5")
            .as_ref()
            .map(MarkValue::as_str),
        Some("1e5")
    );
    assert_eq!(
        canonical_value(&"ff".into(), "inf")
            .as_ref()
            .map(MarkValue::as_str),
        Some("inf")
    );
    assert_eq!(
        canonical_value(&"f:pn".into(), "NaN")
            .as_ref()
            .map(MarkValue::as_str),
        Some("NaN")
    );
}

/// The numeric key is the one that refuses. A size with no finite value
/// has no canonical spelling. The command is refused, rather than the
/// document left holding a marker no reader can use.
#[test]
fn a_size_that_is_not_a_finite_number_has_no_canonical_spelling() {
    assert_eq!(canonical_value(&"fs".into(), "inf"), None);
    assert_eq!(canonical_value(&"fs".into(), "eleven"), None);
}
