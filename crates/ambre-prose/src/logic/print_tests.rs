use super::*;
use crate::logic::gestures;
use crate::logic::outcome::ProseOutcome;
use crate::message::ProseEvent;
use crate::message::{BlockId, BlockInit, CrossRefKind, HeadingLevel, ProseCommand};
use crate::message::{ExportFormat, TocNumbering};
use crate::ui::tests::append;
use ambre_bus::interop::InteropAnswer;
use ambre_bus::interop::InteropRequest;
use ambre_client_core::FileBytes;
use ambre_convert::Converter;
use ambre_core::Payload;

/// A document on the faces the application ships.
fn state() -> ProseState {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    state
}

fn pdf_command(language: DocumentLocale) -> ProseCommand {
    ProseCommand::Interop(InteropRequest::Export(ExportFormat::Pdf(PdfExport {
        language,
    })))
}

/// The file a whole export answers, through the PDF engine the host
/// links in place.
fn export(state: &mut ProseState, language: DocumentLocale) -> Payload<FileBytes> {
    let outcome = state.handle_converted_in_family(pdf_command(language));
    file_of(&outcome).unwrap_or_else(|| panic!("no file: {:?}", outcome.display))
}

fn file_of(outcome: &ProseOutcome) -> Option<Payload<FileBytes>> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Interop(InteropAnswer::ExportReady { file, .. }) => Some(file.data.clone()),
        _ => None,
    })
}

fn parsed(bytes: &Payload<FileBytes>) -> lopdf::Document {
    lopdf::Document::load_mem(bytes.as_bytes()).expect("the file parses")
}

/// The text of each page of the file, its spaces dropped.
fn page_texts(bytes: &Payload<FileBytes>) -> Vec<String> {
    pdf_extract::extract_text_from_mem_by_pages(bytes.as_bytes())
        .expect("the file reads")
        .iter()
        .map(|page| page.split_whitespace().collect())
        .collect()
}

/// `count` paragraphs, each opening on its own marker word and long
/// enough to wrap.
fn paragraphs(state: &mut ProseState, count: usize) -> Vec<(BlockId, String)> {
    let filler = " the quick brown fox jumps over the lazy dog".repeat(6);
    (0..count)
        .map(|index| {
            let marker = format!("marker{index:03}");
            let block = append(state, BlockInit::Paragraph, &format!("{marker}{filler}"));
            (block, marker)
        })
        .collect()
}

/// The page the layout starts `block` on.
fn page_of(state: &mut ProseState, block: BlockId) -> Pos<Page> {
    let id = crate::logic::outcome::tree_id(block);
    state
        .paginate(&[])
        .blocks
        .iter()
        .find(|placed| placed.block_id == id)
        .map(|placed| placed.page_start)
        .expect("the block is placed")
}

