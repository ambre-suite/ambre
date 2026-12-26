use super::*;
use crate::message::ToileReport;

const FIGMA: &str = include_str!("fixtures/figma_board.json");
const MIRO: &str = include_str!("fixtures/miro_board.json");

/// The board the boards engine the host links reads from `json`.
fn tree_of(json: &str) -> BoardTree {
    let converter = ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Boards,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the boards engine");
    let data = ambre_core::Payload::<ambre_client_core::FileBytes>::new(json.as_bytes().to_vec());
    match converter.convert(&ambre_convert::Conversion::ReadBoard { data }) {
        Ok(ambre_convert::Converted::Board(bytes)) => {
            ambre_convert::boards::decode_board(&bytes).expect("a board decodes")
        }
        other => panic!("the boards engine answers a board: {other:?}"),
    }
}

fn batch_of(json: &str) -> ImportBatch {
    import_board(&tree_of(json), &Limits::default()).expect("the fixture maps")
}

/// The kind and the box of the create at `slot`.
fn create(batch: &ImportBatch, slot: usize) -> (ElementKind, Rect) {
    match batch.commands.get(slot) {
        Some(ToileCommand::CreateElement { kind, at, size, .. }) => {
            (*kind, Rect::from_origin_size(*at, *size))
        }
        other => panic!("slot {slot} is a create: {other:?}"),
    }
}

fn text_of(batch: &ImportBatch, slot: usize) -> String {
    match batch.commands.get(slot) {
        Some(ToileCommand::CreateElement {
            content: InitContent::Text(body),
            ..
        }) => body.text().to_owned(),
        other => panic!("slot {slot} carries a text: {other:?}"),
    }
}

fn count(report: &ToileReport, construct: ToileConstruct, outcome: Outcome) -> u32 {
    report.count(construct, outcome).get()
}

/// Covers `TOILE-IO-014` for Figma: each node lands as the same kind of
/// element, with its words, its size and its paint.
#[test]
fn each_figma_node_lands_as_its_own_kind() {
    let batch = batch_of(FIGMA);
    let kinds: Vec<ElementKind> = (0..batch.commands.len())
        .map(|slot| create(&batch, slot).0)
        .collect();
    assert_eq!(
        kinds,
        [
            ElementKind::Frame,
            ElementKind::Frame,
            ElementKind::Sticky,
            ElementKind::Text,
            ElementKind::Shape(ShapeKind::Flow(FlowShape::Diamond)),
            ElementKind::Shape(ShapeKind::Rect),
            ElementKind::Shape(ShapeKind::Ellipse),
            ElementKind::Shape(ShapeKind::Rect),
            ElementKind::Shape(ShapeKind::Ellipse),
            ElementKind::Frame,
            ElementKind::Shape(ShapeKind::Rect),
            ElementKind::Frame,
            ElementKind::Shape(ShapeKind::Rect),
        ]
    );
    assert_eq!(text_of(&batch, 2), "Ship the import");
    assert_eq!(text_of(&batch, 4), "Decide");
    let owner = batch.styles[3].as_ref().expect("a style");
    assert_eq!(owner.text_color, Some(Rgba::from_bits(0x0000_00FF)));
    assert_eq!(owner.font.size.as_fixed().map(|s| s.points()), Some(24.0));
    let banner = batch.styles[5].as_ref().expect("a style");
    assert_eq!(banner.fill, None, "the gradient is dropped");
    assert_eq!(banner.stroke, Some(Rgba::from_bits(0xFF00_00FF)));
    assert!(
        banner.corner.get() > 0.0,
        "a rounded rectangle keeps a corner"
    );
    let tilted = batch.styles[6].as_ref().expect("a style");
    assert_eq!(
        tilted.fill,
        Some(Rgba::from_bits(0x0080_0080)),
        "half opaque"
    );
}

/// Covers `TOILE-IO-016`: a frame under an auto layout lands as a plain
/// frame, each child at the absolute box the file carries.
#[test]
fn an_auto_layout_frame_lands_with_its_children_where_figma_put_them() {
    let batch = batch_of(FIGMA);
    assert_eq!(create(&batch, 1).1, Rect::new(0.0, 0.0, 800.0, 600.0));
    assert_eq!(create(&batch, 2).1, Rect::new(40.0, 40.0, 240.0, 240.0));
    assert_eq!(create(&batch, 3).1, Rect::new(40.0, 260.0, 340.0, 300.0));
}

