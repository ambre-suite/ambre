use super::*;

#[test]
fn an_escaped_carriage_return_decodes_and_a_literal_escape_round_trips() {
    assert_eq!(decode_ooxml_escapes("a_x000D_b"), "a\rb");
    assert_eq!(decode_ooxml_escapes("a_x00"), "a_x00");
    for text in ["a\rb", "_x0041_", "plain & <tag>", "x_y", "_x00D_"] {
        assert_eq!(
            decode_ooxml_escapes(&quick_xml_unescape(&escape(text))),
            text
        );
    }
}

fn quick_xml_unescape(text: &str) -> String {
    quick_xml::escape::unescape(text)
        .map(Cow::into_owned)
        .unwrap_or_default()
}

#[test]
fn a_tree_reads_prefixed_names_by_their_local_part() {
    let tree = parse_tree(b"<x:a xmlns:x='u' x:k='v &amp; w'><x:b>t</x:b><c/></x:a>");
    let Ok(tree) = tree else {
        panic!("the part reads");
    };
    assert_eq!(tree.name(), "a");
    assert_eq!(tree.attr("k"), Some("v & w"));
    assert!(tree.child("b").is_some());
    assert!(tree.child("c").is_some());
}

#[test]
fn a_part_nested_too_deep_is_refused() {
    let deep = "<a>".repeat(100) + &"</a>".repeat(100);
    assert!(parse_tree(deep.as_bytes()).is_err());
}

/// `W72`: a part of empty elements past the node bound of a tree is
/// refused, though it reads under the bound of a part.
#[test]
fn a_part_past_the_node_bound_is_refused() {
    let past = usize::try_from(ambre_opc::MAX_TREE_NODES.get()).expect("fits");
    let wide = format!("<a>{}</a>", "<b/>".repeat(past));
    assert!(parse_tree(wide.as_bytes()).is_err());
    let under = format!("<a>{}</a>", "<b/>".repeat(past - 1));
    assert!(parse_tree(under.as_bytes()).is_ok());
}

/// `W307`: a part that declares a document type is refused, as the four
/// other codecs refuse it.
#[test]
fn a_part_that_declares_a_document_type_is_refused() {
    let part = b"<?xml version='1.0'?><!DOCTYPE a [<!ENTITY e 'x'>]><a/>";
    assert_eq!(parse_tree(part).err(), Some(document_type()));
}
