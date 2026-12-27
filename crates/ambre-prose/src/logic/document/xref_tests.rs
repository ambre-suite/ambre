use super::*;

#[test]
fn a_label_holding_any_character_reads_back_whole() {
    let target = CrossRefTarget::Block(block_id(TreeID::new(7, 42)));
    for label in ["see: 1:2", "a|b,c", "", "\u{e9}t\u{e9} \u{1f600}"] {
        let kind = CrossRefKind::CustomText(label.to_owned());
        assert_eq!(decode(encode(target, &kind).as_str()), Some((target, kind)));
    }
    for kind in [
        CrossRefKind::PageNumber,
        CrossRefKind::Number,
        CrossRefKind::Words,
    ] {
        assert_eq!(decode(encode(target, &kind).as_str()), Some((target, kind)));
    }
}

#[test]
fn a_value_is_a_length_prefixed_record_and_never_a_joined_string() {
    let target = CrossRefTarget::Block(block_id(TreeID::new(1, 2)));
    let value = encode(target, &CrossRefKind::CustomText(":".to_owned()));
    assert!(value.as_str().bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert!(
        !value.as_str().contains(':'),
        "no separator reaches the stored value"
    );
    assert_eq!(decode("zz"), None);
    // The kind is the record's last byte: a code no kind holds is not read.
    let page = encode(target, &CrossRefKind::PageNumber);
    let head = page
        .as_str()
        .strip_suffix("00")
        .expect("a page number ends in its code");
    assert_eq!(
        decode(&format!("{head}00")),
        Some((target, CrossRefKind::PageNumber))
    );
    assert_eq!(decode(&format!("{head}04")), None);
    assert_eq!(decode("1:2"), None);
}

/// `PROSE-FEAT-513`: a reference to a note names it by its identity, apart
/// from every value that names a block.
#[test]
fn a_note_is_named_apart_from_every_block() {
    let note = CrossRefTarget::Note(ambre_core::Id::from_bytes([0xab; 16]));
    for kind in [
        CrossRefKind::Number,
        CrossRefKind::PageNumber,
        CrossRefKind::CustomText("n: 1".to_owned()),
    ] {
        let value = encode(note, &kind);
        assert_eq!(decode(value.as_str()), Some((note, kind)));
        let bare = value.as_str().trim_start_matches('n');
        assert_ne!(decode(bare).map(|(target, _)| target), Some(note));
    }
    assert_eq!(decode("n"), None);
    assert_eq!(decode("nzz"), None);
}