/// Covers `TOILE-IO-140` and `TOILE-IO-141`: a frame names its title and
/// its members, and a group lands as a group. A diamond holds its words
/// as its label, so it lands alone.
#[test]
fn a_frame_holds_its_members_and_a_group_lands_as_one() {
    let batch = batch_of(FIGMA);
    let sprint = batch
        .frames
        .iter()
        .find(|f| f.name.as_str() == "Sprint plan")
        .expect("the frame");
    assert_eq!(sprint.frame, Pos::<ImportElement>::from_usize(1));
    assert_eq!(sprint.members.len(), 5);
    assert_eq!(batch.groups.len(), 1, "the group alone");
    assert_eq!(
        batch.groups[0].members,
        [
            ImportRef::Slot(Pos::from_usize(7)),
            ImportRef::Slot(Pos::from_usize(8))
        ]
    );
}

/// Covers `TOILE-IO-145`. In a file of several pages, each Figma page
/// lands as a frame titled with its name, holding what the page drew.
/// The frame lands right of the page before it, and the report says the
/// pages were laid out.
#[test]
fn each_figma_page_lands_as_a_frame_beside_the_one_before() {
    let batch = batch_of(FIGMA);
    let page = |name: &str| {
        batch
            .frames
            .iter()
            .find(|f| f.name.as_str() == name)
            .unwrap_or_else(|| panic!("a frame titled {name}"))
    };
    let (first, second) = (page("Page 1"), page("Page 2"));
    assert_eq!(first.frame, Pos::<ImportElement>::from_usize(0));
    assert_eq!(create(&batch, 0).0, ElementKind::Frame);
    assert!(
        first.members.contains(&ImportRef::Slot(Pos::from_usize(1))),
        "Sprint plan"
    );
    assert_eq!(second.frame, Pos::<ImportElement>::from_usize(11));
    assert_eq!(second.members, [ImportRef::Slot(Pos::from_usize(12))]);
    let (_, frame) = create(&batch, 11);
    let (_, alone) = create(&batch, 12);
    assert_eq!(alone.x0, 1500.0 + PAGE_GAP.get());
    assert_eq!(frame, alone, "the frame bounds what its page drew");
    assert!(
        create(&batch, 0).1.x1 <= frame.x0,
        "the pages never overlap"
    );
    assert_eq!(
        count(&batch.report, ToileConstruct::Page, Outcome::Approximated),
        2
    );
}

/// Covers `TOILE-IO-143`: a connector between two mapped nodes lands, and
/// one with a free end is reported, as its caption is.
#[test]
fn a_connector_lands_between_mapped_nodes_and_a_loose_one_is_reported() {
    let batch = batch_of(FIGMA);
    assert_eq!(
        batch.connectors,
        [ImportConnector {
            from: ImportRef::Slot(Pos::from_usize(2)),
            from_anch: Anchor::Center,
            to: ImportRef::Slot(Pos::from_usize(4)),
            to_anch: Anchor::Center,
            path_type: PathType::Elbow,
            arrows: EndCaps {
                start: Cap::Plain,
                end: Cap::Arrow,
            },
        }]
    );
    let report = &batch.report;
    assert_eq!(
        count(report, ToileConstruct::Connector, Outcome::Dropped),
        1
    );
    assert_eq!(
        count(report, ToileConstruct::ConnectorLabel, Outcome::Dropped),
        1
    );
}

/// Covers `TOILE-IO-091` for Figma: each construct the import drops or
/// changes is named, once per occurrence, and a hidden node is not.
#[test]
fn every_figma_construct_dropped_is_named() {
    let report = batch_of(FIGMA).report;
    for (construct, outcome) in [
        (ToileConstruct::VectorPath, Outcome::Dropped),
        (ToileConstruct::ComponentLink, Outcome::Dropped),
        (ToileConstruct::Embed, Outcome::Dropped),
        (ToileConstruct::Table, Outcome::Dropped),
        (ToileConstruct::Picture, Outcome::Dropped),
        (ToileConstruct::Effect, Outcome::Dropped),
        (ToileConstruct::NonSolidPaint, Outcome::Dropped),
        (ToileConstruct::Rotation, Outcome::Approximated),
        (ToileConstruct::TextFormatting, Outcome::Approximated),
    ] {
        assert_eq!(count(&report, construct, outcome), 1, "{construct:?}");
    }
}

