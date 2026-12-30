//! A PowerPoint file onto the board (`toile-pptx-import`), through the
//! Office engine the host links in place, the media round trip answered as
//! Sync answers it.

use crate::message::LookEdit;
use ambre_bus::RestEvent;
use ambre_bus::interop::{InteropAnswer, InteropRequest, Outcome};
use ambre_core::id::{Document, Element, Id};
use ambre_core::{Count, Elements, Validated};
use kurbo::Point;

use crate::logic::command::{ToileCommand, ToileEvent, ToileOutcome, ToileRequest};
use crate::logic::interop::ContentHash;
use crate::logic::state::ToileState;
use crate::message::{Body, TextEdit, ToileConstruct, ToileImport, ToileImportFormat, ToileReport};
use ambre_pptx::report::DeckConstruct;

/// The bytes of a fixture of `ambre-pptx` (`fixtures/AUTHORED.md`).
fn fixture(name: &str) -> ambre_core::Payload<ambre_client_core::FileBytes> {
    let path = format!(
        "{}/../ambre-pptx/tests/fixtures/generated/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    ambre_core::Payload::new(std::fs::read(path).expect("the fixture is committed"))
}

fn import(at: Point, data: ambre_core::Payload<ambre_client_core::FileBytes>) -> ToileCommand {
    ToileCommand::Interop(InteropRequest::Import(ToileImport {
        format: ToileImportFormat::Pptx,
        data,
        at,
    }))
}

/// Answer every upload `out` asks for, each with its own address, and
/// answer the outcome of the last one.
fn upload_all(st: &mut ToileState, out: ToileOutcome) -> ToileOutcome {
    let ids: Vec<_> = out
        .requests
        .iter()
        .filter_map(|request| match request {
            ToileRequest::UploadMedia { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    let mut last = out;
    for (n, id) in ids.into_iter().enumerate() {
        let hex: String = format!("{n:064x}");
        last = st.handle_service_event(
            id,
            RestEvent::MediaUploaded {
                document_id: Id::<Document>::mint(),
                content_hash: Validated::<ContentHash>::parse(hex).expect("an address"),
            },
        );
    }
    last
}

/// The report a finished import answered.
fn report_of(out: &ToileOutcome) -> ToileReport {
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::Interop(InteropAnswer::ImportCompleted { report }) => Some(report.clone()),
            _ => None,
        })
        .expect("the import closes with its report")
}

/// The board after the import of `name`, whole, and its report.
fn imported(name: &str) -> (ToileState, ToileReport) {
    imported_bytes(fixture(name))
}

/// The board after the import of `data`, whole, and its report.
fn imported_bytes(
    data: ambre_core::Payload<ambre_client_core::FileBytes>,
) -> (ToileState, ToileReport) {
    imported_from(import(Point::new(100.0, 50.0), data))
}

/// The board after the import `cmd` asks for, whole, and its report.
fn imported_from(cmd: ToileCommand) -> (ToileState, ToileReport) {
    let mut st = ToileState::new();
    let out = st.handle_converted(cmd);
    let mut done = upload_all(&mut st, out);
    while st.has_pending_work() {
        done = st.resume();
    }
    let report = report_of(&done);
    (st, report)
}

/// An OpenDocument presentation of two pages: a title, a text frame
/// and notes on the first, a rectangle on the second.
fn odp_file() -> ambre_core::Payload<ambre_client_core::FileBytes> {
    use ambre_pptx::opc::PartName;
    use ambre_pptx::opc::odf::{OdfType, OdfWriter};
    let content = concat!(
        r#"<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" "#,
        r#"xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" "#,
        r#"xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" "#,
        r#"xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" "#,
        r#"xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" "#,
        r#"xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" "#,
        r#"xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0">"#,
        r#"<office:automatic-styles><style:style style:name="gr1" style:family="graphic">"#,
        r##"<style:graphic-properties draw:fill="solid" draw:fill-color="#3366cc" draw:stroke="none"/>"##,
        r#"</style:style></office:automatic-styles>"#,
        r#"<office:body><office:presentation>"#,
        r#"<draw:page draw:name="page1"><draw:frame presentation:class="title" svg:x="2cm" svg:y="1cm" svg:width="20cm" svg:height="3cm"><draw:text-box><text:p>Opening</text:p></draw:text-box></draw:frame>"#,
        r#"<draw:frame svg:x="2cm" svg:y="5cm" svg:width="20cm" svg:height="8cm"><draw:text-box><text:p>First point</text:p><text:p>Second point</text:p></draw:text-box></draw:frame>"#,
        r#"<presentation:notes><draw:frame presentation:class="notes"><draw:text-box><text:p>Open with the plan.</text:p><text:p>Then move on.</text:p></draw:text-box></draw:frame></presentation:notes></draw:page>"#,
        r#"<draw:page draw:name="page2"><draw:rect draw:style-name="gr1" svg:x="4cm" svg:y="4cm" svg:width="6cm" svg:height="3cm"/></draw:page>"#,
        r#"</office:presentation></office:body></office:document-content>"#,
    );
    let mut w = OdfWriter::new(OdfType::PRESENTATION);
    w.part(
        PartName::new("content.xml").expect("a part name"),
        OdfType::XML,
        ambre_core::Payload::new(content.as_bytes().to_vec()),
    );
    w.finish().expect("the package writes").into_role()
}

/// An OpenDocument presentation lands on the board as its PowerPoint
/// twin lands: the same frames, titles, notes and members. The report
/// names the format the user opened.
#[test]
fn an_odp_lands_on_the_board_as_its_powerpoint_twin() {
    let odp = odp_file();
    let read = ambre_pptx::read_odp(odp.as_bytes()).expect("the presentation reads");
    let pptx = ambre_pptx::write(&read.deck).expect("the twin writes");
    let (from_odp, odp_report) =
        imported_from(ToileCommand::Interop(InteropRequest::Import(ToileImport {
            format: ToileImportFormat::Odp,
            data: odp,
            at: Point::new(100.0, 50.0),
        })));
    let (from_pptx, pptx_report) = imported_from(import(Point::new(100.0, 50.0), pptx));
    let shape = |st: &ToileState| {
        st.slide_order()
            .iter()
            .map(|f| {
                let id = Id::<Element>::from(f.clone());
                (st.frame_name(&id), st.notes(f), st.children_of(&id).len())
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        shape(&from_odp),
        [
            (
                Some("Opening".to_owned()),
                Some("Open with the plan.\nThen move on.".to_owned()),
                2
            ),
            (None, Some(String::new()), 1),
        ]
    );
    assert_eq!(shape(&from_odp), shape(&from_pptx));
    assert_eq!(from_odp.element_count(), from_pptx.element_count());
    assert_eq!(odp_report.format(), ambre_bus::interop::FileFormat::Odp);
    assert_eq!(pptx_report.format(), ambre_bus::interop::FileFormat::Pptx);
    assert_eq!(odp_report.entries(), pptx_report.entries());
}

#[test]
fn each_slide_lands_as_a_frame_of_the_deck_in_order() {
    for name in ["features.pptx", "libreoffice.pptx"] {
        let (st, _) = imported(name);
        let deck = st.slide_order();
        assert_eq!(deck.len(), 3, "{name}");
        let titles: Vec<Option<String>> = deck
            .iter()
            .map(|f| st.frame_name(&Id::<Element>::from(f.clone())))
            .collect();
        assert_eq!(
            titles,
            [
                Some("Quarterly plan".to_owned()),
                Some("Three shapes".to_owned()),
                None
            ],
            "{name}"
        );
    }
}

#[test]
fn the_notes_of_each_slide_reach_its_frame() {
    let (st, _) = imported("features.pptx");
    let notes: Vec<Option<String>> = st.slide_order().iter().map(|f| st.notes(f)).collect();
    assert_eq!(
        notes,
        [
            Some("Open with the plan.".to_owned()),
            Some("Point at each shape.\nThen move on.".to_owned()),
            Some(String::new())
        ]
    );
}

/// Each frame holds what its slide shows, the master's shape included.
#[test]
fn each_frame_holds_what_its_slide_shows() {
    let (st, _) = imported("features.pptx");
    let deck = st.slide_order();
    let held: Vec<usize> = deck
        .iter()
        .map(|f| st.children_of(&Id::<Element>::from(f.clone())).len())
        .collect();
    // Slide one: the mark of the master and two placeholders.
    // Slide two: the mark, two placeholders, four shapes, a text box.
    // Slide three: the mark, two pictures, two members and a poster.
    // Then the four cells of the table, one of them with a label. Last, the
    // box of the chart, whose label lists its values.
    assert_eq!(held, [3, 8, 11]);
}

/// The first frame lands where the user dropped the file.
#[test]
fn the_deck_lands_on_the_drop_point() {
    let (st, _) = imported("features.pptx");
    let first = st.slide_order().first().cloned().expect("a slide");
    let rect = st
        .element_rect(&Id::<Element>::from(first))
        .expect("the frame has a box");
    assert_eq!((rect.x0, rect.y0), (100.0, 50.0));
    assert_eq!((rect.width(), rect.height()), (720.0, 540.0));
}

#[test]
fn the_report_names_what_the_board_could_not_hold() {
    let (_, report) = imported("features.pptx");
    for (construct, outcome) in [
        (DeckConstruct::Transition, Outcome::Approximated),
        (DeckConstruct::SmartArt, Outcome::Dropped),
        (DeckConstruct::Table, Outcome::Approximated),
        (DeckConstruct::Video, Outcome::Approximated),
        (DeckConstruct::Animation, Outcome::Dropped),
    ] {
        assert!(
            report.count(ToileConstruct::Deck(construct), outcome) > Count::ZERO,
            "{construct:?}"
        );
    }
    assert_eq!(
        report.count(ToileConstruct::SpeakerNotes, Outcome::Carried),
        Count::new(2)
    );
}

#[test]
fn one_undo_takes_the_whole_deck_back() {
    let (mut st, _) = imported("features.pptx");
    assert!(st.element_count() > Count::<Elements>::ZERO);
    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
    assert!(st.slide_order().is_empty());
}

/// The deck joins the end of the deck the board holds, and touches none
/// of the elements already there.
#[test]
fn a_deck_leaves_the_board_it_lands_on_alone() {
    let mut st = ToileState::new();
    let held = st
        .handle_command(ToileCommand::CreateElement {
            kind: crate::logic::document::values::ElementKind::Frame,
            at: Point::new(-2000.0, 0.0),
            size: kurbo::Size::new(400.0, 300.0),
            content: crate::logic::command::InitContent::None,
            fill: None,
            correlate: None,
        })
        .display
        .into_iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id),
            _ => None,
        })
        .expect("a minted id");
    let frame = st.frame(&held).expect("a frame");
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![frame.clone()],
    });
    let before = st.element_map(&held).expect("held").map().get_deep_value();
    let out = st.handle_converted(import(Point::ZERO, fixture("features.pptx")));
    let _ = upload_all(&mut st, out);
    while st.has_pending_work() {
        let _ = st.resume();
    }
    let deck = st.slide_order();
    assert_eq!(deck.len(), 4);
    assert_eq!(deck.first(), Some(&frame));
    assert_eq!(
        st.element_map(&held).expect("held").map().get_deep_value(),
        before
    );
}