/// `ARCH-124`: the pages are drawn in slices, then the export owes the
/// converter thread the write of the file. No slice answers the file:
/// the answer of the thread hands it over, and a module that did not
/// run fails it.
#[test]
fn the_last_page_owes_its_write_to_the_converter_thread() {
    use crate::logic::FileWork;
    use ambre_convert::{Conversion, ConvertError};
    let mut state = state();
    let _ = paragraphs(&mut state, 40);
    let _ = state.paginate(&[]);
    let converter = Converter::load(
        ambre_core::ConverterFamily::Pdf,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the engine");
    let mut outcomes =
        vec![state.handle_conversion(pdf_command(DocumentLocale::NONE), Ok(&converter))];
    while state.has_pending_work() {
        outcomes.push(state.resume_conversion());
    }
    assert!(
        outcomes.iter().all(|outcome| file_of(outcome).is_none()),
        "no slice answers the file"
    );
    let requests = state.take_file_requests();
    let [(ticket, conversion)] = requests.as_slice() else {
        panic!("one write is owed: {}", requests.len());
    };
    assert!(matches!(conversion, Conversion::WritePdf { .. }));
    assert_eq!(state.file_work(*ticket), Some(FileWork::Write));
    let written = state
        .handle_file_converted(*ticket, converter.convert(conversion))
        .expect("the ticket is the document's own");
    let file = file_of(&written).expect("the answer is the file");
    assert!(file.as_bytes().starts_with(b"%PDF-"), "a PDF header");
    let _ = state.handle_conversion(pdf_command(DocumentLocale::NONE), Ok(&converter));
    while state.has_pending_work() {
        let _ = state.resume_conversion();
    }
    let [(lost, _)] = state.take_file_requests()[..] else {
        panic!("one write is owed");
    };
    let failed = state
        .handle_file_converted(lost, Err(ConvertError::Absent))
        .expect("the ticket is the document's own");
    assert!(matches!(
        failed.display.as_slice(),
        [ProseEvent::Interop(InteropAnswer::Failed(_))]
    ));
}

/// `PROSE-IO-029`, `PDF-009`: the file holds the pages the layout holds,
/// at the document's paper size. Each page holds the paragraphs the
/// layout starts on it, and none other.
#[test]
fn a_pdf_page_carries_the_pages_the_screen_shows() {
    let mut state = state();
    let blocks = paragraphs(&mut state, 40);
    let layout = state.paginate(&[]).clone();
    assert!(
        layout.page_count.to_usize() >= 3,
        "the document spans pages"
    );
    let bytes = export(&mut state, DocumentLocale::NONE);
    let file = parsed(&bytes);
    assert_eq!(file.get_pages().len(), layout.page_count.to_usize());
    let page = *file.get_pages().values().next().expect("a page");
    let media = file
        .get_dictionary(page)
        .and_then(|page| page.get(b"MediaBox"))
        .and_then(lopdf::Object::as_array)
        .expect("a media box")
        .iter()
        .map(|n| n.as_float().expect("a number"))
        .collect::<Vec<_>>();
    let points = |px: Px<Doc>| px.to_pt().get();
    assert!(
        (media[2] - points(layout.first_part.sheet.page_width)).abs() < 0.01,
        "{media:?}"
    );
    assert!(
        (media[3] - points(layout.first_part.sheet.page_height)).abs() < 0.01,
        "{media:?}"
    );
    let texts = page_texts(&bytes);
    for (block, marker) in &blocks {
        let on = page_of(&mut state, *block).to_usize();
        for (index, text) in texts.iter().enumerate() {
            assert_eq!(
                text.contains(marker.as_str()),
                on == index,
                "{marker} is laid out on page {on}, read on page {index}"
            );
        }
    }
}

/// `PROSE-IO-131`: a paragraph cut at the foot of a page reads once in the
/// file. Each page holds the words of the lines it shows, and no word of the
/// lines the other page shows.
#[test]
fn a_paragraph_cut_at_a_page_foot_reads_once_in_the_file() {
    let mut state = state();
    let words: Vec<String> = (0..1_500).map(|n| format!("w{n:04}")).collect();
    let block = append(&mut state, BlockInit::Paragraph, &words.join(" "));
    let id = crate::logic::outcome::tree_id(block);
    let layout = state.paginate(&[]).clone();
    let cuts = layout
        .blocks
        .iter()
        .find(|placed| placed.block_id == id)
        .map_or(0, |placed| placed.split_points.len());
    assert!(cuts >= 1, "the paragraph spans pages");
    let texts = page_texts(&export(&mut state, DocumentLocale::NONE));
    assert_eq!(texts.concat(), words.concat(), "each word reads once");
    assert!(
        texts.iter().take(cuts + 1).all(|text| text.contains('w')),
        "each page shows some of it"
    );
}

/// The annotations of every page: the page it sits on, the URI it
/// opens or the page its destination names.
fn links(file: &lopdf::Document) -> Vec<(usize, Option<String>, Option<usize>)> {
    let pages: Vec<lopdf::ObjectId> = file.get_pages().values().copied().collect();
    let deref = |object: &lopdf::Object| match object {
        lopdf::Object::Reference(id) => file.get_object(*id).ok().cloned(),
        other => Some(other.clone()),
    };
    let mut out = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        for annotation in file.get_page_annotations(*page).unwrap_or_default() {
            let uri = annotation
                .get(b"A")
                .ok()
                .and_then(deref)
                .and_then(|action| action.as_dict().ok().cloned())
                .and_then(|action| {
                    let uri = action.get(b"URI").ok()?.as_str().ok()?.to_vec();
                    Some(String::from_utf8_lossy(&uri).into_owned())
                });
            let destination = annotation
                .get(b"Dest")
                .ok()
                .and_then(deref)
                .and_then(|dest| dest.as_array().ok().cloned())
                .and_then(|dest| dest.first()?.as_reference().ok())
                .and_then(|target| pages.iter().position(|page| *page == target));
            out.push((index, uri, destination));
        }
    }
    out
}

