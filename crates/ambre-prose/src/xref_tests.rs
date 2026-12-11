use super::*;

#[test]
fn a_label_holding_any_character_reads_back_whole() {
    let target = TreeID::new(7, 42);
    for label in ["see: 1:2", "a|b,c", "", "\u{e9}t\u{e9} \u{1f600}"] {
        let kind = CrossRefKind::CustomText(label.to_owned());
        assert_eq!(decode(encode(target, &kind).as_str()), Some((target, kind)));
    }
    for kind in [CrossRefKind::PageNumber, CrossRefKind::HeadingNumber] {
        assert_eq!(decode(encode(target, &kind).as_str()), Some((target, kind)));
    }
}

#[test]
fn a_value_is_a_length_prefixed_record_and_never_a_joined_string() {
    let target = TreeID::new(1, 2);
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
    assert_eq!(decode(&format!("{head}03")), None);
    assert_eq!(decode("1:2"), None);
}
