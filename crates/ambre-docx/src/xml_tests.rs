use super::*;

fn parse_bytes(bytes: &[u8]) -> Result<Element, XmlError> {
    parse(&Payload::new(bytes.to_vec()))
}

#[test]
fn a_prefix_reads_as_its_namespace() {
    let part = br#"<x:document xmlns:x="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><x:body x:val="1"/></x:document>"#;
    let root = parse_bytes(part).expect("reads");
    assert!(root.is(Ns::W, "document"));
    let body = root.child(Ns::W, "body").expect("body");
    assert_eq!(body.w_attr("val"), Some("1"));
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
fn entities_and_references_join_the_text() {
    let root = parse_bytes(b"<t>a &amp; b &#x263A;&lt;</t>").expect("reads");
    assert_eq!(root.text(), "a & b \u{263A}<");
}

#[test]
fn whitespace_is_content_inside_a_run_text_alone() {
    let root = parse_bytes(b"<p> <t> </t> </p>").expect("reads");
    assert_eq!(root.children.len(), 1);
    assert_eq!(root.text(), " ");
}

#[test]
fn the_writer_escapes_and_drops_what_xml_cannot_carry() {
    let mut writer = XmlWriter::new();
    writer.leaf("t", &[("v", "\"<&\t")], "a\u{1}<b>&");
    let bytes = writer.finish();
    let root = parse(&bytes).expect("reads back");
    assert_eq!(root.text(), "a<b>&");
    assert_eq!(root.attr(Ns::None, "v"), Some("\"<&\t"));
}
