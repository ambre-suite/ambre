use ambre_bus::interop::{FileFormat, Outcome};
use ambre_core::TextAlign;
use ambre_core::cell::CellVAlign;
use ambre_core::index::Pos;
use ambre_core::{
    Payload, PrintLength, Pt, Radians, Rgba, Slant, Strikethrough, Underline, Weight,
};
use ambre_pptx::model::{
    Attachment, Cap, Connector, ConnectorEnd, Deck, Geometry, ImportedDeck, Item, Line, Picture,
    PictureFormat, Placement, Route, Shape, Site, Slide, SlideItems, SlidePoint, SlideSize,
    TextBody,
};
use ambre_pptx::report::{DeckConstruct, DeckOutcome, DeckReport};
use kurbo::Point;

use super::import_deck;
use crate::logic::command::{InitContent, ToileCommand};
use crate::logic::document::values::{ElementKind, ShapeKind};
use crate::logic::interop::{ImportError, ImportRef, Limits};
use crate::message::ToileConstruct;

fn pt(value: f32) -> PrintLength<Pt> {
    PrintLength::<Pt>::new(value)
}

fn placed(x: f32, y: f32, w: f32, h: f32) -> Placement {
    Placement {
        origin: SlidePoint { x: pt(x), y: pt(y) },
        width: pt(w),
        height: pt(h),
        rotation: Radians::ZERO,
    }
}

fn square(name: &str, x: f32, text: Option<&str>) -> Item {
    Item::Shape(Shape {
        name: name.to_owned(),
        at: placed(x, 10.0, 50.0, 50.0),
        geometry: Geometry::Rect,
        fill: Some(Rgba::from_bits(0xFF00_00FF)),
        line: None,
        text: text.map(|t| TextBody {
            text: t.into(),
            typeface: String::new(),
            size: pt(18.0),
            colour: Rgba::from_bits(0x0000_00FF),
            weight: Weight::Regular,
            slant: Slant::Upright,
            underline: Underline::Plain,
            strikethrough: Strikethrough::Plain,
            anchor: CellVAlign::Middle,
            align: TextAlign::Center,
            inset: pt(7.2),
        }),
    })
}

fn connector(start: Option<usize>, end: Option<usize>) -> Item {
    let end_of = |at: Option<usize>, x: f32| ConnectorEnd {
        at: SlidePoint {
            x: pt(x),
            y: pt(35.0),
        },
        attached: at.map(|i| Attachment {
            item: Pos::<SlideItems>::from_usize(i),
            site: Site::Right,
        }),
    };
    Item::Connector(Connector {
        name: "Link".to_owned(),
        route: Route::Elbow,
        start: end_of(start, 60.0),
        end: end_of(end, 200.0),
        line: Line {
            colour: Rgba::from_bits(0x0000_00FF),
            width: pt(1.0),
        },
        start_cap: Cap::Plain,
        end_cap: Cap::Arrow,
    })
}

fn png_picture(x: f32) -> Item {
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        4,
        4,
        image::Rgba([1, 2, 3, 255]),
    ))
    .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
    .expect("the picture encodes");
    Item::Picture(Picture {
        name: "Logo".to_owned(),
        at: placed(x, 100.0, 20.0, 20.0),
        format: PictureFormat::Png,
        bytes: Payload::new(png),
    })
}

fn deck(slides: Vec<Slide>) -> ImportedDeck {
    ImportedDeck {
        deck: Deck {
            size: SlideSize::WIDESCREEN,
            slides,
        },
        report: DeckReport::default(),
    }
}

fn slide(items: Vec<Item>) -> Slide {
    Slide {
        name: "Slide".to_owned(),
        items,
        notes: String::new(),
        background: Some(Rgba::from_bits(0x1122_33FF)),
    }
}

/// The corner and the kind of every create of a batch.
fn creates(batch: &crate::logic::interop::ImportBatch) -> Vec<(ElementKind, Point)> {
    batch
        .commands
        .iter()
        .filter_map(|c| match c {
            ToileCommand::CreateElement { kind, at, .. } => Some((*kind, *at)),
            _ => None,
        })
        .collect()
}