/// `PROSE-IO-031`: a table-of-contents entry and a cross reference lead
/// to the page of their heading, and an address opens. An address a
/// reader may not open is no link in the file.
#[test]
fn every_link_the_document_carries_reaches_the_file_live() {
    let mut state = state();
    let first = *state.root_blocks().first().expect("a root block");
    state.handle_command(ProseCommand::InsertToc {
        parent_id: None,
        after_id: Some(first),
        max_level: HeadingLevel::H2,
        numbered: TocNumbering::default(),
    });
    let source = append(&mut state, BlockInit::Paragraph, "See the site, or here.");
    let unsafe_link = append(&mut state, BlockInit::Paragraph, "Run this script now.");
    let _ = paragraphs(&mut state, 30);
    let heading = append(
        &mut state,
        BlockInit::Heading {
            level: HeadingLevel::H1,
        },
        "Details",
    );
    for (block, end, url) in [
        (source, 12, "https://example.org/"),
        (unsafe_link, 15, "javascript:alert(1)"),
    ] {
        state.handle_command(gestures::mark(
            block,
            Span::<DocChar>::new(Pos::<DocChar>::new(4), Pos::<DocChar>::new(end)),
            "a".into(),
            Some(crate::logic::document::mark::test_value(url)),
        ));
    }
    state.handle_command(ProseCommand::InsertCrossRef {
        block_id: source,
        pos: Pos::<DocChar>::new(21),
        target: crate::message::CrossRefTarget::Block(heading),
        kind: CrossRefKind::PageNumber,
    });
    let target = page_of(&mut state, heading).to_usize();
    assert!(target > 0, "the heading sits past the first page");
    let found = links(&parsed(&export(&mut state, DocumentLocale::NONE)));
    let addresses: Vec<&str> = found.iter().filter_map(|l| l.1.as_deref()).collect();
    assert_eq!(addresses, ["https://example.org/"], "{found:?}");
    let inside: Vec<usize> = found.iter().filter_map(|l| l.2).collect();
    assert_eq!(
        inside,
        [target, target],
        "the entry and the reference: {found:?}"
    );
}

/// The language the catalog of an exported file declares.
fn language(bytes: &Payload<FileBytes>) -> Option<String> {
    let file = parsed(bytes);
    let lang = file
        .catalog()
        .ok()?
        .get(b"Lang")
        .ok()?
        .as_str()
        .ok()?
        .to_vec();
    Some(String::from_utf8_lossy(&lang).into_owned())
}

fn locale(tag: &str) -> DocumentLocale {
    DocumentLocale::parse(tag).expect("a tag")
}

/// `PROSE-IO-032`: the request's language wins, the document's stands
/// in for a request that names none.
#[test]
fn the_file_takes_its_language_from_the_request_then_the_document() {
    let mut state = state();
    let _ = paragraphs(&mut state, 1);
    state.handle_command(ProseCommand::SetDocumentLocale {
        locale: locale("de-CH"),
    });
    assert_eq!(
        language(&export(&mut state, locale("fr-CA"))).as_deref(),
        Some("fr-CA")
    );
    assert_eq!(
        language(&export(&mut state, DocumentLocale::NONE)).as_deref(),
        Some("de-CH")
    );
}

/// `PROSE-IO-035`: with no language named anywhere, the file declares
/// none.
#[test]
fn a_file_with_no_language_named_declares_none() {
    let mut state = state();
    let _ = paragraphs(&mut state, 1);
    assert_eq!(language(&export(&mut state, DocumentLocale::NONE)), None);
}

/// `PROSE-112`: a layout that measured a script with no face hands out
/// no page number, so the export refuses with the reason.
#[test]
fn a_layout_missing_a_script_exports_no_file() {
    let mut state = state();
    let _ = append(
        &mut state,
        BlockInit::Paragraph,
        &"\u{4e00}\u{4e8c}\u{4e09}".repeat(20),
    );
    assert!(!state.paginate(&[]).missing_scripts.is_empty());
    let outcome = state.handle_converted_in_family(pdf_command(DocumentLocale::NONE));
    assert_eq!(file_of(&outcome), None);
    assert!(
        outcome
            .display
            .iter()
            .any(|event| matches!(event, ProseEvent::Interop(InteropAnswer::Failed { .. })))
    );
}

