/// The converter the Logic thread's host build hands in: the engine,
/// linked in place.
// The host links the engine. What a wasm build hands in is not settled.
// The tests that load it, and the helpers only they read, run on the host.
#[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
fn host_converter() -> ambre_convert::Converter {
    ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Pdf,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the engine")
}

use kurbo::{Point, Size};

use crate::logic::command::{InitContent, ToileCommand, ToileEvent};
use crate::logic::document::values::{ElementKind, ShapeKind};
use crate::message::{ToileConstruct, ToileExport};
use ambre_bus::interop::{InteropAnswer, InteropRequest, Outcome};

use super::super::ToileState;

fn board_with_a_rect() -> ToileState {
    let mut st = ToileState::new();
    st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::new(10.0, 20.0),
        size: Size::new(30.0, 40.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    st
}

fn exported(st: &mut ToileState) -> (String, Vec<u8>) {
    let out = st.handle_command(ToileCommand::Interop(InteropRequest::Export(
        ToileExport::Svg,
    )));
    assert!(
        out.update.is_none(),
        "an export must emit no CRDT delta (`TOILE-IO-024`)"
    );
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::Interop(InteropAnswer::ExportReady { file, .. }) => {
                Some((file.filename.to_string(), file.data.as_bytes().to_vec()))
            }
            _ => None,
        })
        .expect("the export answers with the file")
}

/// The board reaches the serializer: an element on the board is an element in
/// the file, at the coordinates it holds (`TOILE-IO-021`).
#[test]
fn the_board_exports_as_an_svg_document() {
    let mut st = board_with_a_rect();
    let (name, data) = exported(&mut st);
    let svg = String::from_utf8(data).expect("the document is text");
    assert_eq!(name, "board.svg");
    assert!(svg.starts_with("<svg "), "a standalone document: {svg}");
    assert!(
        svg.contains("<rect x=\"10\" y=\"20\" width=\"30\" height=\"40\""),
        "the rect leaves at its own place: {svg}"
    );
}

/// Covers `TOILE-IO-025`: each connector on the board is named in the
/// report, and the two shapes it joins still leave.
#[test]
fn a_connector_is_named_in_the_report() {
    use crate::logic::document::values::{Anchor, EndCaps, PathType};

    let mut st = ToileState::new();
    let ids: Vec<_> = [0.0, 100.0]
        .into_iter()
        .map(|x| {
            st.handle_command(ToileCommand::CreateElement {
                kind: ElementKind::Shape(ShapeKind::Rect),
                at: Point::new(x, 0.0),
                size: Size::new(30.0, 30.0),
                content: InitContent::None,
                fill: None,
                correlate: None,
            })
            .display
            .into_iter()
            .find_map(|e| match e {
                ToileEvent::ElementCreated { id, .. } => Some(id),
                _ => None,
            })
            .expect("a minted id")
        })
        .collect();
    st.handle_command(ToileCommand::CreateConnector {
        from: ids[0].clone(),
        from_anch: Anchor::Right,
        to: ids[1].clone(),
        to_anch: Anchor::Left,
        path_type: PathType::Straight,
        arrows: EndCaps {
            start: crate::message::Cap::Plain,
            end: crate::message::Cap::Arrow,
        },
    });

    let out = st.handle_command(ToileCommand::Interop(InteropRequest::Export(
        ToileExport::Svg,
    )));
    let Some(ToileEvent::Interop(InteropAnswer::ExportReady { file, report })) =
        out.display.first()
    else {
        panic!("the export answers with the file: {:?}", out.display);
    };
    assert_eq!(report.entries().len(), 1, "{report:?}");
    assert_eq!(
        report
            .count(ToileConstruct::Connector, Outcome::Dropped)
            .get(),
        1,
        "{report:?}"
    );
    let svg = String::from_utf8(file.data.as_bytes().to_vec()).expect("the document is text");
    assert_eq!(svg.matches("<rect").count(), 2, "{svg}");
}

/// Reading the board twice yields the same bytes, and leaves the board as it
/// was (`TOILE-IO-004`, `TOILE-IO-024`).
#[test]
fn exporting_twice_yields_the_same_bytes_and_changes_nothing() {
    let mut st = board_with_a_rect();
    let before = st.element_count();
    let (_, first) = exported(&mut st);
    let (_, second) = exported(&mut st);
    assert_eq!(first, second);
    assert_eq!(st.element_count(), before);
}