#[test]
fn each_slide_is_a_frame_side_by_side_with_its_background_as_its_fill() {
    let read = deck(vec![slide(vec![]), slide(vec![])]);
    let batch =
        import_deck(&read, &[], FileFormat::Pptx, &Limits::default()).expect("the deck maps");
    assert_eq!(
        creates(&batch),
        [
            (ElementKind::Frame, Point::ZERO),
            (ElementKind::Frame, Point::new(1056.0, 0.0))
        ]
    );
    assert_eq!(
        batch.styles.first().cloned().flatten().and_then(|s| s.fill),
        Some(Rgba::from_bits(0x1122_33FF))
    );
    assert_eq!(batch.frames.len(), 2);
}

/// The content each create of a batch seeds.
fn contents(batch: &crate::logic::interop::ImportBatch) -> Vec<&InitContent> {
    batch
        .commands
        .iter()
        .filter_map(|c| match c {
            ToileCommand::CreateElement { content, .. } => Some(content),
            _ => None,
        })
        .collect()
}

/// `TOILE-IO-203`: the centred text of a painted rectangle lands as its
/// label, in its size, its ink and its weight. The shape is what a
/// connector holds.
#[test]
fn a_painted_shape_takes_its_text_as_its_label() {
    let Item::Shape(mut bold) = square("A", 10.0, Some("Hello")) else {
        panic!("a square is a shape");
    };
    if let Some(body) = bold.text.as_mut() {
        body.weight = Weight::Bold;
    }
    let read = deck(vec![slide(vec![
        Item::Shape(bold),
        square("B", 200.0, None),
        connector(Some(0), Some(1)),
    ])]);
    let batch =
        import_deck(&read, &[], FileFormat::Pptx, &Limits::default()).expect("the deck maps");
    let kinds: Vec<ElementKind> = creates(&batch).into_iter().map(|(k, _)| k).collect();
    assert_eq!(
        kinds,
        [
            ElementKind::Frame,
            ElementKind::Shape(ShapeKind::Rect),
            ElementKind::Shape(ShapeKind::Rect)
        ]
    );
    assert!(matches!(
        contents(&batch).get(1),
        Some(InitContent::Text(label)) if label.text() == "Hello"
    ));
    assert!(matches!(contents(&batch).get(2), Some(InitContent::None)));
    let style = batch.styles.get(1).cloned().flatten().expect("a style");
    assert_eq!(style.fill, Some(Rgba::from_bits(0xFF00_00FF)));
    assert_eq!(style.text_color, Some(Rgba::from_bits(0x0000_00FF)));
    assert_eq!(style.font.size.or_default().to_px().get(), 18.0);
    assert!(style.font.weight.is_bold());
    let frame = batch.frames.first().expect("one frame");
    assert_eq!(frame.members.len(), 2);
    let connector = batch.connectors.first().expect("one connector");
    assert_eq!(connector.from, ImportRef::Slot(Pos::from_usize(1)));
    assert_eq!(connector.to, ImportRef::Slot(Pos::from_usize(2)));
    assert_eq!(
        (style.align, style.place),
        (None, None),
        "the seat of a label"
    );
}

