use super::*;

fn pt(value: f64) -> PrintLength<Pt> {
    PrintLength::<Pt>::narrowed(value)
}

fn element(kind: ElementKind, rect: Rect) -> PptxElement {
    PptxElement {
        id: Id::<Element>::from_text(format!("e{}", rect.x0)),
        element: ExportElement::new(kind, rect),
        stroke: Vec::new(),
    }
}

fn source(frame: Rect, elements: Vec<PptxElement>) -> PptxSlideSource {
    PptxSlideSource {
        frame,
        name: String::new(),
        notes: String::new(),
        ground: None,
        elements,
        connectors: Vec::new(),
    }
}

fn shape_at(item: &Item) -> Placement {
    match item {
        Item::Shape(s) => s.at,
        Item::Picture(p) => p.at,
        Item::Chart(c) => c.at,
        Item::Connector(_) => Placement::default(),
    }
}

#[test]
fn a_frame_fills_the_slide_and_its_content_lands_in_place() {
    let frame = Rect::new(100.0, 100.0, 1060.0, 640.0);
    let export = export_pptx(&[source(
        frame,
        vec![element(
            ElementKind::Shape(ShapeKind::Rect),
            Rect::new(100.0, 100.0, 200.0, 150.0),
        )],
    )]);
    assert_eq!(export.deck.size, SlideSize::WIDESCREEN);
    let item = export
        .deck
        .slides
        .first()
        .and_then(|s| s.items.first())
        .expect("one item");
    let at = shape_at(item);
    assert_eq!(
        at.origin,
        SlidePoint::default(),
        "the frame corner is the slide corner"
    );
    assert_eq!(at.width, pt(100.0));
    assert_eq!(at.height, pt(50.0));
}

/// `TOILE-IO-173`: a frame within the edges a presentation accepts
/// gives its own size, one point per world unit, as the import reads
/// a slide. A deck of 4:3 slides then leaves at 720 by 540 pt.
#[test]
fn the_slide_takes_the_size_of_the_first_frame() {
    let frame = Rect::new(50.0, 50.0, 770.0, 590.0);
    let export = export_pptx(&[source(frame, Vec::new())]);
    assert_eq!(
        export.deck.size,
        SlideSize {
            width: pt(720.0),
            height: pt(540.0),
        }
    );
}

#[test]
fn a_frame_of_another_ratio_lands_centred() {
    // Past the largest edge, so the slide takes 960 pt at its ratio.
    let first = Rect::new(0.0, 0.0, 8000.0, 4500.0);
    let square = Rect::new(0.0, 0.0, 4500.0, 4500.0);
    let export = export_pptx(&[
        source(first, Vec::new()),
        source(
            square,
            vec![element(ElementKind::Shape(ShapeKind::Rect), square)],
        ),
    ]);
    let item = export
        .deck
        .slides
        .get(1)
        .and_then(|s| s.items.first())
        .expect("one item");
    assert_eq!(export.deck.size, SlideSize::WIDESCREEN);
    let at = shape_at(item);
    assert_eq!(at.height, pt(540.0));
    assert_eq!(at.origin.x, pt(210.0), "the square sits in the middle");
}

#[test]
fn a_text_stays_text_with_its_size_on_the_slide() {
    let mut text = element(ElementKind::Text, Rect::new(0.0, 0.0, 200.0, 40.0));
    text.element.text = Some("Hello".into());
    let export = export_pptx(&[source(Rect::new(0.0, 0.0, 1920.0, 1080.0), vec![text])]);
    let Some(Item::Shape(shape)) = export.deck.slides.first().and_then(|s| s.items.first()) else {
        panic!("a text is a shape");
    };
    let body = shape.text.as_ref().expect("the text is kept");
    assert_eq!(body.text.text(), "Hello");
    assert!(
        shape.fill.is_none() && shape.line.is_none(),
        "a bare text box"
    );
    let board = f64::from(ElementStyle::default().font.size.or_default().to_px().get());
    assert_eq!(body.size, pt(board), "one point per world unit");
    assert_eq!(
        body.typeface, "",
        "the default family takes the face of the theme"
    );
    assert_eq!(body.weight, ambre_core::Weight::Regular);
    assert_eq!(
        count(&export.report, ToileConstruct::Element, Outcome::Carried),
        1
    );
}

