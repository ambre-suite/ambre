//! A picture through an import and an export
//! (`features/ambre-spec-prose-images.md`, sections 1.8 and 1.9).
//!
//! Each test drives the media flow as the Sync worker answers it: an upload
//! answers an address, a download answers the bytes or an error.

// The codecs read a file back on the host alone.
#![cfg(not(target_arch = "wasm32"))]

use std::collections::HashMap;

use ambre_bus::RestEvent;
use ambre_bus::interop::{InteropAnswer, InteropRequest, Outcome};
use ambre_core::{ContentHash, Payload, Validated};
use ambre_docx::WordDocument;
use ambre_docx::model::{
    Alignment, Block, Image, ImageFormat, Inline, Paragraph, Table, TableCell, TableRow,
};

use super::ProseState;
use crate::logic::tests::{hash_of, history_of, png};
use crate::message::ProseEvent;
use crate::message::{
    BlockType, ConversionReport, ExportFormat, ImportFormat, MediaRequest, ProseCommand,
    ProseConstruct, ProseImport,
};

fn picture(alt: &str, bytes: Vec<u8>) -> Inline {
    Inline::Image(Image {
        description: ambre_core::Validated::new(alt),
        width: ambre_core::PrintLength::new(150.0),
        height: ambre_core::PrintLength::new(75.0),
        format: ImageFormat::Png,
        bytes: Payload::new(bytes),
        place: None,
        beside: None,
    })
}

fn paragraph(inlines: Vec<Inline>) -> Block {
    Block::Paragraph(Paragraph {
        inlines,
        ..Paragraph::default()
    })
}

fn word(body: Vec<Block>) -> Vec<u8> {
    ambre_docx::write(&WordDocument {
        body,
        ..WordDocument::default()
    })
    .expect("the model writes")
    .into_bytes()
}

fn document_id() -> ambre_core::id::Id<ambre_core::id::Document> {
    ambre_core::id::Id::from_bytes([1; 16])
}

/// Start the import of `bytes` as `format`.
fn start_import(
    state: &mut ProseState,
    format: ImportFormat,
    bytes: Vec<u8>,
) -> crate::logic::outcome::ProseOutcome {
    state.handle_converted_in_family(ProseCommand::Interop(InteropRequest::Import(ProseImport {
        format,
        data: Payload::new(bytes),
        now: ambre_core::Instant::<ambre_core::Authored>::new(1_800_000_000_000),
        zone: crate::message::TimeZone::UTC,
    })))
}

/// The uploads the document owes, by request, with their bytes.
fn uploads(state: &mut ProseState) -> Vec<(ambre_core::Seq<ambre_bus::rest::Request>, Vec<u8>)> {
    state
        .take_media_requests()
        .into_iter()
        .filter_map(|request| match request {
            MediaRequest::Upload { id, data } => Some((id, data.into_bytes())),
            MediaRequest::Download { .. } => None,
        })
        .collect()
}

/// Run the conversion the answers started to its end, and hand back every
/// event it answered.
fn drain(state: &mut ProseState) -> Vec<ProseEvent> {
    let mut events = Vec::new();
    while state.has_pending_work() {
        events.extend(state.resume_in_place().display);
    }
    events
}

fn report_of(events: &[ProseEvent]) -> ConversionReport {
    events
        .iter()
        .find_map(|event| match event {
            ProseEvent::Interop(InteropAnswer::ImportCompleted { report }) => Some(report.clone()),
            _ => None,
        })
        .expect("the import completes")
}

fn count(report: &ConversionReport, construct: ProseConstruct, outcome: Outcome) -> u32 {
    report
        .entries()
        .iter()
        .filter(|entry| entry.construct == construct && entry.outcome == outcome)
        .map(|entry| entry.count.get())
        .sum()
}

fn pictures_of(state: &ProseState) -> Vec<crate::logic::document::picture::ImageRecord> {
    state
        .root_blocks()
        .into_iter()
        .filter_map(|id| state.image_record(&crate::logic::outcome::tree_id(id)))
        .collect()
}