/// The deck reaches the PDF serializer and comes back as a document
/// (`TOILE-IO-029`). The bytes are opaque here, because `logic::interop`
/// covers the page walk. This test holds the seam instead: a live board, the
/// real font faces, and a file at the end of it.
#[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
#[test]
fn the_deck_exports_as_a_pdf_document() {
    let st = board_with_a_rect();
    let mut fonts = ambre_draw::FontContext::default();
    let pdf = st
        .export_pdf_document(Default::default(), &mut fonts, &host_converter())
        .expect("a board with content renders");
    let pdf = pdf.as_bytes();
    assert!(pdf.starts_with(b"%PDF-"), "a PDF header: {:?}", &pdf[..8]);
}

/// A PDF export writes nothing: the oplog's version vector is the same after
/// it, so no delta can leave for a peer (`PDF-016`). The receiver is shared,
/// but the `LoroDoc` mutates through one, so the type does not hold this.
#[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
#[test]
fn a_pdf_export_leaves_the_oplog_unchanged() {
    let st = board_with_a_rect();
    let before = st.doc.oplog_vv();
    let mut fonts = ambre_draw::FontContext::default();
    st.export_pdf_document(Default::default(), &mut fonts, &host_converter())
        .expect("a board with content renders");
    assert_eq!(st.doc.oplog_vv(), before, "the export wrote to the board");
    assert_eq!(st.doc.state_vv(), before);
}

/// A board holding one text element whose body is `body`.
#[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
fn board_with_text(body: &str) -> ToileState {
    let mut st = ToileState::new();
    st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Text,
        at: Point::new(10.0, 20.0),
        size: Size::new(300.0, 80.0),
        content: InitContent::Text(body.into()),
        fill: None,
        correlate: None,
    });
    st
}

/// A sealed context holding the shipped faces in `files`, as the Logic
/// thread holds what the UI thread delivered to it.
#[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
fn held_faces(files: &[&str]) -> ambre_draw::FontContext {
    let mut font_cx = ambre_draw::sealed_font_context();
    for file in files {
        ambre_draw::register_face(
            &mut font_cx,
            &ambre_draw::FontFace::new(ambre_core::Payload::new(shipped_face(file))),
        );
    }
    font_cx
}

/// The bytes of one face the application ships.
#[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
fn shipped_face(file: &str) -> Vec<u8> {
    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    std::fs::read(format!("{DIR}{file}")).expect("the workspace ships the face")
}

/// The deck of `st`, recorded one page per step as the Logic thread
/// records it.
#[cfg(feature = "pdf")]
fn recorded(
    st: &ToileState,
    font_cx: &mut ambre_draw::FontContext,
) -> ambre_draw::list::PrintDocument {
    let mut recording = st
        .record_deck(Default::default())
        .expect("the board records");
    while !recording.is_recorded() {
        recording.record_next(st, font_cx);
    }
    recording.into_document()
}

/// The glyph ids of every run of `document` whose text holds `c`, each
/// with the bytes of the face the run draws in.
#[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
fn runs_holding(document: &ambre_draw::list::PrintDocument, c: char) -> Vec<(Vec<u8>, Vec<usize>)> {
    document
        .pages
        .iter()
        .flatten()
        .filter_map(|op| match op {
            ambre_draw::list::DrawOp::Glyphs {
                face, glyphs, text, ..
            } if text.contains(c) => Some((
                document.face(*face)?.bytes.as_bytes().to_vec(),
                glyphs.iter().map(|g| g.id.to_usize()).collect(),
            )),
            _ => None,
        })
        .collect()
}