/// `TOILE-IO-203`, `TOILE-IO-170`: a text a painted rectangle holds off its
/// centre is its label too, in the side and the place it had.
/// `TOILE-IO-204`: a text box, and the text of a line, are text elements, and
/// each keeps its side and its place.
#[test]
fn a_text_keeps_its_side_and_its_place_wherever_it_lands() {
    let placed_text = |name: &str, x: f32, align, anchor| {
        let Item::Shape(mut shape) = square(name, x, Some(name)) else {
            panic!("a square is a shape");
        };
        if let Some(body) = shape.text.as_mut() {
            body.align = align;
            body.anchor = anchor;
        }
        shape
    };
    let corner = placed_text("Corner", 10.0, TextAlign::Left, CellVAlign::Top);
    let mut boxed = placed_text("Boxed", 200.0, TextAlign::Center, CellVAlign::Middle);
    boxed.fill = None;
    let mut line = placed_text("Along", 400.0, TextAlign::Left, CellVAlign::Bottom);
    line.geometry = Geometry::Line;
    let read = deck(vec![slide(vec![
        Item::Shape(corner),
        Item::Shape(boxed),
        Item::Shape(line),
    ])]);
    let batch =
        import_deck(&read, &[], FileFormat::Pptx, &Limits::default()).expect("the deck maps");
    let landed: Vec<_> = creates(&batch)
        .into_iter()
        .zip(contents(&batch))
        .zip(&batch.styles)
        .map(|(((kind, _), content), style)| {
            let text = match content {
                InitContent::Text(text) => text.text().to_owned(),
                _ => String::new(),
            };
            let seat = style.as_ref().map(|s| (s.align, s.place));
            (kind, text, seat.unwrap_or_default())
        })
        .collect();
    let row = |kind, text: &str, align, place| (kind, text.to_owned(), (align, place));
    assert_eq!(
        landed,
        [
            row(ElementKind::Frame, "", None, None),
            row(
                ElementKind::Shape(ShapeKind::Rect),
                "Corner",
                Some(TextAlign::Left),
                Some(CellVAlign::Top)
            ),
            row(
                ElementKind::Text,
                "Boxed",
                Some(TextAlign::Center),
                Some(CellVAlign::Middle)
            ),
            row(ElementKind::Shape(ShapeKind::Line), "", None, None),
            row(ElementKind::Text, "Along", None, Some(CellVAlign::Bottom)),
        ]
    );
}

/// One slide point is one world unit. So a text of 18 pt is drawn 18
/// world units tall, and keeps its share of the slide. Found by the
/// fixture round trip: the size landed as 18 board points, drawn a third
/// larger, and each export and import grew it again.
#[test]
fn a_text_is_drawn_at_its_slide_size_in_world_units() {
    let read = deck(vec![slide(vec![square("A", 10.0, Some("Hello"))])]);
    let batch =
        import_deck(&read, &[], FileFormat::Pptx, &Limits::default()).expect("the deck maps");
    let drawn: Vec<f32> = batch
        .styles
        .iter()
        .flatten()
        .filter(|style| style.text_color.is_some())
        .map(|style| style.font.size.or_default().to_px().get())
        .collect();
    assert_eq!(drawn, [18.0]);
}

/// A connector with a free end has no shape to hold. It lands as a line
/// between its two ends, and the report names it.
#[test]
fn a_connector_with_a_free_end_lands_as_a_line() {
    let read = deck(vec![slide(vec![
        square("A", 10.0, None),
        connector(Some(0), None),
    ])]);
    let batch =
        import_deck(&read, &[], FileFormat::Pptx, &Limits::default()).expect("the deck maps");
    assert!(batch.connectors.is_empty());
    assert!(batch.commands.iter().any(|c| matches!(
        c,
        ToileCommand::CreateElement {
            content: InitContent::Path(_),
            ..
        }
    )));
    assert_eq!(
        batch
            .report
            .count(ToileConstruct::Connector, Outcome::Approximated)
            .get(),
        1
    );
}

/// A logo on the master lands on every slide as one blob.
#[test]
fn a_picture_on_every_slide_is_one_blob() {
    let read = deck(vec![
        slide(vec![png_picture(0.0)]),
        slide(vec![png_picture(0.0)]),
    ]);
    let thumb = Some(ambre_convert::images::Pixels {
        size: ambre_core::Size::new(ambre_core::Px::new(1), ambre_core::Px::new(1)),
        rgba: Payload::new(vec![255; 4]),
    });
    let batch = import_deck(
        &read,
        &[thumb.clone(), thumb],
        FileFormat::Pptx,
        &Limits::default(),
    )
    .expect("the deck maps");
    assert_eq!(batch.media.len(), 1);
    let pictures = creates(&batch)
        .into_iter()
        .filter(|(k, _)| *k == ElementKind::Image)
        .count();
    assert_eq!(pictures, 2);
}