/// `PROSE-FEAT-319`, `PROSE-FEAT-206`: an import stores each distinct
/// picture once, writes nothing before the last address answers, then
/// lands whole. Two copies of one picture hold one address.
#[test]
fn an_import_lands_once_every_picture_is_stored() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    let red = png(4, 2);
    let blue = png(3, 3);
    let file = word(vec![
        paragraph(vec![picture("first", red.clone())]),
        paragraph(vec![Inline::Run(ambre_docx::model::Run::plain("between"))]),
        paragraph(vec![picture("again", red.clone())]),
        paragraph(vec![picture("other", blue.clone())]),
    ]);
    let started = start_import(&mut state, ImportFormat::Word, file);
    assert!(
        started.update.is_none(),
        "nothing written before the addresses"
    );
    let asked = uploads(&mut state);
    assert_eq!(asked.len(), 2, "one upload per distinct picture");
    let before = state.export_snapshot();
    let addresses: HashMap<Vec<u8>, Validated<ContentHash>> =
        [(red, hash_of('1')), (blue, hash_of('2'))]
            .into_iter()
            .collect();
    let (first, rest) = asked.split_first().expect("two uploads");
    let answer = |state: &mut ProseState, (id, data): &(_, Vec<u8>)| {
        state.handle_media_event(
            *id,
            RestEvent::MediaUploaded {
                document_id: document_id(),
                content_hash: addresses[data].clone(),
            },
        )
    };
    answer(&mut state, first);
    assert_eq!(
        state.export_snapshot(),
        before,
        "one answer of two writes nothing"
    );
    let mut events = Vec::new();
    for upload in rest {
        let landed = answer(&mut state, upload).expect("this document's");
        // A write no command made still offers its undo (`UNDO-006`).
        assert_eq!(
            history_of(&landed).len(),
            usize::from(landed.update.is_some())
        );
        assert!(landed.update.is_some());
        events.extend(landed.display);
    }
    events.extend(drain(&mut state));
    let report = report_of(&events);
    let held: Vec<_> = pictures_of(&state)
        .into_iter()
        .map(|record| (record.alt.into_string(), record.address))
        .collect();
    assert_eq!(
        held,
        [
            ("first".to_owned(), Some(hash_of('1'))),
            ("again".to_owned(), Some(hash_of('1'))),
            ("other".to_owned(), Some(hash_of('2'))),
        ]
    );
    assert_eq!(
        count(
            &report,
            ProseConstruct::Element(crate::message::DroppedElement::Image),
            Outcome::Dropped
        ),
        0
    );
}

/// `PROSE-FEAT-321`: a picture whose upload failed is left out and named,
/// and the rest of the file lands.
#[test]
fn a_picture_whose_upload_failed_is_left_out_and_named() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    let file = word(vec![
        paragraph(vec![picture("kept", png(2, 2))]),
        paragraph(vec![Inline::Run(ambre_docx::model::Run::plain(
            "text stays",
        ))]),
        paragraph(vec![picture("lost", png(5, 5))]),
    ]);
    start_import(&mut state, ImportFormat::Word, file);
    let asked = uploads(&mut state);
    let lost = png(5, 5);
    let mut events = Vec::new();
    for (id, data) in asked {
        let outcome = if data == lost {
            state.handle_media_error(id)
        } else {
            state.handle_media_event(
                id,
                RestEvent::MediaUploaded {
                    document_id: document_id(),
                    content_hash: hash_of('7'),
                },
            )
        };
        events.extend(outcome.expect("this document's").display);
    }
    events.extend(drain(&mut state));
    let report = report_of(&events);
    let alts: Vec<_> = pictures_of(&state)
        .into_iter()
        .map(|record| record.alt.into_string())
        .collect();
    assert_eq!(alts, ["kept"]);
    assert!(
        state
            .root_blocks()
            .iter()
            .any(|id| state.text_of(id).as_deref() == Some("text stays"))
    );
    assert_eq!(
        count(
            &report,
            ProseConstruct::Element(crate::message::DroppedElement::Image),
            Outcome::Dropped
        ),
        1
    );
}