/// An export over a text no held face covers arms no fetch, at each
/// export, and draws the missing glyph of a held face (`PDF-019`).
///
/// The thread's count of armed fetches is the spy. The export runs on the
/// calling thread, so the count reads what it armed. A fetching cache
/// meeting the same text on the same thread is the control.
// The count of armed fetches is a host hook of `ambre-canvas`.
#[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
#[test]
fn an_export_arms_no_fetch_for_a_face_the_thread_lacks() {
    let armed = ambre_canvas::fonts::fetches_armed_on_this_thread;
    let st = board_with_text("\u{4e2d}\u{6587}");
    let mut font_cx = held_faces(&["NotoSans-Regular.ttf"]);
    let before = armed();
    for _ in 0..2 {
        let pdf = st
            .export_pdf_document(Default::default(), &mut font_cx, &host_converter())
            .expect("a text no face covers still exports");
        assert!(pdf.as_bytes().starts_with(b"%PDF-"));
        assert_eq!(armed(), before, "the export armed a fetch");
    }
    let document = recorded(&st, &mut font_cx);
    let runs = runs_holding(&document, '\u{4e2d}');
    assert!(!runs.is_empty(), "the text drew no run");
    assert!(
        runs.iter().all(|(_, ids)| ids.iter().all(|&id| id == 0)),
        "a codepoint no held face covers draws the missing glyph: {runs:?}"
    );
    assert_eq!(armed(), before);

    ambre_canvas::TextCache::new().get_or_build(
        &mut font_cx,
        "\u{4e2d}\u{6587}",
        ambre_canvas::Look::body(
            ambre_core::Px::<ambre_core::View>::new(14.0),
            ambre_core::Px::<ambre_core::View>::new(200.0),
        ),
    );
    assert_eq!(armed(), before.incremented(), "the spy counts a fetch");
}

/// An export draws a script in the face the thread holds for it, and
/// arms no fetch for it either (`PDF-019`).
// The count of armed fetches is a host hook of `ambre-canvas`.
#[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
#[test]
fn an_export_draws_a_script_in_the_face_the_thread_holds() {
    let armed = ambre_canvas::fonts::fetches_armed_on_this_thread;
    let st = board_with_text("\u{4e2d}\u{6587}");
    let mut font_cx = held_faces(&["NotoSans-Regular.ttf", "NotoSansSC-Regular.otf"]);
    let before = armed();
    let document = recorded(&st, &mut font_cx);
    let runs = runs_holding(&document, '\u{4e2d}');
    let cjk = shipped_face("NotoSansSC-Regular.otf");
    assert!(!runs.is_empty(), "the text drew no run");
    for (face, ids) in &runs {
        assert!(face == &cjk, "the run is not in the held CJK face");
        assert!(
            !ids.is_empty() && !ids.contains(&0),
            "the run drew tofu: {ids:?}"
        );
    }
    assert_eq!(armed(), before, "the export armed a fetch");
}

/// `TOILE-IO-048`: a board with nothing on it has no page to draw. The
/// caller turns the refusal into a message rather than handing the user an
/// empty file.
#[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
#[test]
fn an_empty_board_has_no_pdf_to_export() {
    let st = ToileState::new();
    let mut fonts = ambre_draw::FontContext::default();
    assert!(matches!(
        st.export_pdf_document(Default::default(), &mut fonts, &host_converter()),
        Err(crate::logic::interop::PdfExportError::Empty)
    ));
}

/// A deck of `n` slides side by side, each frame holding one rect.
#[cfg(feature = "pdf")]
fn deck(n: usize) -> ToileState {
    let mut st = ToileState::with_peer(ambre_core::PeerId::new(1));
    let mut order = Vec::new();
    for i in 0..n {
        let x = i as f64 * 400.0;
        let out = st.handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Frame,
            at: Point::new(x, 0.0),
            size: Size::new(320.0, 180.0),
            content: InitContent::None,
            fill: None,
            correlate: None,
        });
        let id = out
            .display
            .into_iter()
            .find_map(|e| match e {
                ToileEvent::ElementCreated { id, .. } => Some(id),
                _ => None,
            })
            .expect("a create names its element");
        order.push(st.frame(&id).expect("a frame"));
        st.handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Shape(ShapeKind::Rect),
            at: Point::new(x + 20.0, 20.0),
            size: Size::new(100.0, 60.0),
            content: InitContent::None,
            fill: None,
            correlate: None,
        });
    }
    st.handle_command(ToileCommand::SetSlideOrder { order });
    st
}

/// Create `kind` at `at`, sized `size`, holding `content`: its id.
#[cfg(feature = "pdf")]
fn placed(
    st: &mut ToileState,
    kind: ElementKind,
    at: Point,
    size: Size,
    content: InitContent,
) -> ambre_core::id::Id<ambre_core::id::Element> {
    st.handle_command(ToileCommand::CreateElement {
        kind,
        at,
        size,
        content,
        fill: None,
        correlate: None,
    })
    .display
    .into_iter()
    .find_map(|e| match e {
        ToileEvent::ElementCreated { id, .. } => Some(id),
        _ => None,
    })
    .expect("a minted id")
}