/// `PDF-011`: two exports of one document are the same bytes, and so are
/// the exports of two peers holding the same faces. A peer holding no
/// face is the control: it writes another file.
#[test]
fn two_peers_holding_the_same_faces_export_one_file() {
    let mut alice = state();
    let _ = paragraphs(&mut alice, 12);
    let snapshot = alice
        .document()
        .export(loro::ExportMode::Snapshot)
        .expect("a snapshot");
    let mut bob = state();
    bob.document()
        .import(&snapshot)
        .expect("the snapshot merges");
    let once = export(&mut alice, DocumentLocale::NONE);
    assert_eq!(once, export(&mut alice, DocumentLocale::NONE));
    assert_eq!(once, export(&mut bob, DocumentLocale::NONE));
    let mut bare = ProseState::with_peer(ambre_core::PeerId::new(3)).expect("a document");
    bare.document()
        .import(&snapshot)
        .expect("the snapshot merges");
    let outcome = bare.handle_converted_in_family(pdf_command(DocumentLocale::NONE));
    assert_ne!(file_of(&outcome), Some(once));
}

/// The name of every font the file embeds, read from its font objects.
fn embedded_fonts(bytes: &Payload<FileBytes>) -> Vec<String> {
    parsed(bytes)
        .objects
        .values()
        .filter_map(|object| object.as_dict().ok())
        .filter_map(|dict| dict.get(b"BaseFont").ok())
        .filter_map(|name| name.as_name().ok())
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect()
}

/// `PDF-021`: a body set in Georgia exports once Gelasio is held, and the
/// file embeds Gelasio, never a font it only names. Before the face
/// arrives the export stops, as for a script.
#[test]
fn a_metric_family_exports_with_its_face_embedded() {
    let mut state = state();
    let _ = paragraphs(&mut state, 2);
    crate::logic::document::write_default_font(
        state.document(),
        &ambre_core::FontFamily::from_label("Georgia"),
    )
    .expect("the body font is written");
    let outcome = state.handle_converted_in_family(pdf_command(DocumentLocale::NONE));
    assert_eq!(file_of(&outcome), None, "the export waits for the face");
    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    let face = ambre_draw::LazyFont::Metric(
        ambre_core::MetricFace::Gelasio,
        ambre_draw::MetricStyle::Regular,
    );
    let faces: Vec<ambre_draw::FontFace> = face
        .asset_urls()
        .iter()
        .map(|url| {
            let file = url.as_str().trim_start_matches("/fonts/");
            let bytes = std::fs::read(format!("{DIR}{file}")).expect("a shipped face");
            ambre_draw::FontFace::new(Payload::new(bytes))
        })
        .collect();
    state.load_faces(&faces);
    let file = export(&mut state, DocumentLocale::NONE);
    let fonts = embedded_fonts(&file);
    assert!(
        fonts.iter().any(|name| name.contains("Gelasio")),
        "the file embeds Gelasio: {fonts:?}"
    );
}

/// `PDF-013`: a page holding text, a table and a heading records glyphs
/// and vector rules, and no image.
#[test]
fn a_printed_page_paints_no_image() {
    let mut state = state();
    let _ = paragraphs(&mut state, 2);
    let last = *state.root_blocks().last().expect("a root block");
    state.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(last),
        rows: ambre_core::index::Len::new(2),
        cols: ambre_core::index::Len::new(2),
    });
    let mut job = state
        .print_start(&PdfExport::default(), HashMap::new())
        .expect("the export starts");
    let total = job.total();
    state.print_pages(&mut job, total);
    let (document, _) = job.finish();
    let ops: Vec<&ambre_draw::list::DrawOp> = document.pages.iter().flatten().collect();
    use ambre_draw::list::DrawOp;
    assert!(ops.iter().any(|op| matches!(op, DrawOp::Glyphs { .. })));
    assert!(
        ops.iter()
            .any(|op| matches!(op, DrawOp::StrokeRect { .. } | DrawOp::StrokeLine { .. }))
    );
    assert!(!ops.iter().any(|op| matches!(op, DrawOp::Image { .. })));
    assert!(document.images.is_empty());
}