/// `PROSE-FEAT-053`, `PROSE-FEAT-225`, `PROSE-FEAT-226`: a picture in a
/// table cell lands beside the table, never dropped, and the report names
/// the lift. Its address, size and alternative text are those it had.
#[test]
fn a_picture_in_a_cell_lands_beside_the_table_and_is_named() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    let file = word(vec![Block::Table(Table {
        rules: ambre_docx::model::TableRules::Drawn,
        place: ambre_docx::model::TablePlace::Left,
        columns: Vec::new(),
        rows: vec![TableRow {
            cells: vec![TableCell {
                blocks: vec![paragraph(vec![picture("in a cell", png(2, 2))])],
                ..TableCell::default()
            }],
            ..TableRow::default()
        }],
    })]);
    start_import(&mut state, ImportFormat::Word, file);
    let mut events = Vec::new();
    for (id, _) in uploads(&mut state) {
        events.extend(
            state
                .handle_media_event(
                    id,
                    RestEvent::MediaUploaded {
                        document_id: document_id(),
                        content_hash: hash_of('9'),
                    },
                )
                .expect("this document's")
                .display,
        );
    }
    events.extend(drain(&mut state));
    let report = report_of(&events);
    let types: Vec<_> = state
        .root_blocks()
        .iter()
        .filter_map(|id| state.block_type_of(id))
        .collect();
    assert!(
        types.contains(&BlockType::Table) && types.contains(&BlockType::Image),
        "{types:?}"
    );
    let [record] = &pictures_of(&state)[..] else {
        panic!("one picture at the root");
    };
    assert_eq!(record.address, Some(hash_of('9')));
    assert_eq!(record.alt.as_str(), "in a cell");
    assert_eq!(
        record.size,
        ambre_core::Size::new(ambre_core::Px::new(200.0), ambre_core::Px::new(100.0))
    );
    assert_eq!(
        count(
            &report,
            ProseConstruct::Block(crate::message::LiftedBlock::Image),
            Outcome::Moved
        ),
        1,
        "{:?}",
        report.entries()
    );
}

/// A document holding one centred picture of `bytes`, after a paragraph.
fn with_picture(bytes_alt: &str) -> ProseState {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: first,
        pos: ambre_core::index::Pos::new(0),
        text: "Text before.".to_owned(),
    });
    state.insert_picture(
        None,
        Some(first),
        &hash_of('a'),
        &ambre_core::Validated::new(bytes_alt),
        ambre_core::Size::new(ambre_core::Px::new(200.0), ambre_core::Px::new(100.0)),
    );
    let image = state.root_blocks()[1];
    state.handle_command(ProseCommand::SetImageAlign {
        block_id: image,
        align: crate::message::ImageAlign::Center,
    });
    state
}

/// The downloads the document owes, by request, with their address.
fn downloads(
    state: &mut ProseState,
) -> Vec<(
    ambre_core::Seq<ambre_bus::rest::Request>,
    Validated<ContentHash>,
)> {
    state
        .take_media_requests()
        .into_iter()
        .filter_map(|request| match request {
            MediaRequest::Download { id, content_hash } => Some((id, content_hash)),
            MediaRequest::Upload { .. } => None,
        })
        .collect()
}

/// Export `format`, answer each download with `bytes`, or with an error
/// when `bytes` is `None`, and hand back the file and its report.
fn export(
    state: &mut ProseState,
    format: ExportFormat,
    bytes: Option<Vec<u8>>,
) -> (ambre_bus::interop::ExportedFile, ConversionReport) {
    let started =
        state.handle_converted_in_family(ProseCommand::Interop(InteropRequest::Export(format)));
    let mut events = started.display;
    for (id, address) in downloads(state) {
        let outcome = match &bytes {
            Some(bytes) => state.handle_media_event(
                id,
                RestEvent::MediaDownloaded {
                    document_id: document_id(),
                    content_hash: address,
                    data: Payload::new(bytes.clone()),
                },
            ),
            None => state.handle_media_error(id),
        };
        events.extend(outcome.expect("this document's").display);
    }
    events.extend(drain(state));
    events
        .into_iter()
        .find_map(|event| match event {
            ProseEvent::Interop(InteropAnswer::ExportReady { file, report }) => {
                Some((file, report))
            }
            _ => None,
        })
        .expect("the export answers with a file")
}

fn word_export() -> ExportFormat {
    ExportFormat::Word(crate::message::WordExport {
        review: crate::message::ReviewExport::Omitted,
        zone: crate::message::TimeZone::UTC,
    })
}

