use super::*;

fn parse_bytes(bytes: &[u8]) -> Result<Element, XmlError> {
    parse(&Payload::new(bytes.to_vec()))
}

#[test]
fn a_prefix_reads_as_its_namespace() {
    let part = br#"<o:a xmlns:o="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><o:p o:style-name="x"/></o:a>"#;
    let root = parse_bytes(part).expect("reads");
    assert!(root.is(Ns::Text, "a"));
    let p = root.child(Ns::Text, "p").expect("p");
    assert_eq!(p.attr(Ns::Text, "style-name"), Some("x"));
}

#[test]
fn a_document_type_is_refused() {
    let part =
        br#"<?xml version="1.0"?><!DOCTYPE x [<!ENTITY e SYSTEM "file:///etc/passwd">]><x>&e;</x>"#;
    assert_eq!(parse_bytes(part), Err(XmlError::DocumentType));
}

#[test]
fn an_undeclared_entity_is_refused() {
    assert_eq!(parse_bytes(b"<x>&e;</x>"), Err(XmlError::Malformed));
}

#[test]
fn a_deep_nesting_is_refused_without_recursion() {
    let depth = 100_000;
    let part = format!("{}{}", "<a>".repeat(depth), "</a>".repeat(depth));
    assert_eq!(parse_bytes(part.as_bytes()), Err(XmlError::TooDeep));
}

/// `W72`: a part of empty elements under the part bound, past the node
/// bound, is refused before its tree holds them all.
#[test]
fn a_part_past_the_node_bound_is_refused() {
    let past = usize::try_from(ambre_opc::MAX_TREE_NODES.get()).expect("fits");
    let part = format!("<r>{}</r>", "<a/>".repeat(past));
    assert_eq!(parse_bytes(part.as_bytes()), Err(XmlError::TooLarge));
}

/// `W72`: short attributes meet the attribute bound by their records.
#[test]
fn a_part_past_the_attribute_bound_is_refused() {
    let records = ambre_opc::MAX_ATTR_BYTES.get() / ambre_opc::tree::ATTR_RECORD.get();
    let elements = usize::try_from(records / 8).expect("fits") + 1;
    let part = format!(
        "<r>{}</r>",
        "<a b='' c='' d='' e='' f='' g='' h='' i=''/>".repeat(elements)
    );
    assert_eq!(parse_bytes(part.as_bytes()), Err(XmlError::TooLarge));
}

#[test]
fn white_space_is_kept_under_the_text_namespace_alone() {
    let part = br#"<x><t:p xmlns:t="urn:oasis:names:tc:opendocument:xmlns:text:1.0"> </t:p> </x>"#;
    let root = parse_bytes(part).expect("reads");
    assert_eq!(root.children.len(), 1);
    assert_eq!(root.text(), " ");
}

#[test]
fn the_writer_escapes_and_drops_what_xml_cannot_carry() {
    let mut writer = XmlWriter::new();
    writer.leaf("t", &[("v", "\"<&\t")], "a\u{1}<b>&");
    let root = parse(&writer.finish()).expect("reads back");
    assert_eq!(root.text(), "a<b>&");
    assert_eq!(root.attr(Ns::None, "v"), Some("\"<&\t"));
}