/// `PDF-017`: no slice of an export answers a delta, and the document's
/// version reads the same after it.
#[test]
fn a_pdf_export_leaves_the_oplog_unchanged() {
    let mut state = state();
    let _ = paragraphs(&mut state, 40);
    let before = state.document().oplog_vv();
    let outcome = state.handle_converted_in_family(pdf_command(DocumentLocale::NONE));
    assert!(file_of(&outcome).is_some());
    assert!(outcome.update.is_none());
    assert_eq!(state.document().oplog_vv(), before);
}

/// `PROSE-IO-037`, `PROSE-IO-039`: an export places nothing again. It
/// leaves the view as it was: the Logic thread has no new layout to hand
/// it, and holds the same runs. The document is long
/// enough that runs far from the view were dropped, so the export shapes
/// them for itself.
#[test]
fn an_export_lays_nothing_out_again_and_leaves_the_view_alone() {
    let mut state = state();
    let _ = paragraphs(&mut state, 400);
    assert!(state.layout_event().is_some(), "the view takes its layout");
    let held = state.runs_held();
    let laid = state.full_layout().cloned().expect("a layout");
    assert!(
        held < Count::of(laid.blocks.len()),
        "runs far from the view are dropped: {held:?} of {} on {:?}",
        laid.blocks.len(),
        laid.page_count
    );
    let _ = export(&mut state, DocumentLocale::NONE);
    assert!(state.layout_event().is_none(), "the view gets nothing new");
    assert_eq!(state.full_layout().map(|l| &l.blocks), Some(&laid.blocks));
    assert_eq!(state.runs_held(), held);
}