/// Covers `TOILE-IO-014`, `TOILE-IO-142`, `TOILE-IO-144` and
/// `TOILE-IO-091` for Miro. Each item lands as its kind, and a child of a
/// frame at its parent's corner. A shape lands with its words as its
/// label. A rotation is kept, and each item dropped is named.
#[test]
fn each_miro_item_lands_as_its_kind_and_each_loss_is_named() {
    let batch = batch_of(MIRO);
    assert_eq!(
        create(&batch, 0),
        (ElementKind::Frame, Rect::new(0.0, 0.0, 1000.0, 800.0))
    );
    assert_eq!(
        create(&batch, 1),
        (ElementKind::Sticky, Rect::new(0.0, 0.0, 200.0, 200.0))
    );
    assert_eq!(
        create(&batch, 2),
        (
            ElementKind::Shape(ShapeKind::Rect),
            Rect::new(320.0, 60.0, 480.0, 140.0)
        )
    );
    assert_eq!(text_of(&batch, 1), "Went well");
    assert_eq!(
        text_of(&batch, 2),
        "Action",
        "the shape carries its words as its label"
    );
    assert_eq!(text_of(&batch, 3), "Notes & ideas");
    assert_eq!(create(&batch, 3).1, Rect::new(1200.0, 100.0, 1500.0, 150.0));
    assert!(batch.groups.is_empty(), "a labelled shape lands alone");
    let quarter = Radians::new(std::f64::consts::FRAC_PI_4);
    assert_eq!(batch.rotations.get(2), Some(&quarter));
    assert_ne!(batch.rotations.get(3), Some(&quarter));
    assert_eq!(batch.frames.len(), 1);
    assert_eq!(batch.frames[0].name.as_str(), "Retro");
    assert_eq!(batch.frames[0].members.len(), 2);
    assert_eq!(batch.connectors.len(), 1);
    let shape = batch.styles[2].as_ref().expect("a style");
    assert_eq!(shape.fill, Some(Rgba::from_bits(0xFF88_00FF)));
    assert_eq!(shape.stroke_w.get(), 2.0);
    let report = &batch.report;
    for (construct, outcome, n) in [
        (ToileConstruct::Picture, Outcome::Dropped, 1),
        (ToileConstruct::Card, Outcome::Dropped, 1),
        (ToileConstruct::Embed, Outcome::Dropped, 1),
        (ToileConstruct::UnknownElement, Outcome::Dropped, 1),
        (ToileConstruct::Connector, Outcome::Dropped, 1),
        (ToileConstruct::ConnectorLabel, Outcome::Dropped, 1),
        (ToileConstruct::ForeignShape, Outcome::Approximated, 1),
        (ToileConstruct::TextFormatting, Outcome::Approximated, 1),
    ] {
        assert_eq!(count(report, construct, outcome), n, "{construct:?}");
    }
}

/// Covers `TOILE-IO-092`: a board past the element bound is refused whole,
/// and so is one nested past the module's depth.
#[test]
fn a_board_past_a_bound_is_refused_whole() {
    let tight = Limits {
        max_elements: Count::<Elements>::new(3),
        ..Limits::default()
    };
    assert!(matches!(
        import_board(&tree_of(FIGMA), &tight),
        Err(ImportError::TooManyElements { .. })
    ));
    let mut deep =
        String::from(r#"{"document":{"type":"DOCUMENT","children":[{"type":"CANVAS","children":["#);
    for _ in 0..40 {
        deep.push_str(r#"{"type":"GROUP","children":["#);
    }
    deep.push_str(
        r#"{"type":"RECTANGLE","absoluteBoundingBox":{"x":0,"y":0,"width":1,"height":1}}"#,
    );
    for _ in 0..40 {
        deep.push_str("]}");
    }
    deep.push_str("]}]}}");
    let shallow = Limits {
        max_depth: Count::<ImportDepth>::new(8),
        ..Limits::default()
    };
    assert!(matches!(
        import_board(&tree_of(&deep), &shallow),
        Err(ImportError::TooDeep { .. })
    ));
}

/// Covers `TOILE-IO-084` for a board: an export whose nodes all drop maps
/// to nothing and is refused, never applied as an empty import.
#[test]
fn a_board_of_nothing_the_board_holds_is_refused() {
    let tree = tree_of(r#"{"data":[{"id":"1","type":"image"}]}"#);
    assert!(matches!(
        import_board(&tree, &Limits::default()),
        Err(ImportError::Empty)
    ));
}

/// `TOILE-IO-223`: a Miro rhombus lands as a diamond in its own box, its
/// words as its label.
#[test]
fn a_miro_rhombus_lands_as_a_diamond_with_its_label() {
    let batch = batch_of(MIRO);
    let diamonds: Vec<usize> = (0..batch.commands.len())
        .filter(|slot| {
            create(&batch, *slot).0 == ElementKind::Shape(ShapeKind::Flow(FlowShape::Diamond))
        })
        .collect();
    let [worded, bare] = diamonds.as_slice() else {
        panic!("two diamonds: {diamonds:?}");
    };
    assert_eq!(
        create(&batch, *worded).1,
        Rect::new(1500.0, 270.0, 1700.0, 390.0)
    );
    assert_eq!(text_of(&batch, *worded), "Ship it?");
    assert_eq!(
        create(&batch, *bare).1,
        Rect::new(1550.0, 480.0, 1650.0, 580.0)
    );
    let style = batch.styles[*bare].as_ref().expect("a style");
    assert_eq!(style.fill, Some(Rgba::from_bits(0x4080_FFFF)));
}