/// A JPEG whose thumbnail the module could not decode lands as nothing,
/// and the report names it.
#[test]
fn a_jpeg_without_its_thumbnail_is_named_as_dropped() {
    let jpeg = Item::Picture(Picture {
        name: "Photo".to_owned(),
        at: placed(0.0, 0.0, 10.0, 10.0),
        format: PictureFormat::Jpeg,
        bytes: Payload::new(vec![0xFF, 0xD8, 0xFF, 0xE0]),
    });
    let read = deck(vec![slide(vec![jpeg])]);
    let batch =
        import_deck(&read, &[None], FileFormat::Pptx, &Limits::default()).expect("the deck maps");
    assert!(batch.media.is_empty());
    assert_eq!(
        batch
            .report
            .count(
                ToileConstruct::Deck(DeckConstruct::UnreadPicture),
                Outcome::Dropped
            )
            .get(),
        1
    );
}

/// The report of the reader reaches the report of the board, entry by
/// entry.
#[test]
fn the_report_of_the_reader_joins_the_report_of_the_map() {
    let mut read = deck(vec![slide(vec![])]);
    read.report
        .record(DeckConstruct::Transition, DeckOutcome::Approximated);
    read.report
        .record(DeckConstruct::Chart, DeckOutcome::Dropped);
    read.report
        .record(DeckConstruct::Chart, DeckOutcome::Dropped);
    let batch =
        import_deck(&read, &[], FileFormat::Pptx, &Limits::default()).expect("the deck maps");
    let report = &batch.report;
    assert_eq!(
        report
            .count(
                ToileConstruct::Deck(DeckConstruct::Transition),
                Outcome::Approximated
            )
            .get(),
        1
    );
    assert_eq!(
        report
            .count(ToileConstruct::Deck(DeckConstruct::Chart), Outcome::Dropped)
            .get(),
        2
    );
}

#[test]
fn a_deck_past_the_element_bound_is_refused_whole() {
    let items = (0..20).map(|i| square("S", i as f32, None)).collect();
    let read = deck(vec![slide(items)]);
    let limits = Limits {
        max_elements: ambre_core::Count::new(10),
        ..Limits::default()
    };
    assert!(matches!(
        import_deck(&read, &[], FileFormat::Pptx, &limits),
        Err(ImportError::TooManyElements { .. })
    ));
}

/// A turned item lands turned.
#[test]
fn a_turned_item_keeps_its_turn() {
    let mut turned = square("T", 10.0, None);
    if let Item::Shape(shape) = &mut turned {
        shape.at.rotation = Radians::new(0.5);
    }
    let batch = import_deck(
        &deck(vec![slide(vec![turned])]),
        &[],
        FileFormat::Pptx,
        &Limits::default(),
    )
    .expect("the deck maps");
    assert_eq!(batch.turns.get(1).copied(), Some(Radians::new(0.5)));
}

/// `TOILE-321`, audit `W470`: a rotation that is not finite lands as no
/// turn, as the board import reads one.
#[test]
fn a_rotation_that_is_not_finite_lands_as_no_turn() {
    for rotation in [f64::NAN, f64::INFINITY] {
        let mut turned = square("T", 10.0, None);
        if let Item::Shape(shape) = &mut turned {
            shape.at.rotation = Radians::new(rotation);
        }
        let batch = import_deck(
            &deck(vec![slide(vec![turned])]),
            &[],
            FileFormat::Pptx,
            &Limits::default(),
        )
        .expect("the deck maps");
        assert!(
            batch.turns.iter().all(|turn| turn.is_finite()),
            "no turn that is not finite"
        );
    }
}

/// `TOILE-322`, audit `W466`: a connector counts against the element bound.
/// A deck of two shapes and twenty connectors between them is refused whole
/// under a bound of ten.
#[test]
fn connectors_count_against_the_element_bound() {
    let mut items = vec![square("A", 10.0, None), square("B", 300.0, None)];
    items.extend((0..20).map(|_| connector(Some(0), Some(1))));
    let read = deck(vec![slide(items)]);
    let limits = Limits {
        max_elements: ambre_core::Count::new(10),
        ..Limits::default()
    };
    assert!(matches!(
        import_deck(&read, &[], FileFormat::Pptx, &limits),
        Err(ImportError::TooManyElements { .. })
    ));
}