/// The pictures of a Word package, with the alignment of their paragraph.
fn read_back(data: &[u8]) -> Vec<(Image, Option<Alignment>)> {
    let decoded = ambre_docx::read(data).expect("the package reads");
    decoded
        .document
        .body
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph),
            Block::Table(_) => None,
        })
        .flat_map(|paragraph| {
            paragraph
                .inlines
                .iter()
                .filter_map(move |inline| match inline {
                    Inline::Image(image) => Some((image.clone(), paragraph.align)),
                    _ => None,
                })
        })
        .collect()
}

/// The text of every run of a Word package, in order.
fn text_of(data: &[u8]) -> String {
    let decoded = ambre_docx::read(data).expect("the package reads");
    decoded
        .document
        .body
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph),
            Block::Table(_) => None,
        })
        .flat_map(|paragraph| paragraph.inlines.iter())
        .filter_map(|inline| match inline {
            Inline::Run(run) => Some(run.text.as_str()),
            _ => None,
        })
        .collect()
}

/// What a picture read back from an export is held to, whichever format
/// carried it.
struct PictureFields {
    bytes: Vec<u8>,
    alt: String,
    width: f32,
    height: f32,
    centred: bool,
}

/// The pictures of an OpenDocument text package, read through the Office
/// engine into the form, as an import reads them.
fn odt_read_back(data: &[u8]) -> Vec<PictureFields> {
    let converter = ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Office,
        &Payload::new(Vec::new()),
    )
    .expect("the host links the Office engine");
    let converted = converter
        .convert(&ambre_convert::Conversion::ReadOdt {
            data: Payload::new(data.to_vec()),
            zone: crate::message::TimeZone::UTC,
        })
        .expect("the package reads");
    let ambre_convert::Converted::Form(form) = converted else {
        panic!("a text package answers a form");
    };
    let (ir, _report): (ambre_prose_form::ProseIr, ambre_prose_form::FormReport) =
        ambre_prose_form::decode(&form).expect("the form decodes");
    ir.blocks
        .iter()
        .filter_map(|block| match block {
            ambre_prose_form::IrBlock::Image(image) => Some(PictureFields {
                bytes: image
                    .bytes
                    .as_ref()
                    .map(|bytes| bytes.data.as_bytes().to_vec())
                    .unwrap_or_default(),
                alt: image.alt.as_str().to_owned(),
                width: image.width.get(),
                height: image.height.get(),
                centred: image.align == ambre_prose_form::IrImageAlign::Center,
            }),
            _ => None,
        })
        .collect()
}

/// `PROSE-IO-108`, `PROSE-IO-007`: a picture comes back from a Word and an
/// OpenDocument export. It holds the bytes the media flow answered, its
/// alternative text, its size and its centring.
#[test]
fn a_picture_comes_back_from_a_word_and_an_opendocument_export() {
    let bytes = png(4, 2);
    for format in [
        word_export(),
        ExportFormat::OpenDocument(crate::message::WordExport {
            review: crate::message::ReviewExport::Omitted,
            zone: crate::message::TimeZone::UTC,
        }),
    ] {
        let mut state = with_picture("a red bar");
        let odt = matches!(format, ExportFormat::OpenDocument(_));
        let (file, report) = export(&mut state, format, Some(bytes.clone()));
        // Each format is read back as the Logic thread reads it. Word goes
        // through its codec, OpenDocument through the Office engine: Prose
        // links no OpenDocument codec (`ARCH-078`).
        let pictures: Vec<PictureFields> = if odt {
            odt_read_back(file.data.as_bytes())
        } else {
            read_back(file.data.as_bytes())
                .into_iter()
                .map(|(image, align)| PictureFields {
                    bytes: image.bytes.as_bytes().to_vec(),
                    alt: image.description.into_string(),
                    width: image.width.get(),
                    height: image.height.get(),
                    centred: align == Some(Alignment::Center),
                })
                .collect()
        };
        let [picture] = &pictures[..] else {
            panic!("one picture in the file, got {}", pictures.len());
        };
        assert_eq!(picture.bytes, bytes);
        assert_eq!(picture.alt, "a red bar");
        assert!((picture.width - 150.0).abs() < 0.5, "{}", picture.width);
        assert!((picture.height - 75.0).abs() < 0.5, "{}", picture.height);
        assert!(picture.centred);
        assert!(
            report
                .entries()
                .iter()
                .all(|e| e.outcome != Outcome::Dropped)
        );
    }
}

