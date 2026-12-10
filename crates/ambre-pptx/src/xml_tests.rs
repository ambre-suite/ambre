use super::*;

#[test]
fn a_character_xml_cannot_hold_is_left_out() {
    assert_eq!(xml_chars("a\u{1}b\rc\u{FFFE}d\te"), "abcd\te");
    assert!(matches!(xml_chars("plain"), Cow::Borrowed("plain")));
}

#[test]
fn a_text_with_markup_characters_writes_a_part_that_parses() {
    let mut x = Xml::part();
    x.open("a", &[("name", "\"<&>\u{2}")]);
    x.text("<b> & \u{7}");
    x.close("a");
    let bytes = x.finish().expect("writes");
    let text = String::from_utf8(bytes).expect("UTF-8");
    let doc = crate::read_back::Document::parse(&text).expect("parses");
    assert_eq!(doc.root_element().attribute("name"), Some("\"<&>"));
    assert_eq!(doc.root_element().text(), Some("<b> & "));
}