/// `PROSE-IO-038`: an edit made while an export runs lands after it: the
/// file holds the document as the export began.
#[test]
fn an_edit_during_an_export_does_not_reach_the_file() {
    let mut state = state();
    let blocks = paragraphs(&mut state, 40);
    let converter = Converter::load(
        ambre_core::ConverterFamily::Pdf,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the engine");
    let first = state.convert_in_place(pdf_command(DocumentLocale::NONE), Ok(&converter));
    assert!(state.has_pending_work(), "the export runs in slices");
    let (last, _) = blocks.last().expect("a paragraph");
    let typed = state.handle_command(ProseCommand::InsertText {
        block_id: *last,
        pos: Pos::<DocChar>::ZERO,
        text: "typedwhilewriting ".to_owned(),
    });
    let mut outcome = state.drained(first);
    outcome.display.extend(typed.display);
    let bytes = file_of(&outcome).expect("the export finished");
    let read: String = page_texts(&bytes).concat();
    assert!(read.contains("marker039"), "the file holds the document");
    assert!(
        !read.contains("typedwhilewriting"),
        "the edit reached the file"
    );
    assert!(
        state
            .text_of(last)
            .is_some_and(|text| text.starts_with("typedwhilewriting"))
    );
}

/// A document of two paragraphs and one picture of `address`, 200 by
/// 100 pixels, between them.
fn with_picture(address: &ambre_core::Validated<ambre_core::ContentHash>) -> ProseState {
    let mut state = state();
    let first = paragraphs(&mut state, 2)[0].0;
    state.insert_picture(
        None,
        Some(first),
        address,
        &ambre_core::Validated::new("a picture"),
        ambre_core::Size::new(ambre_core::Px::new(200.0), ambre_core::Px::new(100.0)),
    );
    state
}

/// Print `state` whole over the pictures `fetched`.
fn printed(
    state: &mut ProseState,
    fetched: HashMap<
        ambre_core::Validated<ambre_core::ContentHash>,
        ambre_core::Payload<ambre_core::MediaBytes>,
    >,
) -> (PrintDocument, ConversionReport) {
    let mut job = state
        .print_start(&PdfExport::default(), fetched)
        .expect("the export starts");
    let total = job.total();
    state.print_pages(&mut job, total);
    job.finish()
}

fn address() -> ambre_core::Validated<ambre_core::ContentHash> {
    ambre_core::Validated::<ambre_core::ContentHash>::parse("d".repeat(64)).expect("a hash")
}

/// `PROSE-IO-107`: a PDF export draws a picture whose bytes came back in
/// the box its page gives it. It draws the stored file, which the written
/// PDF holds as an image.
#[test]
fn a_printed_page_draws_a_fetched_picture() {
    use ambre_draw::list::DrawOp;
    let mut state = with_picture(&address());
    let bytes = crate::logic::tests::png(40, 20);
    let fetched = [(address(), ambre_core::Payload::new(bytes.clone()))]
        .into_iter()
        .collect();
    let (document, report) = printed(&mut state, fetched);
    let dests: Vec<Rect> = document
        .pages
        .iter()
        .flatten()
        .filter_map(|op| match op {
            DrawOp::EncodedImage { dest, .. } => Some(*dest),
            _ => None,
        })
        .collect();
    assert_eq!(
        dests,
        [Rect::new(0.0, 0.0, 1.0, 1.0)],
        "one picture, drawn once"
    );
    assert_eq!(document.encoded.len(), 1);
    assert_eq!(document.encoded[0].bytes.as_bytes(), bytes.as_slice());
    assert!(
        report
            .entries()
            .iter()
            .all(|e| e.outcome != Outcome::Approximated)
    );
    let mut outcome = state.ask_print(
        crate::message::ExportFormat::Pdf(PdfExport::default()),
        document,
        report,
    );
    state.serve_files(&mut outcome);
    let file = file_of(&outcome).expect("a file");
    let pdf = parsed(&file);
    let images = pdf
        .objects
        .values()
        .filter_map(|object| object.as_stream().ok())
        .filter(|stream| {
            stream
                .dict
                .get(b"Subtype")
                .and_then(lopdf::Object::as_name)
                .is_ok_and(|name| name == b"Image")
        })
        .count();
    assert!(images >= 1, "the file holds the picture");
}

/// `PROSE-IO-188`: a PDF draws each picture where the page draws it, for
/// each alignment.
#[test]
fn a_printed_picture_stands_where_its_alignment_puts_it() {
    use crate::message::ImageAlign;
    use ambre_draw::list::DrawOp;
    for align in [
        ImageAlign::Block,
        ImageAlign::Left,
        ImageAlign::Center,
        ImageAlign::Right,
    ] {
        let mut state = with_picture(&address());
        let picture = *state
            .root_blocks()
            .iter()
            .find(|id| state.block_type_of(id) == Some(crate::message::BlockType::Image))
            .expect("a picture");
        state.handle_command(ProseCommand::SetImageAlign {
            block_id: picture,
            align,
        });
        state.load_faces(&crate::logic::layout::fonts::shipped_faces());
        let shaped = state.shaped_layout();
        let page = &shaped.layout;
        let room = page.first_part.sheet.content_width.get() - 200.0;
        let x = page.first_part.sheet.margin_left.get()
            + match align {
                ImageAlign::Block | ImageAlign::Left => 0.0,
                ImageAlign::Center => room / 2.0,
                ImageAlign::Right => room,
            };
        let bytes = crate::logic::tests::png(40, 20);
        let fetched = [(address(), ambre_core::Payload::new(bytes))]
            .into_iter()
            .collect();
        let (document, _) = printed(&mut state, fetched);
        let ops: Vec<&DrawOp> = document.pages.iter().flatten().collect();
        let at = ops
            .iter()
            .position(|op| matches!(op, DrawOp::EncodedImage { .. }))
            .expect("the picture is drawn");
        let Some(DrawOp::PushTransform(place)) = ops.get(at - 1) else {
            panic!("a transform before the picture");
        };
        let left = place.translation().x;
        assert!(
            (left - f64::from(x)).abs() < 0.5,
            "{align:?}: {left}, not {x}"
        );
    }
}

/// `PROSE-FEAT-537`: a PDF lays the text beside a picture as the page does.
#[test]
fn a_printed_text_runs_beside_its_picture() {
    use ambre_draw::list::DrawOp;
    let mut state = with_picture(&address());
    let is_picture = |id: &crate::message::BlockId| {
        state.block_type_of(id) == Some(crate::message::BlockType::Image)
    };
    let picture = state.root_blocks().into_iter().find(is_picture);
    let picture = picture.expect("a picture");
    let text = append(&mut state, BlockInit::Paragraph, "beside");
    state.handle_command(ProseCommand::SetImageWrap {
        block_id: picture,
        wrap: crate::message::ImageWrap::Side,
    });
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let shaped = state.shaped_layout();
    let run = shaped.blocks[&crate::logic::outcome::tree_id(text)].data();
    let (line, _) = run.lines().next().expect("a line");
    let at = line.metrics().inline_min_coord + line.metrics().offset;
    let x = shaped.layout.first_part.sheet.margin_left.get() + at;
    assert!(x > shaped.layout.first_part.sheet.margin_left.get() + 200.0);
    let (document, _) = printed(&mut state, std::collections::HashMap::new());
    let drawn = document.pages.iter().flatten().find_map(|op| match op {
        DrawOp::Glyphs {
            text, transform, ..
        } if text.contains("beside") => Some(transform.translation().x),
        _ => None,
    });
    assert!((drawn.expect("the text is drawn") - f64::from(x)).abs() < 0.5);
}

/// `PROSE-FEAT-328`, `PROSE-IO-107`: a JPEG stored on its side is drawn
/// turned, through the transform its orientation states.
#[test]
fn a_printed_picture_stands_as_it_was_taken() {
    use ambre_draw::list::DrawOp;
    let mut state = with_picture(&address());
    let stored =
        crate::logic::document::picture::stripped(&crate::logic::document::picture::tests::media(
            &crate::logic::document::picture::tests::jpeg_with_metadata(),
        ))
        .expect("a JPEG strips");
    let fetched = [(address(), stored)].into_iter().collect();
    let (document, _) = printed(&mut state, fetched);
    let ops: Vec<&DrawOp> = document.pages.iter().flatten().collect();
    let at = ops
        .iter()
        .position(|op| matches!(op, DrawOp::EncodedImage { .. }))
        .expect("the picture is drawn");
    let Some(DrawOp::PushTransform(turn)) = ops.get(at - 1) else {
        panic!("a transform before the picture");
    };
    let [a, b, c, d, _, _] = turn.as_coeffs();
    assert!(a.abs() < 1e-9 && d.abs() < 1e-9, "a quarter turn: {turn:?}");
    assert!(b > 0.0 && c < 0.0, "clockwise: {turn:?}");
    assert_eq!(document.encoded[0].format, ambre_draw::EncodedFormat::Jpeg);
}

/// `PROSE-IO-008`: a picture whose bytes did not come back is a
/// placeholder on its page and a line in the report.
#[test]
fn a_picture_without_its_bytes_is_a_placeholder_in_the_pdf() {
    use ambre_draw::list::DrawOp;
    let mut state = with_picture(&address());
    let (document, report) = printed(&mut state, HashMap::new());
    assert!(
        !document
            .pages
            .iter()
            .flatten()
            .any(|op| matches!(op, DrawOp::EncodedImage { .. }))
    );
    assert_eq!(
        report
            .count(
                ProseConstruct::Feature(crate::message::UnsupportedFeature::PictureMissing),
                Outcome::Approximated
            )
            .get(),
        1
    );
}

/// The characters of the runs `job` holds for the next page.
fn held_chars(job: &PrintJob) -> Vec<Len<RunChar>> {
    job.shaped
        .iter()
        .filter_map(|(_, run)| Some(run.as_ref()?.data().len()))
        .collect()
}

/// `PROSE-IO-103`: a page far from the view is shaped over slices. Each
/// shapes within its room or one block alone. The slice that draws the
/// page shapes nothing, and a page near the view takes one slice.
#[test]
fn a_far_page_is_shaped_over_slices_then_drawn_alone() {
    let mut state = state();
    let _ = paragraphs(&mut state, 400);
    assert!(state.layout_event().is_some(), "the view takes its layout");
    let mut job = state
        .print_start(&PdfExport::default(), HashMap::new())
        .expect("the export starts");
    let mut slices_per_page = vec![0_usize];
    while job.printed() < job.total() {
        let (printed, before) = (job.printed(), held_chars(&job));
        state.print_slice(&mut job);
        let after = held_chars(&job);
        *slices_per_page.last_mut().expect("a page") += 1;
        if job.printed() > printed {
            assert!(
                after.len() <= before.len(),
                "a drawing slice shapes nothing"
            );
            slices_per_page.push(0);
            continue;
        }
        let shaped = after
            .get(before.len()..)
            .expect("a shaping slice adds runs");
        let chars = shaped
            .iter()
            .fold(Len::<RunChar>::ZERO, |sum, len| sum + *len);
        assert!(!shaped.is_empty(), "a slice shapes or draws");
        assert!(
            shaped.len() == 1 || chars <= PRINT_SHAPE_ROOM,
            "{chars:?} shaped in one slice"
        );
    }
    assert_eq!(slices_per_page.first(), Some(&1), "page 0 is near the view");
    let far = slices_per_page.get(20).copied().unwrap_or_default();
    assert!(far >= 3, "a far page takes {far} slices");
}

/// `PROSE-IO-104`: an export in slices writes the file a whole export
/// writes. So does an export that lands whole one slice into a far page.
#[test]
fn an_export_in_slices_writes_the_file_a_whole_export_writes() {
    let mut state = state();
    let _ = paragraphs(&mut state, 400);
    assert!(state.layout_event().is_some(), "the view takes its layout");
    let converter = Converter::load(
        ambre_core::ConverterFamily::Pdf,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the engine");
    let sliced = export(&mut state, DocumentLocale::NONE);
    let first = state.convert_in_place(pdf_command(DocumentLocale::NONE), Ok(&converter));
    let mut whole = state.settle_in_place();
    whole.display.extend(first.display);
    assert_eq!(file_of(&whole), Some(sliced.clone()));
    let _ = state.convert_in_place(pdf_command(DocumentLocale::NONE), Ok(&converter));
    let progress = |outcome: &ProseOutcome| {
        outcome.display.iter().find_map(|event| match event {
            ProseEvent::Interop(InteropAnswer::Progress(progress)) => Some(*progress),
            _ => None,
        })
    };
    // Up to a far page, then one slice into it: some of its runs shaped.
    while progress(&state.resume_in_place()).is_some_and(|p| p.done().get() < 20) {}
    let mid = state.resume_in_place();
    assert_eq!(progress(&mid).map(|p| p.done().get()), Some(20));
    let landed = state.settle_in_place();
    assert_eq!(file_of(&landed), Some(sliced));
}

/// `PROSE-FEAT-377`: a list item prints its marker before its text, as the screen draws it:
/// a number in its ordered style, then a bullet.
#[test]
fn a_list_item_prints_its_marker() {
    use crate::message::{ListStyle, OrderedStyle};
    let mut state = state();
    let ordered = BlockInit::ListItem {
        style: ListStyle::Ordered(OrderedStyle::Decimal),
    };
    append(&mut state, ordered.clone(), "alpha");
    append(&mut state, ordered, "beta");
    append(
        &mut state,
        BlockInit::ListItem {
            style: ListStyle::Bullet,
        },
        "gamma",
    );
    let bytes = export(&mut state, DocumentLocale::NONE);
    let text = page_texts(&bytes).concat();
    for drawn in ["1.alpha", "2.beta", "\u{2022}gamma"] {
        assert!(text.contains(drawn), "{drawn} is printed in {text:?}");
    }
}

/// `PROSE-IO-207`: each page of the file has the size of the page the screen
/// shows, so a part on its side prints on its side.
#[test]
fn a_pdf_gives_each_page_the_sheet_of_its_part() {
    let mut state = state();
    let _ = paragraphs(&mut state, 1);
    for (width, height) in [(297.0, 210.0), (210.0, 297.0)] {
        let block_id = append(&mut state, BlockInit::SectionBreak, "");
        state.handle_command(ProseCommand::SetSection {
            block_id,
            edit: crate::message::SectionEdit::Page(crate::message::PageEdit::Sheet {
                width: ambre_core::PrintLength::<ambre_core::Mm>::new(width),
                height: ambre_core::PrintLength::<ambre_core::Mm>::new(height),
            }),
        });
        let _ = paragraphs(&mut state, 1);
    }
    let file = export(&mut state, DocumentLocale::NONE);
    let file = parsed(&file);
    let sizes: Vec<(f32, f32)> = file
        .get_pages()
        .values()
        .map(|page| {
            let page = file.get_dictionary(*page).expect("a page");
            let sides = page.get(b"MediaBox").and_then(lopdf::Object::as_array);
            let side = |at: usize| {
                sides.as_ref().expect("a box")[at]
                    .as_float()
                    .expect("a side")
            };
            (side(2).round(), side(3).round())
        })
        .collect();
    assert_eq!(sizes, [(595.0, 842.0), (842.0, 595.0), (595.0, 842.0)]);
}