/// Import `bytes` as `format` into a new document, each picture stored.
fn imported(format: ImportFormat, bytes: Vec<u8>) -> ProseState {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(9)).expect("a document");
    start_import(&mut state, format, bytes);
    drain(&mut state);
    for (id, _) in uploads(&mut state) {
        state.handle_media_event(
            id,
            RestEvent::MediaUploaded {
                document_id: document_id(),
                content_hash: hash_of('b'),
            },
        );
    }
    drain(&mut state);
    state
}

/// `PROSE-IO-187`, `PROSE-IO-108`, `PROSE-IO-189`: a picture comes back from a Word and
/// an OpenDocument export with its alignment. The page draws it there. The caption under it takes the alignment too, and the report names
/// nothing else lost. An HTML export writes the alignment on the figure.
#[test]
fn an_alignment_comes_back_from_each_office_export_and_is_drawn() {
    use crate::message::{Align, ImageAlign};
    let odt = ExportFormat::OpenDocument(crate::message::WordExport {
        review: crate::message::ReviewExport::Omitted,
        zone: crate::message::TimeZone::UTC,
    });
    for (align, back, text, css) in [
        (ImageAlign::Block, ImageAlign::Block, None, "<figure>"),
        (ImageAlign::Left, ImageAlign::Block, None, "<figure>"),
        (
            ImageAlign::Center,
            ImageAlign::Center,
            Some(Align::Center),
            "<figure style=\"text-align:center\">",
        ),
        (
            ImageAlign::Right,
            ImageAlign::Right,
            Some(Align::Right),
            "<figure style=\"text-align:right\">",
        ),
    ] {
        let document = || {
            let mut state = with_picture("placed");
            let block_id = state.root_blocks()[1];
            state.handle_command(ProseCommand::SetImageAlign { block_id, align });
            state.handle_command(ProseCommand::SetImageCaption {
                block_id,
                caption: Validated::new("under it"),
            });
            state
        };
        for (format, read) in [
            (word_export(), ImportFormat::Word),
            (odt.clone(), ImportFormat::OpenDocument),
        ] {
            let (file, report) = export(&mut document(), format, Some(png(4, 2)));
            let changed: Vec<_> = report
                .entries()
                .iter()
                .filter(|entry| entry.outcome == Outcome::Approximated)
                .map(|entry| entry.construct)
                .collect();
            assert_eq!(
                changed,
                [ProseConstruct::Feature(
                    crate::message::UnsupportedFeature::PictureCaption
                )],
                "{align:?} loses its caption alone"
            );
            let mut state = imported(read, file.data.into_bytes());
            let [record] = &pictures_of(&state)[..] else {
                panic!("one picture comes back");
            };
            assert_eq!(record.align, back, "{align:?} in {read:?}");
            let caption = *state
                .root_blocks()
                .iter()
                .find(|id| state.text_of(id).as_deref() == Some("under it"))
                .expect("the caption");
            assert_eq!(state.paragraph_style_of(&caption).align, text, "{read:?}");
            state.load_faces(&crate::logic::layout::fonts::shipped_faces());
            let shaped = state.shaped_layout();
            let shape = shaped.pictures.values().next().expect("laid out");
            let room = shape.column - shape.width;
            let x = match back {
                ImageAlign::Block | ImageAlign::Left => ambre_core::Px::ZERO,
                ImageAlign::Center => room / 2.0,
                ImageAlign::Right => room,
            };
            assert_eq!(shape.x, x, "{align:?} in {read:?}");
        }
        let html = ExportFormat::Html(crate::message::ReviewExport::Omitted);
        let (file, report) = export(&mut document(), html, Some(png(4, 2)));
        let html = String::from_utf8(file.data.into_bytes()).expect("the file is UTF-8");
        assert!(html.contains(css), "{align:?}: {html}");
        assert!(
            report
                .entries()
                .iter()
                .all(|entry| entry.outcome != Outcome::Approximated),
            "{:?}",
            report.entries()
        );
    }
}