/// The addresses a deck export of `st` asks the stored files of.
#[cfg(feature = "pdf")]
fn fetched(st: &ToileState) -> Vec<ambre_core::Validated<ambre_core::ContentHash>> {
    st.record_deck(crate::logic::interop::PageSize::default())
        .expect("the deck has a page")
        .fetch_full()
        .into_iter()
        .filter_map(|request| match request {
            crate::logic::command::ToileRequest::DownloadMedia { content_hash, .. } => {
                Some(content_hash)
            }
            _ => None,
        })
        .collect()
}

/// `TOILE-IO-099`: the request lists its pictures off the picture cache,
/// and the cache follows every path that writes an image. A local birth,
/// a peer's snapshot, a peer's delete and its undo each move it. A
/// picture no camera sees is not fetched.
#[cfg(feature = "pdf")]
#[test]
fn the_request_lists_the_pictures_the_cache_holds() {
    let hash = |c: &str| {
        ambre_core::Validated::<ambre_core::ContentHash>::parse(c.repeat(64)).expect("a hash")
    };
    let image = |h| InitContent::Image(crate::logic::command::MediaRef::Stored(h));
    let mut a = ToileState::new();
    let frame = placed(
        &mut a,
        ElementKind::Frame,
        Point::ZERO,
        Size::new(400.0, 300.0),
        InitContent::None,
    );
    let order = vec![a.frame(&frame).expect("a frame")];
    a.handle_command(ToileCommand::SetSlideOrder { order });
    let seen = placed(
        &mut a,
        ElementKind::Image,
        Point::new(20.0, 20.0),
        Size::new(60.0, 40.0),
        image(hash("a")),
    );
    placed(
        &mut a,
        ElementKind::Image,
        Point::new(9_000.0, 9_000.0),
        Size::new(60.0, 40.0),
        image(hash("b")),
    );
    assert_eq!(fetched(&a), [hash("a")], "the slide sees one picture");

    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());
    assert_eq!(fetched(&b), [hash("a")], "a peer rebuilds the same list");

    let out = a.handle_command(ToileCommand::DeleteElements { ids: vec![seen] });
    b.apply_remote(&out.update.expect("a delete writes the board"));
    assert!(fetched(&b).is_empty(), "a peer's delete drops the picture");

    let out = a.handle_command(ToileCommand::Undo);
    b.apply_remote(&out.update.expect("the undo writes the board"));
    assert_eq!(fetched(&a), [hash("a")], "the undo brings it back");
    assert_eq!(fetched(&b), [hash("a")], "and the peer sees it again");
}

/// `TOILE-IO-099`: a recording takes one page per step and says how far
/// it got after each. It ends on the document one call records.
#[cfg(feature = "pdf")]
#[test]
fn a_deck_records_one_page_per_step() {
    let st = deck(3);
    let mut fonts = ambre_draw::FontContext::default();
    let mut recording = st.record_deck(Default::default()).expect("three pages");
    let mut seen = Vec::new();
    while !recording.is_recorded() {
        recording.record_next(&st, &mut fonts);
        let progress = recording.progress();
        seen.push((progress.done().get(), progress.total().get()));
    }
    assert_eq!(seen, vec![(1, 3), (2, 3), (3, 3)]);
    let stepped = recording.into_document();
    assert_eq!(stepped.pages.len(), 3, "one page per slide");
    let whole = crate::logic::interop::record_pdf(
        &st.pdf_pages(Default::default()),
        Default::default(),
        ambre_canvas::Theme::Light.palette(),
        &mut fonts,
        &mut ambre_canvas::TextCache::new(),
        &st.decoded_media(),
    )
    .expect("three pages");
    assert_eq!(stepped, whole, "the steps record what one call records");
}

