use super::*;
use crate::logic::document::values::{ElementStyle, FlowShape};
use crate::message::FontSizeChoice;
use ambre_core::{Px, StoredBoard};

fn rect_el() -> ExportElement {
    let mut el = ExportElement::new(
        ElementKind::Shape(ShapeKind::Rect),
        Rect::new(10.0, 20.0, 110.0, 70.0),
    );
    el.style = ElementStyle {
        fill: Some(Rgba::from_bits(0x3366_CCFF)),
        stroke: Some(Rgba::from_bits(0x0000_00FF)),
        stroke_w: Px::<StoredBoard>::new(2.0),
        ..ElementStyle::default()
    };
    el
}

/// `TOILE-289`: the debug forms of an export element and of an export print
/// sizes, none of the body, the outline or the document.
#[test]
fn an_export_debug_form_prints_no_content() {
    let mut el = ExportElement::new(ElementKind::Text, Rect::new(0.0, 0.0, 50.0, 20.0));
    el.text = Some("acquire rival".into());
    el.path = Some(kurbo::BezPath::from_svg("M 13 17 L 2468.25 31").expect("a path"));
    let element = format!("{el:?}");
    assert!(!element.contains("rival"), "{element}");
    assert!(!element.contains("2468"), "{element}");
    assert!(
        element.contains("text: Some(Body { text: 13 chars"),
        "{element}"
    );
    assert!(element.contains("path: Some(2 path elements)"), "{element}");
    let export = export_svg(&[el]);
    let form = format!("{export:?}");
    assert!(!form.contains("rival") && !form.contains("<svg"), "{form}");
    let size = format!("document: {} bytes", export.document.len());
    assert!(form.contains(&size), "{form}");
}

#[test]
fn export_is_deterministic() {
    let els = vec![rect_el()];
    assert_eq!(export_svg(&els), export_svg(&els));
}

#[test]
fn rect_serializes_with_fixed_attrs() {
    let svg = export_svg(&[rect_el()]).document;
    assert!(svg.contains("<rect x=\"10\" y=\"20\" width=\"100\" height=\"50\""));
    assert!(svg.contains("fill=\"#3366cc\""));
    assert!(svg.contains("stroke=\"#000000\""));
    assert!(svg.contains("stroke-width=\"2\""));
}

#[test]
fn text_body_is_escaped() {
    let mut el = ExportElement::new(ElementKind::Text, Rect::new(0.0, 0.0, 50.0, 20.0));
    el.text = Some("a < b & c".into());
    let svg = export_svg(&[el]).document;
    assert!(svg.contains(">a &lt; b &amp; c</text>"));
}

#[test]
fn float_formatter_trims() {
    assert_eq!(f(10.0), "10");
    assert_eq!(f(10.5), "10.5");
    assert_eq!(f(-0.0), "0");
    assert_eq!(f(1.2345), "1.234");
}

/// `TOILE-IO-025`: a kind no SVG shape expresses is named, never dropped in
/// silence. A file that quietly holds less than the board is a file the
/// user takes away believing it whole.
#[test]
fn a_kind_the_writer_cannot_express_is_reported() {
    let els = vec![
        rect_el(),
        ExportElement::new(ElementKind::Sticky, Rect::new(0.0, 0.0, 10.0, 10.0)),
        ExportElement::new(ElementKind::Group, Rect::new(0.0, 0.0, 10.0, 10.0)),
        ExportElement::new(ElementKind::Drawing, Rect::new(0.0, 0.0, 10.0, 10.0)),
    ];
    let export = export_svg(&els);
    let named: Vec<ToileConstruct> = export
        .report
        .entries()
        .iter()
        .filter(|entry| entry.outcome == Outcome::Dropped)
        .map(|entry| entry.construct)
        .collect();
    assert_eq!(
        named,
        [
            ToileConstruct::StickyNote,
            ToileConstruct::Group,
            ToileConstruct::FreehandStroke
        ],
        "{:?}",
        export.report
    );
    // The rect still left, and nothing it wrote names the skipped kinds.
    assert!(export.document.contains("<rect"));
}