#[test]
fn a_text_keeps_its_face_and_its_emphasis() {
    let mut text = element(ElementKind::Text, Rect::new(0.0, 0.0, 200.0, 40.0));
    text.element.text = Some("Loud".into());
    let font = &mut text.element.style.font;
    font.family = Some(FontFamily::Mono);
    font.weight = ambre_core::Bounded::<ambre_core::FontWeight>::BOLD;
    font.italic = ambre_core::Slant::Italic;
    font.underline = ambre_core::Underline::Underlined;
    font.strikethrough = ambre_core::Strikethrough::Struck;
    let export = export_pptx(&[source(Rect::new(0.0, 0.0, 960.0, 540.0), vec![text])]);
    let Some(Item::Shape(shape)) = export.deck.slides.first().and_then(|s| s.items.first()) else {
        panic!("a text is a shape");
    };
    let body = shape.text.as_ref().expect("the text is kept");
    assert_eq!(body.typeface, "Courier New");
    assert_eq!(body.weight, ambre_core::Weight::Bold);
    assert_eq!(body.slant, ambre_core::Slant::Italic);
    assert_eq!(body.underline, ambre_core::Underline::Underlined);
    assert_eq!(body.strikethrough, ambre_core::Strikethrough::Struck);
}

/// `TOILE-IO-202`: the label of each shape with an area leaves as the
/// text of its shape, centred across and down and wrapped. An automatic
/// label leaves at the size and in the ink the board draws. A sized,
/// inked and bold one keeps its own. An empty label, and a line, leave
/// no text.
#[test]
fn a_shape_label_leaves_as_the_text_of_its_shape() {
    let frame = Rect::new(0.0, 0.0, 960.0, 540.0);
    let labelled = |kind, x: f64, label: &str| {
        let mut el = element(kind, Rect::new(x, 0.0, x + 100.0, 60.0));
        el.element.text = Some(label.into());
        el.element.style.fill = Some(Rgba::from_bits(0xFBE7_D2FF));
        // A shape is born with an automatic size; the default style
        // names the 12 points of a free text.
        el.element.style.font.size = crate::message::FontSizeChoice::AUTO;
        el
    };
    let mut bold = labelled(ElementKind::Shape(ShapeKind::Triangle), 400.0, "Done");
    bold.element.style.text_color = Some(Rgba::from_bits(0x1122_33FF));
    bold.element.style.font.weight = ambre_core::Bounded::<ambre_core::FontWeight>::BOLD;
    bold.element.style.font.size =
        ambre_core::FontSize::from_px(ambre_core::Px::<ambre_core::Doc>::new(20.0))
            .and_then(crate::message::FontSizeChoice::fixed)
            .expect("a fixed size");
    let export = export_pptx(&[source(
        frame,
        vec![
            labelled(ElementKind::Shape(ShapeKind::Rect), 0.0, "Plan"),
            labelled(ElementKind::Shape(ShapeKind::Ellipse), 200.0, ""),
            bold,
            labelled(ElementKind::Shape(ShapeKind::Line), 600.0, "none"),
        ],
    )]);
    let texts: Vec<Option<&TextBody>> = export
        .deck
        .slides
        .first()
        .expect("one slide")
        .items
        .iter()
        .map(|item| match item {
            Item::Shape(shape) => shape.text.as_ref(),
            _ => None,
        })
        .collect();
    let [Some(plan), None, Some(done), None] = texts.as_slice() else {
        panic!("a label on the rectangle and the triangle alone: {texts:?}");
    };
    assert_eq!(plan.text.text(), "Plan");
    assert_eq!(
        (plan.anchor, plan.align),
        (
            ambre_core::cell::CellVAlign::Middle,
            ambre_core::TextAlign::Center
        )
    );
    assert_eq!(plan.inset, pt(4.0), "the padding the board draws");
    assert_eq!(plan.size, pt(14.0), "the automatic size of a label");
    assert_eq!(
        plan.colour,
        Rgba::from_bits(0x5B34_12FF),
        "the ink of the fill"
    );
    assert_eq!(plan.weight, ambre_core::Weight::Regular);
    assert_eq!(done.text.text(), "Done");
    assert_eq!(done.size, pt(20.0));
    assert_eq!(done.colour, Rgba::from_bits(0x1122_33FF));
    assert_eq!(done.weight, ambre_core::Weight::Bold);
}

