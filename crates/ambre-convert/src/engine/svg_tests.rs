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
    let text = tree
        .get(SvgTree::ROOT)
        .and_then(|root| root.children.first())
        .and_then(|c| tree.get(*c))
        .map(|n| n.kind.clone());
    assert!(matches!(text, Some(SvgKind::Text(t)) if t.body == "hello"));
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

/// Distinct pictures at the edge bound spend the decode budget
/// of one file, and the file is refused whole. Four of them still read.
#[test]
fn pictures_past_the_decode_budget_are_refused() {
    let file = |count: u8| {
        let images: String = (0..count)
            .map(|mark| {
                let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
                png.extend([0, 0, 0x20, 0, 0, 0, 0x20, 0, 8, 6, 0, 0, 0, mark]);
                let data = base64_of(&png);
                format!(r#"<image width="16" height="16" href="data:image/png;base64,{data}"/>"#)
            })
            .collect();
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg">{images}</svg>"#)
    };
    assert_eq!(refusal_of(&file(4)), None);
    assert_eq!(
        refusal_of(&file(5)),
        Some(ambre_core::FileRefusal::PastBound)
    );
}

/// A PNG a drawing embeds keeps its file, and its thumbnail comes with it at
/// the size the board stores.
#[test]
fn an_embedded_png_answers_its_file_and_its_thumbnail() {
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(512, 128, image::Rgba([9, 8, 7, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a picture");
    let tree = read_str(&format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg"><image width="16" height="4" href="data:image/png;base64,{}"/></svg>"#,
        base64_of(&png)
    ));
    // The picture sits under the groups that place it, one child each.
    let mut node = tree.get(SvgTree::ROOT);
    let stored = loop {
        match node.map(|n| (&n.kind, n.children.first())) {
            Some((SvgKind::Image(SvgImage { picture, .. }), _)) => break picture,
            Some((_, Some(child))) => node = tree.get(*child),
            _ => panic!("the drawing holds no picture"),
        }
    };
    let SvgPicture::Stored(stored) = stored else {
        panic!("a stored picture: {stored:?}");
    };
    assert_eq!(stored.data.as_bytes(), png);
    assert_eq!(stored.size, Size::new(Px::new(512), Px::new(128)));
    assert_eq!(stored.thumb.size, Size::new(Px::new(256), Px::new(64)));
    assert_eq!(&stored.thumb.rgba.as_bytes()[..4], &[9, 8, 7, 255]);
}

/// `bytes` in base64, as a data address carries them.
fn base64_of(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes
        .chunks(3)
        .flat_map(|chunk| {
            let at = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
            let word = at(0) << 16 | at(1) << 8 | at(2);
            (0..4).map(move |i| {
                if i > chunk.len() {
                    '='
                } else {
                    char::from(LETTERS[(word >> (18 - 6 * i) & 63) as usize])
                }
            })
        })
        .collect()
}