/// `TOILE-IO-133`: an edit made while a recording runs reaches the board
/// and no page of the file. The file is the deck as it stood at the
/// request.
#[cfg(feature = "pdf")]
#[test]
fn an_edit_mid_export_reaches_the_board_and_no_page() {
    let mut st = deck(2);
    let mut fonts = ambre_draw::FontContext::default();
    let asked = st.record_deck(Default::default()).expect("two pages");
    let before = st.element_count();
    let mut recording = asked;
    recording.record_next(&st, &mut fonts);
    // A shape dropped on the second slide, between the two pages.
    st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::new(500.0, 100.0),
        size: Size::new(50.0, 50.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    assert!(st.element_count() > before, "the edit landed on the board");
    recording.record_next(&st, &mut fonts);
    assert!(recording.is_recorded());
    let mid_export = recording.into_document();
    let record_now = |st: &ToileState, fonts: &mut ambre_draw::FontContext| {
        let mut recording = st.record_deck(Default::default()).expect("two pages");
        while !recording.is_recorded() {
            recording.record_next(st, fonts);
        }
        recording.into_document()
    };
    let after_edit = record_now(&st, &mut fonts);
    assert_ne!(
        mid_export.pages.get(1),
        after_edit.pages.get(1),
        "the edit changes the second slide"
    );
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        mid_export,
        record_now(&st, &mut fonts),
        "the file is the deck as asked"
    );
}

/// `TOILE-IO-133`: a peer's delta merged while a recording runs reaches
/// the board and no page. The pages after it come from a copy of the
/// board at the version of the request.
#[cfg(feature = "pdf")]
#[test]
fn a_remote_delta_mid_export_reaches_the_board_and_no_page() {
    let mut st = deck(2);
    let mut peer = ToileState::with_peer(ambre_core::PeerId::new(2));
    peer.import_snapshot(&st.export_snapshot())
        .expect("the peer opens the board");
    let mut fonts = ambre_draw::FontContext::default();
    let as_asked = recorded(&st, &mut fonts);
    let mut recording = st.record_deck(Default::default()).expect("two pages");
    recording.record_next(&st, &mut fonts);
    // The peer drops a shape on the second slide, between the two pages.
    let delta = peer
        .handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Shape(ShapeKind::Rect),
            at: Point::new(500.0, 100.0),
            size: Size::new(50.0, 50.0),
            content: InitContent::None,
            fill: None,
            correlate: None,
        })
        .update
        .expect("the drop writes the board");
    let before = st.element_count();
    st.apply_remote(&delta);
    assert!(
        st.element_count() > before,
        "the delta merged into the board"
    );
    recording.record_next(&st, &mut fonts);
    assert!(recording.is_recorded());
    assert_ne!(
        recorded(&st, &mut fonts).pages.get(1),
        as_asked.pages.get(1),
        "the delta changes the second slide"
    );
    assert_eq!(
        recording.into_document(),
        as_asked,
        "the file is the deck as asked"
    );
}

/// An empty board still answers with a file: a gesture that produces nothing
/// leaves the user unable to tell it arrived.
#[test]
fn an_empty_board_exports_an_empty_document() {
    let mut st = ToileState::new();
    let (_, data) = exported(&mut st);
    let svg = String::from_utf8(data).expect("the document is text");
    assert!(svg.starts_with("<svg "), "{svg}");
    assert!(svg.ends_with("</svg>\n"), "{svg}");
}

/// Store `thumb` as the thumbnail of the media address `hash` of `st`.
fn store_thumbnail(st: &ToileState, hash: &str, thumb: Vec<u8>) {
    use super::super::names::{Fields, MediaKey, Root};
    use ambre_core::crdt::CrdtName as _;
    let entry = st
        .doc
        .get_map(Root::Media.as_str())
        .insert_container(hash, loro::LoroMap::new())
        .map(Fields::<MediaKey>::new)
        .expect("a media entry");
    entry.insert(MediaKey::Thumb, thumb).expect("a thumbnail");
    st.doc.commit();
}

/// `TOILE-IO-205`, audit `W469`: an export writes the pixels the board
/// decoded, encoded again. Bytes a peer appended to a thumbnail never leave,
/// and bytes the board shows as a placeholder leave as no picture.
#[test]
fn an_export_writes_the_thumbnail_the_board_decoded() {
    let st = ToileState::new();
    let picture = image::RgbaImage::from_pixel(2, 2, image::Rgba([10, 20, 30, 255]));
    let mut png = Vec::new();
    picture
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a PNG");
    let mut smuggled = png.clone();
    smuggled.extend_from_slice(b"SMUGGLED");
    let (kept, broken) = ("b2b0ffee".repeat(8), "deadbeef".repeat(8));
    store_thumbnail(&st, &kept, smuggled);
    store_thumbnail(&st, &broken, b"not a picture".to_vec());
    let hash =
        |text: &str| ambre_core::Validated::<ambre_core::ContentHash>::parse(text).expect("a hash");
    let written = st.export_thumbnail(&hash(&kept)).expect("a thumbnail");
    assert!(
        !written
            .as_bytes()
            .windows(8)
            .any(|bytes| bytes == b"SMUGGLED"),
        "no appended byte leaves"
    );
    let back = image::load_from_memory(written.as_bytes())
        .expect("a PNG")
        .to_rgba8();
    assert_eq!(back, picture, "the pixels the board decoded leave");
    assert!(st.export_thumbnail(&hash(&broken)).is_none());
}