#[test]
fn a_sticky_and_a_stroke_are_approximated_and_named() {
    let mut sticky = element(ElementKind::Sticky, Rect::new(0.0, 0.0, 100.0, 100.0));
    sticky.element.text = Some("Idea".into());
    // A note that stores no colour takes the yellow the board paints.
    sticky.element.style.fill = None;
    let mut stroke = element(ElementKind::Drawing, Rect::new(10.0, 10.0, 60.0, 60.0));
    stroke.stroke = vec![Point::new(10.0, 10.0), Point::new(60.0, 60.0)];
    let export = export_pptx(&[source(
        Rect::new(0.0, 0.0, 960.0, 540.0),
        vec![sticky, stroke],
    )]);
    let r = &export.report;
    assert_eq!(
        count(r, ToileConstruct::StickyNote, Outcome::Approximated),
        1
    );
    assert_eq!(
        count(r, ToileConstruct::FreehandStroke, Outcome::Approximated),
        1
    );
    let sentence = ambre_commands::interop::sentence(r).expect("the report speaks");
    assert!(sentence.contains("sticky note"), "{sentence}");
    assert!(sentence.contains("freehand stroke"), "{sentence}");
    let items = &export.deck.slides.first().expect("a slide").items;
    let Some(Item::Shape(note)) = items.first() else {
        panic!("the sticky is a shape");
    };
    assert_eq!(note.text.as_ref().map(|t| t.text.text()), Some("Idea"));
    assert_eq!(note.fill, Some(STICKY_DEFAULT_FILL));
    let Some(Item::Shape(line)) = items.get(1) else {
        panic!("the stroke is a shape");
    };
    assert!(matches!(&line.geometry, Geometry::Freeform(steps) if steps.len() == 2));
}

#[test]
fn what_the_file_cannot_hold_is_dropped_and_named() {
    let export = export_pptx(&[source(
        Rect::new(0.0, 0.0, 960.0, 540.0),
        vec![
            element(ElementKind::Embed, Rect::new(0.0, 0.0, 10.0, 10.0)),
            element(ElementKind::DocEmbed, Rect::new(1.0, 0.0, 10.0, 10.0)),
            element(ElementKind::Image, Rect::new(2.0, 0.0, 10.0, 10.0)),
            element(ElementKind::Group, Rect::new(3.0, 0.0, 10.0, 10.0)),
        ],
    )]);
    let r = &export.report;
    assert_eq!(count(r, ToileConstruct::Embed, Outcome::Dropped), 1);
    assert_eq!(
        count(r, ToileConstruct::EmbeddedDocument, Outcome::Dropped),
        1
    );
    assert_eq!(
        count(r, ToileConstruct::Picture, Outcome::Dropped),
        1,
        "a picture without its pixels"
    );
    assert_eq!(count(r, ToileConstruct::Group, Outcome::Approximated), 1);
    assert!(
        export
            .deck
            .slides
            .first()
            .is_some_and(|s| s.items.is_empty())
    );
}