/// `TOILE-IO-026`: an exported element carries its rotation. The board
/// stores an unrotated box and an angle, so a writer that reads only the
/// box exports every element upright.
#[test]
fn a_rotated_element_carries_its_angle() {
    let mut el = rect_el();
    el.rotation = ambre_core::Radians::new(std::f64::consts::FRAC_PI_2);
    let svg = export_svg(&[el]).document;
    assert!(
        svg.contains("transform=\"rotate(90 60 45)\""),
        "the rotation was dropped: {svg}"
    );
    // Unrotated elements write no wrapper at all, so the common board keeps
    // the shape it had.
    assert!(!export_svg(&[rect_el()]).document.contains("rotate("));
}

/// `TOILE-IO-086`: an element left of or above the origin is inside the
/// frame. A board in the positive quadrant still writes `0 0 W H`, so a
/// reader has no origin to normalize away.
#[test]
fn the_frame_holds_an_element_placed_before_the_origin() {
    let mut el = rect_el();
    el.rect = Rect::new(-40.0, -20.0, 60.0, 30.0);
    let svg = export_svg(&[el]).document;
    assert!(
        svg.contains("viewBox=\"-40 -20 100 50\""),
        "the element fell outside the frame: {svg}"
    );
    assert!(
        export_svg(&[rect_el()])
            .document
            .contains("viewBox=\"0 0 110 70\"")
    );
}

/// `TOILE-IO-087`: a picture leaves with its pixels. A content address is
/// Ambre's own name for a blob, and no reader outside it resolves one.
#[test]
fn a_picture_leaves_with_its_pixels() {
    let mut el = ExportElement::new(ElementKind::Image, Rect::new(0.0, 0.0, 8.0, 8.0));
    el.media_hash = Some(
        ambre_core::Validated::<ambre_core::ContentHash>::parse("b2b0ffee".repeat(8))
            .expect("a hash"),
    );
    el.image_png = Some(ambre_core::Payload::<ambre_core::ThumbnailPng>::new(vec![
        0x89, 0x50, 0x4E, 0x47,
    ]));
    let export = export_svg(&[el]);
    assert!(
        export
            .document
            .contains("href=\"data:image/png;base64,iVBORw==\""),
        "the pixels did not leave: {}",
        export.document
    );
    assert!(
        !export.document.contains("b2b0ffee"),
        "the file names an address no reader resolves"
    );
}

/// `TOILE-IO-087`, the other side: a picture whose pixels this thread does
/// not hold writes nothing and is reported, rather than leaving an address.
#[test]
fn a_picture_without_pixels_is_reported() {
    let mut el = ExportElement::new(ElementKind::Image, Rect::new(0.0, 0.0, 8.0, 8.0));
    el.media_hash = Some(
        ambre_core::Validated::<ambre_core::ContentHash>::parse("b2b0ffee".repeat(8))
            .expect("a hash"),
    );
    let export = export_svg(&[el]);
    assert!(!export.document.contains("<image"));
    assert_eq!(
        export
            .report
            .count(ToileConstruct::Picture, Outcome::Dropped)
            .get(),
        1,
        "{:?}",
        export.report
    );
}

/// `TOILE-IO-088`: text carries the size and the ink it was drawn with,
/// instead of coming back in the default of whatever opens the file.
#[test]
fn text_carries_its_size_and_its_ink() {
    let mut el = ExportElement::new(ElementKind::Text, Rect::new(0.0, 0.0, 50.0, 20.0));
    el.text = Some("sized".into());
    el.style.font.size = FontSizeChoice::from_whole_points(Some(24));
    el.style.text_color = Some(Rgba::from_bits(0x1122_33FF));
    let svg = export_svg(&[el]).document;
    assert!(
        svg.contains("font-size=\"32\" fill=\"#112233\""),
        "the text left bare: {svg}"
    );
}

