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