#[test]
fn a_connector_holds_on_to_the_shapes_it_joins() {
    let a = element(
        ElementKind::Shape(ShapeKind::Rect),
        Rect::new(0.0, 0.0, 100.0, 100.0),
    );
    let b = element(
        ElementKind::Shape(ShapeKind::Ellipse),
        Rect::new(300.0, 0.0, 400.0, 100.0),
    );
    let mut slide = source(
        Rect::new(0.0, 0.0, 960.0, 540.0),
        vec![a.clone(), b.clone()],
    );
    let connector = |path: PathType, caption: &str| PptxConnector {
        from: a.id.clone(),
        from_anchor: Anchor::Right,
        start: Point::new(100.0, 50.0),
        to: b.id.clone(),
        to_anchor: Anchor::Center,
        end: Point::new(350.0, 50.0),
        path,
        caps: EndCaps {
            start: Cap::Plain,
            end: Cap::Arrow,
        },
        style: ElementStyle::default(),
        caption: caption.to_owned(),
    };
    slide.connectors = vec![
        connector(PathType::Straight, ""),
        connector(PathType::Elbow, "yes"),
    ];
    let export = export_pptx(&[slide]);
    let items = &export.deck.slides.first().expect("a slide").items;
    let Some(Item::Connector(straight)) = items.get(2) else {
        panic!("the connectors follow the elements");
    };
    assert_eq!(
        straight.start.attached,
        Some(Attachment {
            item: Pos::<SlideItems>::new(0),
            site: Site::Right,
        })
    );
    assert_eq!(straight.end.attached, None, "the centre holds on nowhere");
    assert_eq!(straight.end_cap, PptxCap::Arrow);
    assert!(
        matches!(items.get(4), Some(Item::Shape(s)) if s.text.as_ref().is_some_and(|t| t.text.text() == "yes")),
        "the caption lands as a text box after the connectors"
    );
    let r = &export.report;
    assert_eq!(count(r, ToileConstruct::Connector, Outcome::Carried), 1);
    assert_eq!(
        count(r, ToileConstruct::Connector, Outcome::Approximated),
        1
    );
    assert_eq!(
        count(r, ToileConstruct::ConnectorLabel, Outcome::Approximated),
        1
    );
}

#[test]
fn the_notes_of_a_slide_reach_its_notes_page() {
    let mut slide = source(Rect::new(0.0, 0.0, 960.0, 540.0), Vec::new());
    slide.notes = "Say hello".to_owned();
    slide.name = "Intro".to_owned();
    let export = export_pptx(&[slide]);
    let out = export.deck.slides.first().expect("a slide");
    assert_eq!(out.notes, "Say hello");
    assert_eq!(out.name, "Intro");
    assert_eq!(
        count(
            &export.report,
            ToileConstruct::SpeakerNotes,
            Outcome::Carried
        ),
        1
    );
}

/// `TOILE-IO-222`: a flow shape leaves as the preset of its outline, set to
/// the slant and the lid the board draws. Its label leaves as the text of
/// that shape.
#[test]
fn a_flow_shape_leaves_as_its_preset_with_its_label() {
    let frame = Rect::new(0.0, 0.0, 960.0, 540.0);
    let rect = Rect::new(100.0, 100.0, 300.0, 250.0);
    // The slide draws one board unit a point.
    for (shape, name, geometry) in [
        (FlowShape::Diamond, "Diamond", Geometry::Diamond),
        (
            FlowShape::Parallelogram,
            "Parallelogram",
            Geometry::Parallelogram { lean: pt(36.0) },
        ),
        (
            FlowShape::Cylinder,
            "Cylinder",
            Geometry::Cylinder { lid: pt(12.0) },
        ),
        (
            FlowShape::Hexagon,
            "Hexagon",
            Geometry::Hexagon { lean: pt(36.0) },
        ),
    ] {
        let mut el = element(ElementKind::Shape(ShapeKind::Flow(shape)), rect);
        el.element.text = Some("Approved?".into());
        let export = export_pptx(&[source(frame, vec![el])]);
        let Some(Item::Shape(written)) = export.deck.slides.first().and_then(|s| s.items.first())
        else {
            panic!("one shape");
        };
        assert_eq!(written.name, name);
        let text = written.text.as_ref().expect("the label");
        assert_eq!(text.text.text(), "Approved?");
        assert_eq!(written.geometry, geometry);
    }
}