/// `TOILE-IO-217`: a run set apart leaves in a span of its look, and the text
/// states the emphasis of its element.
#[test]
fn a_run_leaves_in_a_span_of_its_look() {
    use ambre_core::index::{Pos, Span};
    let mut el = ExportElement::new(ElementKind::Text, Rect::new(0.0, 0.0, 50.0, 20.0));
    el.style.font.italic = ambre_core::Slant::Italic;
    let mut body = Body::from("a <b> c");
    body.restyle(
        Span::<ambre_core::Char>::new(Pos::new(2), Pos::new(5)),
        |look| {
            look.weight = Some(ambre_core::Weight::Bold);
            look.strike = Some(ambre_core::Strikethrough::Struck);
            look.underline = Some(ambre_core::Underline::Underlined);
            look.ink = Some(Rgba::from_bits(0xCC00_00FF));
            look.size = ambre_core::FontSize::new(24.0);
            look.family = Some(ambre_core::FontFamily::Other("A\"B".to_owned()));
        },
    );
    el.text = Some(body);
    let export = export_svg(&[el]);
    assert!(
        export.document.contains(concat!(
            " style=\"font-style:italic;\">a <tspan style=\"font-weight:bold;",
            "text-decoration:underline line-through;fill:#cc0000;font-size:24pt;",
            "font-family:'AB';\">",
            "&lt;b&gt;</tspan> c</text>"
        )),
        "{}",
        export.document
    );
    assert_eq!(export.report.entries(), &[]);
}

/// `TOILE-IO-218`: what the file loses of a text is named. It drops the label
/// of a shape, and approximates the alignment, the place and the lists.
#[test]
fn what_an_svg_loses_of_a_text_is_named() {
    let text = |kind, body: Body| {
        let mut el = ExportElement::new(kind, Rect::new(0.0, 0.0, 50.0, 20.0));
        el.text = Some(body);
        el
    };
    let mut centred = Body::from("a");
    centred.realign(
        ambre_core::index::Span::new(ambre_core::index::Pos::ZERO, ambre_core::index::Pos::ZERO),
        |look| {
            look.align = Some(ambre_core::TextAlign::Center);
        },
    );
    let mut placed = text(ElementKind::Text, "a".into());
    placed.style.place = Some(ambre_core::cell::CellVAlign::Bottom);
    let report = export_svg(&[
        text(ElementKind::Text, "a".into()),
        text(ElementKind::Text, centred),
        placed,
        text(ElementKind::Shape(ShapeKind::Rect), "label".into()),
        text(ElementKind::Shape(ShapeKind::Rect), Body::default()),
    ])
    .report;
    let count = |construct, outcome| report.count(construct, outcome).get();
    assert_eq!(
        count(ToileConstruct::TextFormatting, Outcome::Approximated),
        2
    );
    assert_eq!(count(ToileConstruct::Text, Outcome::Dropped), 1);
}

/// `TOILE-IO-088`: a text whose size is automatic leaves at the size the
/// board draws it with, the default 12 points, not at its box height.
#[test]
fn auto_sized_text_leaves_at_the_size_it_was_drawn_with() {
    let mut el = ExportElement::new(ElementKind::Text, Rect::new(0.0, 0.0, 50.0, 20.0));
    el.text = Some("auto".into());
    el.style.font.size = FontSizeChoice::AUTO;
    let svg = export_svg(&[el]).document;
    assert!(svg.contains("font-size=\"16\""), "the size drifted: {svg}");
}

/// `TOILE-IO-222`: a flow shape leaves as the path the board paints, with its
/// fill and its stroke.
#[test]
fn a_flow_shape_leaves_as_the_path_the_board_paints() {
    for shape in [
        FlowShape::Diamond,
        FlowShape::Parallelogram,
        FlowShape::Cylinder,
        FlowShape::Hexagon,
    ] {
        let el = ExportElement {
            kind: ElementKind::Shape(ShapeKind::Flow(shape)),
            ..rect_el()
        };
        let painted = crate::ui::walk::flow_path(shape, el.rect).to_svg();
        let svg = export_svg(&[el]).document;
        assert!(
            svg.contains(&format!("<path d=\"{painted}\" fill=\"#3366cc\"")),
            "{shape:?}: {svg}"
        );
    }
}