/// A file the reader cannot read imports nothing, and the board stays.
#[test]
fn a_broken_file_imports_nothing() {
    let mut st = ToileState::new();
    let out = st.handle_converted(import(
        Point::ZERO,
        ambre_core::Payload::new(b"not a presentation".to_vec()),
    ));
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::Interop(InteropAnswer::Failed(_))))
    );
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
    assert!(st.slide_order().is_empty());
}

/// Every PowerPoint input fixture (`fixtures/AUTHORED.md`).
const DECK_FIXTURES: [&str; 2] = ["features.pptx", "libreoffice.pptx"];

/// One item of a frame as the board stores it, its box from the
/// frame's corner. The media address is left out: the upload answers it.
#[derive(Debug, PartialEq)]
struct StoredItem {
    kind: crate::logic::document::values::ElementKind,
    rect: kurbo::Rect,
    rotation: ambre_core::Radians,
    style: crate::message::ElementStyle,
    path: Option<String>,
    text: Option<Body>,
    thumbnail: Option<Vec<u8>>,
    chart: Option<Box<crate::logic::interop::ChartOnFile>>,
}

/// One connector of a frame as the board stores it, each end by the
/// turn of its element among the items of the frame.
#[derive(Debug, PartialEq)]
struct StoredConnector {
    from: Option<usize>,
    from_anchor: crate::message::Anchor,
    to: Option<usize>,
    to_anchor: crate::message::Anchor,
    path: crate::message::PathType,
    caps: crate::message::EndCaps,
    style: crate::message::ElementStyle,
}