/// A board of one chart at (40, 20), 480 by 320, turned by a quarter. Two
/// series give it a legend.
#[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
fn charted() -> ToileState {
    use ambre_chart::FileCell;
    use ambre_core::{Bounded, Validated};
    let word = |word: &str| FileCell::Text(Validated::new(word.to_owned()));
    let number = |value| FileCell::Number(Bounded::new(value).expect("a finite number"));
    let mut content = crate::message::ChartContent {
        cells: vec![
            vec![FileCell::Empty, word("Paper & ink"), word("Glue")],
            vec![word("North"), number(3.0), number(1.0)],
            vec![word("South"), number(5.0), number(2.0)],
        ],
        description: Validated::new("Two <regions>".to_owned()),
        ..crate::message::ChartContent::default()
    };
    content.choices.look.title = Some(Validated::new("Sales".to_owned()));
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Chart,
        at: Point::new(40.0, 20.0),
        size: Size::new(480.0, 320.0),
        content: InitContent::Chart(Box::new(content)),
        fill: None,
        correlate: None,
    });
    let id = out.display.into_iter().find_map(|event| match event {
        ToileEvent::ElementCreated { id, .. } => Some(id),
        _ => None,
    });
    st.handle_command(ToileCommand::RotateElement {
        id: id.expect("the chart is made"),
        radians: ambre_core::Radians::new(std::f64::consts::FRAC_PI_2),
    });
    st
}

/// `TOILE-IO-226`: a chart leaves in an SVG as the shapes and the letters the
/// board draws, turned with it, and the report names no loss. Two exports of
/// one board are the same bytes.
#[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
#[test]
fn a_chart_leaves_as_shapes_and_letters() {
    let st = charted();
    let mut fonts = ambre_draw::testing::shipped_font_context();
    let export = st
        .svg_of_board(Some(&mut fonts))
        .expect("the faces are held");
    let svg = &export.document;
    assert_eq!(export.report.entries(), &[], "{svg}");
    assert!(
        svg.contains("<g transform=\"rotate(90 280 180)\"><title>Two &lt;regions&gt;</title>"),
        "{svg}"
    );
    for word in ["Sales", "North", "South", "Paper &amp; ink"] {
        assert!(svg.contains(&format!(">{word}</text>")), "{word}: {svg}");
    }
    // The width of a word covers its letters, never its last one alone.
    let north = svg.split("<text").find(|text| text.contains(">North<"));
    let measure = |name: &str| {
        let (_, rest) = north?.split_once(&format!(" {name}=\""))?;
        rest.split('"').next()?.parse::<f64>().ok()
    };
    let (width, size) = (measure("textLength"), measure("font-size"));
    let letters = width.expect("a width") / size.expect("a size");
    assert!((2.0..4.0).contains(&letters), "{letters}: {svg}");
    // The title alone is bold, as the board draws it.
    let bold: Vec<&str> = svg
        .split("<text")
        .filter(|text| text.contains("font-weight=\"bold\""))
        .collect();
    assert!(bold.len() == 1 && bold[0].contains(">Sales<"), "{bold:?}");
    assert!(svg.contains("fill=\"#257de0\""), "the colour of a series");
    let again = st
        .svg_of_board(Some(&mut fonts))
        .expect("the faces are held");
    assert_eq!(again.document, export.document);
}

/// `TOILE-IO-226`: a board with a chart and no face to draw its letters
/// refuses by name, and writes no file that lacks them.
#[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
#[test]
fn a_chart_waits_for_its_faces() {
    let st = charted();
    for outcome in [
        st.export_svg_document(None),
        st.export_showcase_document(None),
    ] {
        let answered = outcome.display.iter().any(|event| {
            matches!(
                event,
                ToileEvent::Interop(InteropAnswer::Failed(failure))
                    if failure.error == ambre_bus::interop::InteropError::Stopped(
                        ambre_core::StopCause::FontsLoading
                    )
            )
        });
        assert!(answered, "{:?}", outcome.display);
    }
}