/// `PROSE-IO-203`, `PROSE-IO-204`: a picture with text beside it comes back
/// from each Office export on its side, with its distance, before that
/// text. An HTML export floats its figure.
#[test]
fn the_text_beside_a_picture_comes_back_from_each_office_export() {
    use crate::message::{ImageAlign, ImageWrap};
    let odt = ExportFormat::OpenDocument(crate::message::WordExport {
        review: crate::message::ReviewExport::Omitted,
        zone: crate::message::TimeZone::UTC,
    });
    let distance = ambre_core::PrintLength::new(18.0);
    for (align, back, css) in [
        (
            ImageAlign::Left,
            ImageAlign::Block,
            "float:left;margin:0;margin-right:18pt;",
        ),
        (
            ImageAlign::Right,
            ImageAlign::Right,
            "float:right;margin:0;margin-left:18pt;",
        ),
    ] {
        let document = || {
            let mut state = with_picture("placed");
            let block_id = state.root_blocks()[1];
            for command in [
                ProseCommand::SetImageAlign { block_id, align },
                ProseCommand::SetImageWrap {
                    block_id,
                    wrap: ImageWrap::Side,
                },
                ProseCommand::SetImageDistance { block_id, distance },
            ] {
                state.handle_command(command);
            }
            state.handle_command(ProseCommand::InsertBlock {
                parent_id: None,
                after_id: Some(block_id),
                init: crate::message::BlockInit::Paragraph,
                style_id: None,
            });
            let after = state.root_blocks()[2];
            state.handle_command(ProseCommand::InsertText {
                block_id: after,
                pos: ambre_core::index::Pos::new(0),
                text: "beside it".to_owned(),
            });
            state
        };
        for (format, read) in [
            (word_export(), ImportFormat::Word),
            (odt.clone(), ImportFormat::OpenDocument),
        ] {
            let (file, report) = export(&mut document(), format, Some(png(4, 2)));
            assert!(
                report
                    .entries()
                    .iter()
                    .all(|entry| entry.outcome == Outcome::Carried),
                "{align:?}: {:?}",
                report.entries()
            );
            let state = imported(read, file.data.into_bytes());
            let [record] = &pictures_of(&state)[..] else {
                panic!("one picture comes back");
            };
            assert_eq!(record.align, back, "{align:?} in {read:?}");
            assert_eq!(record.wrap, Some(ImageWrap::Side), "{align:?} in {read:?}");
            let lost = (record.distance.get() - distance.get()).abs();
            assert!(lost < 0.01, "{:?} in {read:?}", record.distance);
            let last = state.root_blocks().last().copied().expect("a block");
            assert_eq!(state.text_of(&last).as_deref(), Some("beside it"));
        }
        let html = ExportFormat::Html(crate::message::ReviewExport::Omitted);
        let (file, _) = export(&mut document(), html, Some(png(4, 2)));
        let html = String::from_utf8(file.data.into_bytes()).expect("the file is UTF-8");
        assert!(html.contains(css), "{align:?}: {html}");
    }
}

/// `PROSE-IO-008`: a picture whose bytes did not come back is a
/// placeholder in the file and a line in the report; the export finishes.
#[test]
fn a_picture_that_did_not_come_back_is_a_placeholder_and_a_report_line() {
    let mut state = with_picture("lost picture");
    let (file, report) = export(&mut state, word_export(), None);
    assert!(read_back(file.data.as_bytes()).is_empty());
    let text = text_of(file.data.as_bytes());
    assert!(text.contains("[lost picture]"), "{text}");
    assert_eq!(
        count(
            &report,
            ProseConstruct::Feature(crate::message::UnsupportedFeature::PictureMissing),
            Outcome::Approximated
        ),
        1
    );
}

/// `PROSE-IO-110`, `PROSE-IO-040`, `PROSE-IO-041`: an export asks for
/// every picture the document addresses, once each, and answers no file
/// while it waits. A command runs meanwhile, and the export writes nothing.
#[test]
fn an_export_waits_for_its_pictures_and_serves_other_commands() {
    let mut state = with_picture("waited");
    let first = state.root_blocks()[0];
    state.insert_picture(
        None,
        Some(first),
        &hash_of('a'),
        &ambre_core::Validated::new("same bytes"),
        ambre_core::Size::new(ambre_core::Px::new(10.0), ambre_core::Px::new(10.0)),
    );
    let before = state.export_snapshot();
    let started = state
        .handle_converted_in_family(ProseCommand::Interop(InteropRequest::Export(word_export())));
    assert!(started.update.is_none());
    assert!(!started.display.iter().any(|event| matches!(
        event,
        ProseEvent::Interop(InteropAnswer::ExportReady { .. })
    )));
    assert_eq!(state.export_snapshot(), before, "the export writes nothing");
    let asked = downloads(&mut state);
    assert_eq!(asked.len(), 1, "one download per distinct address");
    let typed = state.handle_command(ProseCommand::InsertText {
        block_id: first,
        pos: ambre_core::index::Pos::new(0),
        text: "Meanwhile. ".to_owned(),
    });
    assert!(
        typed.update.is_some(),
        "a command runs while the export waits"
    );
}