/// One slide of the deck as the board stores it.
#[derive(Debug, PartialEq)]
struct StoredSlide {
    name: Option<String>,
    notes: Option<String>,
    size: kurbo::Size,
    ground: Option<ambre_core::Rgba>,
    items: Vec<StoredItem>,
    connectors: Vec<StoredConnector>,
}

/// The deck `st` holds, read from the board and never from the export
/// map: each frame in deck order, its items in paint order.
fn stored_deck(st: &ToileState) -> Vec<StoredSlide> {
    use crate::logic::document::values::NodeId;
    st.slide_order()
        .iter()
        .map(|frame| {
            let id = Id::<Element>::from(frame.clone());
            let origin = st.element_rect(&id).expect("the frame has a box");
            let children = st.children_of(&id);
            let members: Vec<Id<Element>> = st
                .layer_order()
                .iter()
                .filter_map(|node| match node {
                    NodeId::Element(e) if children.contains(e) => Some(e.clone()),
                    _ => None,
                })
                .collect();
            let items = members
                .iter()
                .map(|e| {
                    let el = st.export_element(e).expect("a child is stored");
                    StoredItem {
                        kind: el.kind,
                        rect: el.rect - origin.origin().to_vec2(),
                        rotation: el.rotation,
                        style: el.style,
                        path: el.path.map(|p| p.to_svg()),
                        text: el.text,
                        thumbnail: el.image_png.map(|png| png.as_ref().to_vec()),
                        chart: el.chart,
                    }
                })
                .collect();
            let turn = |e: &Id<Element>| members.iter().position(|m| m == e);
            let wires = st.wires();
            let connectors = st
                .layer_order()
                .iter()
                .filter_map(|node| match node {
                    NodeId::Connector(c) => wires.get(c).map(|w| (c, &w.conn)),
                    NodeId::Element(_) => None,
                })
                .filter(|(_, conn)| turn(&conn.from).is_some() || turn(&conn.to).is_some())
                .map(|(c, conn)| StoredConnector {
                    from: turn(&conn.from),
                    from_anchor: conn.from_anch,
                    to: turn(&conn.to),
                    to_anchor: conn.to_anch,
                    path: conn.path_type,
                    caps: conn.arrows,
                    style: st
                        .connector_map(c)
                        .map(|cm| st.style_read(&cm))
                        .unwrap_or_default(),
                })
                .collect();
            StoredSlide {
                name: st.frame_name(&id),
                notes: st.notes(frame),
                size: origin.size(),
                ground: st.export_element(&id).and_then(|frame| frame.style.fill),
                items,
                connectors,
            }
        })
        .collect()
}

