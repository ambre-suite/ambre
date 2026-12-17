use super::*;

fn read_str(svg: &str) -> SvgTree {
    read(&Payload::new(svg.as_bytes().to_vec())).expect("the drawing reads")
}

#[test]
fn text_lands_between_the_shapes_the_source_puts_it_between() {
    let tree = read_str(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
            <rect width="1" height="1"/><text x="2" y="3">hi</text><rect width="2" height="2"/>
        </svg>"#,
    );
    let root = tree.get(SvgTree::ROOT).expect("a root group");
    let kinds: Vec<&str> = root
        .children
        .iter()
        .filter_map(|c| tree.get(*c))
        .map(|n| match &n.kind {
            SvgKind::Group(_) => "group",
            SvgKind::Path(_) => "path",
            SvgKind::Image(_) => "image",
            SvgKind::Text(_) => "text",
        })
        .collect();
    assert_eq!(kinds, ["path", "text", "path"]);
    assert_eq!(tree.source, SvgSource::Read);
}

#[test]
fn a_text_reads_its_baseline_its_size_and_its_trimmed_body() {
    let tree = read_str(
        r#"<svg xmlns="http://www.w3.org/2000/svg"><text x="4" y="5" font-size="12px"> a <tspan>b</tspan> </text></svg>"#,
    );
    let text = tree
        .get(SvgTree::ROOT)
        .and_then(|root| root.children.first())
        .and_then(|c| tree.get(*c))
        .map(|n| n.kind.clone());
    let Some(SvgKind::Text(text)) = text else {
        panic!("a text node: {text:?}");
    };
    assert_eq!(
        (text.body.as_str(), text.x, text.y, text.size),
        ("a b", 4.0, 5.0, 12.0)
    );
}

#[test]
fn bytes_that_are_no_svg_are_refused() {
    assert!(read(&Payload::new(b"not svg".to_vec())).is_err());
}

/// Read `svg` and answer the refusal, if any.
fn refusal_of(svg: &str) -> Option<ambre_core::FileRefusal> {
    read(&Payload::new(svg.as_bytes().to_vec())).err()
}

/// `INTEROP-027`: a file whose entities would expand to some 20 MB of text
/// is refused before the parser expands them.
#[test]
fn an_entity_bomb_is_refused_before_it_expands() {
    let value = "x".repeat(4_096);
    let body = "&e;".repeat(5_000);
    let svg = format!(
        r#"<?xml version="1.0"?><!DOCTYPE svg [<!ENTITY e "{value}">]>
        <svg xmlns="http://www.w3.org/2000/svg"><text x="0" y="0">{body}</text></svg>"#
    );
    assert_eq!(refusal_of(&svg), Some(ambre_core::FileRefusal::PastBound));
}

/// `INTEROP-027`: eight levels of five `<use>` copies would build some
/// 390 000 nodes, and the file is refused before usvg copies one.
#[test]
fn a_use_fan_out_past_the_node_bound_is_refused() {
    let mut defs = String::from(r#"<g id="g0"><rect width="1" height="1"/></g>"#);
    for level in 1..=8 {
        defs.push_str(&format!(r#"<g id="g{level}">"#));
        for _ in 0..5 {
            defs.push_str(&format!(r##"<use href="#g{}"/>"##, level - 1));
        }
        defs.push_str("</g>");
    }
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg"><defs>{defs}</defs><use href="#g8"/></svg>"##
    );
    assert_eq!(refusal_of(&svg), Some(ambre_core::FileRefusal::PastBound));
}

/// `INTEROP-027`: one picture of 1 MiB copied seventy times passes the
/// budget of the pictures of a file, and the file is refused whole.
#[test]
fn pictures_past_the_budget_of_a_file_are_refused() {
    // A PNG header of 16 by 16 pixels, then 1 MiB of zero bytes.
    let picture = format!(
        "iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAYAAAAf8/9h{}",
        "A".repeat((1 << 20) / 3 * 4)
    );
    let uses = r##"<use href="#p"/>"##.repeat(70);
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg"><defs><image id="p" width="16" height="16" href="data:image/png;base64,{picture}"/></defs>{uses}</svg>"##
    );
    assert_eq!(refusal_of(&svg), Some(ambre_core::FileRefusal::PastBound));
    // The same picture drawn once reads.
    let once = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg"><image width="16" height="16" href="data:image/png;base64,{picture}"/></svg>"##
    );
    assert_eq!(refusal_of(&once), None);
}

/// A file that declares a few short entities, as an editor's export does,
/// reads with its text.
#[test]
fn a_file_with_a_short_dtd_reads_with_its_text() {
    let tree = read_str(
        r#"<?xml version="1.0"?><!DOCTYPE svg [<!ENTITY ns_svg "http://www.w3.org/2000/svg">]>
        <svg xmlns="&ns_svg;"><text x="1" y="2">hello</text></svg>"#,
    );
    assert_eq!(tree.source, SvgSource::Read);
    let text = tree
        .get(SvgTree::ROOT)
        .and_then(|root| root.children.first())
        .and_then(|c| tree.get(*c))
        .map(|n| n.kind.clone());
    assert!(matches!(text, Some(SvgKind::Text(t)) if t.body == "hello"));
}

/// `INTEROP-027`: `bytes` compressed as an SVGZ body.
fn gzipped(bytes: &[u8]) -> Vec<u8> {
    use std::io::Write as _;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    encoder.write_all(bytes).expect("a write");
    encoder.finish().expect("a body")
}

/// `INTEROP-027`: an SVGZ body reads as its SVG, and one that inflates past
/// its bound is refused before it fills the module.
#[test]
fn an_svgz_body_reads_and_one_past_its_bound_is_refused() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><text x="1" y="2">zipped</text></svg>"#;
    let tree = read(&Payload::new(gzipped(svg.as_bytes()))).expect("the drawing reads");
    let text = tree
        .get(SvgTree::ROOT)
        .and_then(|root| root.children.first())
        .and_then(|c| tree.get(*c))
        .map(|n| n.kind.clone());
    assert!(matches!(text, Some(SvgKind::Text(t)) if t.body == "zipped"));

    let mut bomb = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg"><!--"#);
    bomb.push_str(&" ".repeat(17 << 20));
    bomb.push_str("--></svg>");
    assert_eq!(
        read(&Payload::new(gzipped(bomb.as_bytes()))).err(),
        Some(ambre_core::FileRefusal::PastBound)
    );
}

/// `INTEROP-027`: a path draws a marker of fifty shapes at each of its five
/// thousand vertices, and is refused. The same path with no marker reads.
#[test]
fn a_marker_copied_past_the_node_bound_is_refused() {
    let shapes = r#"<rect width="1" height="1"/>"#.repeat(50);
    let points: String = (0..5_000).map(|i| format!(" L{i} {i}")).collect();
    let file = |marker: &str| {
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg"><defs><marker id="m">{shapes}</marker></defs><path {marker} d="M0 0{points}" stroke="black"/></svg>"##
        )
    };
    assert_eq!(
        refusal_of(&file(r##"marker-mid="url(#m)""##)),
        Some(ambre_core::FileRefusal::PastBound)
    );
    assert_eq!(
        refusal_of(&file(r##"style="marker-mid: url(#m)""##)),
        Some(ambre_core::FileRefusal::PastBound)
    );
    assert_eq!(refusal_of(&file("")), None);
}