/// `PROSE-IO-105`: the export walks the document as it stands once its
/// pictures answered. A picture added during the wait is a placeholder.
#[test]
fn a_picture_added_during_the_wait_is_a_placeholder() {
    let mut state = with_picture("first");
    let started = state
        .handle_converted_in_family(ProseCommand::Interop(InteropRequest::Export(word_export())));
    assert!(started.update.is_none());
    let asked = downloads(&mut state);
    let first = state.root_blocks()[0];
    state.insert_picture(
        None,
        Some(first),
        &hash_of('e'),
        &ambre_core::Validated::new("late"),
        ambre_core::Size::new(ambre_core::Px::new(10.0), ambre_core::Px::new(10.0)),
    );
    let mut events = Vec::new();
    for (id, address) in asked {
        events.extend(
            state
                .handle_media_event(
                    id,
                    RestEvent::MediaDownloaded {
                        document_id: document_id(),
                        content_hash: address,
                        data: Payload::new(png(4, 2)),
                    },
                )
                .expect("this document's")
                .display,
        );
    }
    events.extend(drain(&mut state));
    let (file, report) = events
        .into_iter()
        .find_map(|event| match event {
            ProseEvent::Interop(InteropAnswer::ExportReady { file, report }) => {
                Some((file, report))
            }
            _ => None,
        })
        .expect("a file");
    assert_eq!(
        read_back(file.data.as_bytes()).len(),
        1,
        "the fetched picture is in the file"
    );
    let text = text_of(file.data.as_bytes());
    assert!(text.contains("[late]"), "{text}");
    assert_eq!(
        count(
            &report,
            ProseConstruct::Feature(crate::message::UnsupportedFeature::PictureMissing),
            Outcome::Approximated
        ),
        1
    );
}

/// `PROSE-IO-109`: an HTML export holds each picture inline as a `data:`
/// address, so the file names nothing outside itself.
#[test]
fn an_html_export_holds_each_picture_as_a_data_address() {
    let mut state = with_picture("inline");
    let (file, _) = export(
        &mut state,
        ExportFormat::Html(crate::message::ReviewExport::Omitted),
        Some(png(1, 1)),
    );
    let html = String::from_utf8(file.data.into_bytes()).expect("the file is UTF-8");
    assert!(
        html.contains("<img src=\"data:image/png;base64,iVBORw0KGgo"),
        "{html}"
    );
    assert!(html.contains("alt=\"inline\""));
    // The policy of the file lets a browser draw it.
    assert!(html.contains("img-src data:;"), "{html}");
    assert!(html.contains("width=\"200\" height=\"100\""));
    assert!(
        !html.contains("src=\"http"),
        "the file names nothing outside itself"
    );
}

/// `PROSE-FEAT-329`: a picture an import carries is stored without the
/// metadata its file held, as one chosen from a file is.
#[test]
fn an_imported_picture_is_stored_without_its_metadata() {
    use crate::logic::document::picture::tests::{contains, jpeg_with_metadata};
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    let file = word(vec![paragraph(vec![Inline::Image(Image {
        description: ambre_core::Validated::new("a photograph"),
        width: ambre_core::PrintLength::new(60.0),
        height: ambre_core::PrintLength::new(30.0),
        format: ImageFormat::Jpeg,
        bytes: Payload::new(jpeg_with_metadata()),
        place: None,
        beside: None,
    })])]);
    start_import(&mut state, ImportFormat::Word, file);
    let asked = uploads(&mut state);
    let [(_, data)] = &asked[..] else {
        panic!("one upload");
    };
    for left_out in [b"ACME".as_slice(), b"secret place", b"a secret comment"] {
        assert!(!contains(data, left_out), "{left_out:?} left");
    }
}