/// The PowerPoint file an export of `st` writes, and its report.
fn exported_pptx(
    st: &mut ToileState,
) -> (
    ambre_core::Payload<ambre_client_core::FileBytes>,
    ToileReport,
) {
    let out = st.handle_converted(ToileCommand::Interop(InteropRequest::Export(
        crate::message::ToileExport::Pptx,
    )));
    out.display
        .into_iter()
        .find_map(|e| match e {
            ToileEvent::Interop(InteropAnswer::ExportReady { file, report }) => {
                Some((file.data, report))
            }
            _ => None,
        })
        .expect("the export answers a file")
}

/// `TOILE-IO-202`, `TOILE-IO-203`, `TOILE-314`. A board whose rectangle
/// holds a label leaves as a file whose shape holds that text. The file
/// opens back as a rectangle with the same label, in the ink and at the
/// size the board drew. No text element lands over it, and Find
/// reaches the label on the board that opened the file.
#[test]
fn a_shape_label_leaves_in_its_shape_and_comes_back_as_its_label() {
    use crate::logic::command::InitContent;
    use crate::logic::document::values::{ElementKind, NodeId, ShapeKind};
    let mut first = ToileState::new();
    let out = first.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::ZERO,
        size: kurbo::Size::new(200.0, 100.0),
        content: InitContent::None,
        fill: Some(ambre_core::Rgba::from_bits(0xFBE7_D2FF)),
        correlate: None,
    });
    let id = out
        .display
        .iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("the rectangle is created");
    first.handle_command(ToileCommand::SetText {
        id,
        base: String::new().into(),
        text: "Launch plan".into(),
    });
    let (file, _) = exported_pptx(&mut first);
    let (mut second, _) = imported_bytes(file);
    let landed: Vec<_> = second
        .layer_order()
        .iter()
        .filter_map(|node| match node {
            NodeId::Element(e) => second.export_element(e).map(|el| (e.clone(), el)),
            NodeId::Connector(_) => None,
        })
        .filter(|(_, el)| el.kind != ElementKind::Frame)
        .collect();
    let [(rect, el)] = landed.as_slice() else {
        panic!("the rectangle alone lands: {landed:?}");
    };
    assert_eq!(el.kind, ElementKind::Shape(ShapeKind::Rect));
    assert_eq!(el.text.as_ref().map(Body::text), Some("Launch plan"));
    assert_eq!(
        el.style.text_color,
        Some(ambre_core::Rgba::from_bits(0x5B34_12FF)),
        "the ink the board drew on the apricot fill"
    );
    assert_eq!(el.style.font.size.or_default().to_px().get(), 14.0);
    let out = second.handle_command(ToileCommand::Find {
        query: ambre_bus::app::find::FindText::new("launch".to_owned())
            .map(|text| ambre_bus::app::find::FindQuery::new(text, Default::default())),
        from: None,
        direction: ambre_core::StepDirection::Forward,
    });
    let hits = out.display.into_iter().find_map(|e| match e {
        ToileEvent::FindResults(r) => Some(r.hits),
        _ => None,
    });
    assert_eq!(hits, Some(vec![rect.clone()]));
}

/// `TOILE-IO-214`, `TOILE-IO-215`, `TOILE-IO-216`. A text and a label
/// leave in a PowerPoint file and come back as the board stored them. Each
/// has looks on its runs, an alignment, a place and lists.
#[test]
fn the_looks_of_a_text_leave_in_a_deck_and_come_back() {
    use crate::logic::command::InitContent;
    use crate::logic::document::values::{ElementKind, ShapeKind};
    use ambre_core::index::{Pos, Span};
    use ambre_core::{Bounded, FontSize, ListItem, ListKind, OrderedStyle, TextAlign, Weight};
    let mut first = ToileState::new();
    let create = |st: &mut ToileState, kind, at, size, content| {
        let out = st.handle_command(ToileCommand::CreateElement {
            kind,
            at,
            size,
            content,
            fill: None,
            correlate: None,
        });
        out.display
            .iter()
            .find_map(|e| match e {
                ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
                _ => None,
            })
            .expect("a minted id")
    };
    let mut body = Body::from("Plan the week\nfirst\u{2028}still first\nsecond\nlast");
    let letters = |a, b| Span::<ambre_core::Char>::new(Pos::new(a), Pos::new(b));
    body.restyle(letters(5, 8), |look| {
        look.weight = Some(Weight::Bold);
        look.ink = Some(ambre_core::Rgba::from_bits(0xCC00_00FF));
        look.size = FontSize::new(24.0);
        look.family = Some(ambre_core::FontFamily::Other("Georgia".to_owned()));
    });
    for (at, level) in [(14, 0), (32, 1)] {
        body.realign(letters(at, at), |look| {
            look.list = Some(ListItem {
                kind: ListKind::Ordered(OrderedStyle::Decimal),
                level: Bounded::new(level).expect("a level"),
            });
        });
    }
    body.realign(letters(39, 39), |look| look.align = Some(TextAlign::Right));
    let size = kurbo::Size::new(300.0, 200.0);
    let deck = create(
        &mut first,
        ElementKind::Frame,
        Point::ZERO,
        kurbo::Size::new(960.0, 540.0),
        InitContent::None,
    );
    for (kind, x) in [
        (ElementKind::Text, 20.0),
        (ElementKind::Shape(ShapeKind::Rect), 400.0),
    ] {
        let id = create(
            &mut first,
            kind,
            Point::new(x, 20.0),
            size,
            InitContent::None,
        );
        let mut style = first.export_element(&id).expect("stored").style;
        style.fill = Some(ambre_core::Rgba::from_bits(0xFBE7_D2FF));
        first.handle_command(ToileCommand::RestyleElements {
            ids: vec![id.clone()],
            edits: LookEdit::all_of(&style),
        });
        for edit in [
            TextEdit::Ink(Some(ambre_core::Rgba::from_bits(0x1122_33FF))),
            TextEdit::Align(TextAlign::Justify),
            TextEdit::Place(ambre_core::cell::CellVAlign::Bottom),
        ] {
            first.handle_command(ToileCommand::FormatText {
                ids: vec![id.clone()],
                edit,
            });
        }
        first.handle_command(ToileCommand::SetText {
            id,
            base: Body::default(),
            text: body.clone(),
        });
    }
    let frame = first.frame(&deck).expect("a frame");
    first.handle_command(ToileCommand::SetSlideOrder { order: vec![frame] });
    let (file, _) = exported_pptx(&mut first);
    let (second, report) = imported_bytes(file);
    let landed: Vec<_> = stored_deck(&second)
        .remove(0)
        .items
        .into_iter()
        .map(|item| (item.kind, item.text, item.style.align, item.style.place))
        .collect();
    let row = |kind| {
        (
            kind,
            Some(body.clone()),
            Some(TextAlign::Justify),
            Some(ambre_core::cell::CellVAlign::Bottom),
        )
    };
    assert_eq!(
        landed,
        [
            row(ElementKind::Text),
            row(ElementKind::Shape(ShapeKind::Rect))
        ]
    );
    assert_eq!(
        report
            .count(
                ToileConstruct::Deck(DeckConstruct::RichText),
                Outcome::Approximated
            )
            .get(),
        0
    );
}

/// `TOILE-IO-172`, `TOILE-IO-229`: each PowerPoint input fixture, imported,
/// exported and imported again, lands as the same deck. The test compares
/// what the board stores each time.
#[test]
fn every_deck_fixture_lands_the_same_deck_after_an_export_and_an_import() {
    for name in DECK_FIXTURES {
        let (mut first, _) = imported(name);
        let (file, exported) = exported_pptx(&mut first);
        let (second, _) = imported_bytes(file);
        let before = stored_deck(&first);
        assert_eq!(before.len(), 3, "{name}: the fixture lands its slides");
        assert!(
            before.iter().any(|s| !s.connectors.is_empty()),
            "{name}: the fixture lands a bound connector"
        );
        assert!(
            before
                .iter()
                .flat_map(|s| &s.items)
                .any(|i| i.thumbnail.is_some()),
            "{name}: the fixture lands a picture"
        );
        let after = stored_deck(&second);
        for (n, (a, b)) in before.iter().zip(&after).enumerate() {
            assert_eq!(b, a, "{name}: slide {n}, the export reported {exported:?}");
        }
        assert_eq!(after.len(), before.len(), "{name}");
    }
}

/// `TOILE-IO-222`, `TOILE-IO-223`: from the files of two writers, a flow
/// chart lands as eight labelled shapes and an arrow between two of them. An
/// export and a second import land the same slide.
#[test]
fn a_flow_chart_lands_as_its_shapes_and_survives_an_export() {
    use crate::logic::document::values::FlowShape::{Cylinder, Diamond, Hexagon, Parallelogram};
    use crate::logic::document::values::{ElementKind, ShapeKind};
    for name in ["flow.pptx", "flow_libreoffice.pptx"] {
        let (mut first, report) = imported(name);
        let before = stored_deck(&first);
        let [slide] = before.as_slice() else {
            panic!("{name}: one slide");
        };
        let kinds: Vec<ElementKind> = slide.items.iter().map(|i| i.kind).collect();
        let row = [Diamond, Parallelogram, Cylinder, Hexagon]
            .map(|shape| ElementKind::Shape(ShapeKind::Flow(shape)));
        assert_eq!(kinds, [row, row].concat(), "{name}");
        assert_eq!(
            slide.items[0].text.as_ref().map(|t| t.text()),
            Some("Decision")
        );
        assert_eq!(slide.connectors.len(), 1, "{name}");
        // A diamond has no slant to change, and the lid of `Store` is within
        // half a point of the one the board draws.
        assert_eq!(
            report
                .count(
                    ToileConstruct::Deck(DeckConstruct::PresetShape),
                    Outcome::Approximated
                )
                .get(),
            5,
            "{name}"
        );
        let (file, _) = exported_pptx(&mut first);
        let (second, again) = imported_bytes(file);
        assert_eq!(stored_deck(&second), before, "{name}");
        assert_eq!(
            again
                .count(
                    ToileConstruct::Deck(DeckConstruct::PresetShape),
                    Outcome::Approximated
                )
                .get(),
            0,
            "{name}: the file of an export sets the slant the board draws"
        );
    }
}

/// A chart of three places and two series, of `kind`.
fn chart_of(kind: ambre_chart::ChartKind) -> crate::message::ChartContent {
    use ambre_chart::{ChartKind, FileCell, LegendPlace, SeriesLook, SeriesShape};
    use ambre_core::{Bounded, Rgb};
    let word = |word: &str| FileCell::Text(Validated::new(word.to_owned()));
    let number = |value| FileCell::Number(Bounded::new(value).expect("a finite number"));
    let is_scatter = kind == ChartKind::Scatter;
    let label = |name: &str, x| if is_scatter { number(x) } else { word(name) };
    let mut chart = crate::message::ChartContent {
        description: Validated::new("Two products over \"three\" quarters".to_owned()),
        cells: vec![
            vec![FileCell::Empty, word("Paper"), word("Ink")],
            vec![label("Q1", 0.5), number(4.5), number(2.0)],
            vec![label("Q2", 1.5), number(-6.0), FileCell::Empty],
            vec![label("Q3", 4.0), number(3.0), number(1.25)],
        ],
        series: vec![crate::message::SeriesContent::default(); 2],
        ..crate::message::ChartContent::default()
    };
    let look = &mut chart.choices.look;
    look.kind = kind;
    look.title = Some(Validated::new("Sales & stock".to_owned()));
    look.legend = LegendPlace::Right;
    // A pie has no axis, and it colours its slices apart from its series.
    if !kind.is_round() {
        look.main.title = Some(Validated::new("Units".to_owned()));
        chart.series[1].look.colour = Some(Rgb::from_bits(0x0011_9988));
    }
    if kind == ChartKind::Combined {
        chart.series[0].look.shape = Some(SeriesShape::Columns);
        chart.series[1].look = SeriesLook {
            shape: Some(SeriesShape::Line),
            side: ambre_chart::AxisSide::Second,
            ..chart.series[1].look
        };
    }
    chart
}

/// A deck of one slide that holds `chart` alone.
fn deck_of(chart: crate::message::ChartContent) -> ToileState {
    use crate::logic::command::InitContent;
    use crate::logic::document::values::ElementKind;
    let mut st = ToileState::new();
    let mut frame = None;
    for (kind, at, size, content) in [
        (
            ElementKind::Frame,
            Point::ZERO,
            kurbo::Size::new(960.0, 540.0),
            InitContent::None,
        ),
        (
            ElementKind::Chart,
            Point::new(100.0, 80.0),
            kurbo::Size::new(480.0, 320.0),
            InitContent::Chart(Box::new(chart)),
        ),
    ] {
        let out = st.handle_command(ToileCommand::CreateElement {
            kind,
            at,
            size,
            content,
            fill: None,
            correlate: None,
        });
        let made = out.display.into_iter().find_map(|event| match event {
            ToileEvent::ElementCreated { id, .. } => Some(id),
            _ => None,
        });
        frame = frame.or(made);
    }
    let frame = frame.and_then(|id| st.frame(&id)).expect("a frame");
    st.handle_command(ToileCommand::SetSlideOrder { order: vec![frame] });
    st
}

/// The one chart of the deck `st`, as a file takes it, and its box.
fn chart_on(st: &ToileState) -> (crate::logic::interop::ChartOnFile, kurbo::Rect) {
    let slides = stored_deck(st);
    let charts = slides.into_iter().flat_map(|slide| slide.items);
    let mut charts = charts.filter_map(|item| Some((*item.chart?, item.rect)));
    let chart = charts.next().expect("a chart");
    assert!(charts.next().is_none(), "one chart");
    chart
}

/// `CHART-030`, `TOILE-IO-227`: a chart of each kind leaves in a PowerPoint
/// file and comes back in its box. Its values, its settings and the words a
/// screen reader hears are the same. Neither report names a loss.
#[test]
fn a_chart_of_each_kind_comes_back_from_a_deck() {
    for kind in ambre_chart::ChartKind::ALL {
        let mut st = deck_of(chart_of(kind));
        let (file, left) = exported_pptx(&mut st);
        let (back, landed) = imported_bytes(file);
        assert_eq!(chart_on(&back), chart_on(&st), "{kind:?}");
        for report in [left, landed] {
            let lost = report
                .entries()
                .iter()
                .find(|entry| entry.outcome != Outcome::Carried);
            assert!(lost.is_none(), "{kind:?}: {lost:?}");
        }
    }
}

/// `CHART-031`, `CHART-032`, `CHART-033`: a 3D chart of a deck draws flat, the
/// report names it, and it leaves as 3D again.
#[test]
fn a_solid_chart_of_a_deck_draws_flat_and_leaves_solid() {
    let mut chart = chart_of(ambre_chart::ChartKind::Columns);
    chart.solid = Some(ambre_chart::Solid {
        bars: ambre_chart::SolidBar::Cylinder,
        tilt: ambre_core::Bounded::new(15),
        ..ambre_chart::Solid::default()
    });
    let mut st = deck_of(chart);
    let (back, report) = imported_bytes(exported_pptx(&mut st).0);
    let solid = ToileConstruct::Deck(DeckConstruct::SolidChart);
    assert_eq!(report.count(solid, Outcome::Approximated), Count::new(1));
    let (held, _) = chart_on(&back);
    assert_eq!(held.chart.look.kind, ambre_chart::ChartKind::Columns);
    assert_eq!(held.chart.solid, chart_on(&st).0.chart.solid);
    assert!(held.chart.solid.is_some());
}

/// `TOILE-IO-230`: the chart another program wrote lands as a chart of the
/// values its part caches. No text of them lands beside it.
#[test]
fn a_chart_of_another_program_lands_with_its_values() {
    use ambre_chart::FileCell;
    for name in DECK_FIXTURES {
        let (st, report) = imported(name);
        let (held, _) = chart_on(&st);
        let [series] = &held.chart.series[..] else {
            panic!("{name}: {:?}", held.chart.series);
        };
        let numbers: Vec<f64> = series
            .values
            .cells
            .iter()
            .filter_map(|cell| match cell {
                FileCell::Number(number) => Some(number.get()),
                _ => None,
            })
            .collect();
        assert_eq!(numbers, [3.0, 5.0], "{name}");
        let chart = ToileConstruct::Deck(DeckConstruct::Chart);
        for outcome in [Outcome::Approximated, Outcome::Dropped] {
            assert_eq!(report.count(chart, outcome), Count::ZERO, "{name}");
        }
    }
}

/// `TOILE-IO-228`: the ground and the outline a user gave a chart stay on the
/// board, and the report says so. White is the ground of the slide itself.
#[test]
fn the_ground_of_a_chart_is_named_as_lost() {
    use ambre_core::Rgba;
    let mut st = deck_of(chart_of(ambre_chart::ChartKind::Pie));
    let chart = st
        .layer_order()
        .iter()
        .find_map(|node| match node {
            crate::logic::document::values::NodeId::Element(id)
                if st.export_element(id).is_some_and(|el| el.chart.is_some()) =>
            {
                Some(id.clone())
            }
            _ => None,
        })
        .expect("a chart");
    for (fill, lost) in [(0xFFFF_FFFF, 0), (0xFFEE_AAFF, 1)] {
        st.handle_command(ToileCommand::RestyleElements {
            ids: vec![chart.clone()],
            edits: vec![LookEdit::Fill(Some(Rgba::from_bits(fill)))],
        });
        let (_, report) = exported_pptx(&mut st);
        assert_eq!(
            report.count(ToileConstruct::ChartGround, Outcome::Dropped),
            Count::new(lost)
        );
    }
}
