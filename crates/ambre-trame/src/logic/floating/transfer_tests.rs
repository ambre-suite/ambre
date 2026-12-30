//! The pictures of a sheet through a file and back, their files fetched and
//! stored by the test in the place of the Sync worker.

use ambre_bus::interop::{InteropAnswer, InteropError, InteropRequest, Outcome};
use ambre_convert::{Conversion, Converted};
use ambre_core::id::{Document, Id};
use ambre_core::{ConverterFamily, PeerId, Point, StopCause};
use ambre_draw::list::DrawOp;

use super::super::media::tests::{address, png};
use super::super::relay::Relay;
use super::*;
use crate::logic::PrintPace;
use crate::logic::test_support::at;
use crate::message::{
    FloatingBody, FloatingPlace, FloatingWrite, PdfExport, PictureSpot, TrameConstruct,
    TrameExport, TrameImport, WorkbookImport,
};
use crate::{TrameCommand, TrameEvent};
use ambre_draw::testing::shipped_font_context;

fn convert(state: &mut TrameState) -> Vec<TrameEvent> {
    let nothing = Payload::new(Vec::new());
    let office = ambre_convert::Converter::load(ConverterFamily::Office, &nothing);
    let office = office.expect("the host links the engine");
    let mut told = Vec::new();
    for (ticket, asked) in state.take_file_requests() {
        let landed = state.handle_file_converted(ticket, office.convert(&asked));
        told.extend(landed.expect("the workbook asked for it").display);
    }
    told
}

/// Stand `files` on `row`, stored by `relay`.
fn insert(state: &mut TrameState, relay: &mut Relay, row: u32, files: Vec<Payload<MediaBytes>>) {
    let write = FloatingWrite::AddPictures {
        at: PictureSpot {
            cell: at(row, 1),
            inset: Point::default(),
        },
        files: files.into_iter().map(Payload::into_role).collect(),
    };
    let sheet_id = state.active_sheet.clone();
    state.handle_command(TrameCommand::Floating { sheet_id, write });
    relay.serve(state);
}

fn ask_export(state: &mut TrameState, format: SheetFile) {
    let format = match format {
        SheetFile::Xlsx => TrameExport::Xlsx,
        SheetFile::Ods => TrameExport::Ods,
    };
    state.handle_conversion(TrameCommand::Interop(InteropRequest::Export(format)));
}

fn exported(told: Vec<TrameEvent>) -> (Payload<ambre_client_core::FileBytes>, TrameReport) {
    let mut told = told.into_iter();
    let ready = told.find_map(|event| match event {
        TrameEvent::Interop(InteropAnswer::ExportReady { file, report }) => {
            Some((Payload::new(file.data.as_bytes().to_vec()), report))
        }
        _ => None,
    });
    ready.expect("an export answers its file")
}

fn ask_import(
    state: &mut TrameState,
    data: Payload<ambre_client_core::FileBytes>,
    format: SheetFile,
) {
    let data = WorkbookImport { data };
    let import = match format {
        SheetFile::Xlsx => TrameImport::Xlsx(data),
        SheetFile::Ods => TrameImport::Ods(data),
    };
    state.handle_conversion(TrameCommand::Interop(InteropRequest::Import(import)));
    convert(state);
}

/// Run what the import still owes, and answer its report.
fn finished(state: &mut TrameState, mut told: Vec<TrameEvent>) -> TrameReport {
    while state.has_pending_work() {
        told.extend(state.resume().display);
    }
    let mut told = told.into_iter();
    let report = told.find_map(|event| match event {
        TrameEvent::Interop(InteropAnswer::ImportCompleted { report }) => Some(report),
        _ => None,
    });
    report.expect("an import ends on its report")
}

fn pictures(report: &TrameReport, outcome: Outcome) -> u32 {
    let picture = TrameConstruct::Excel(XlsxConstruct::Picture);
    report.count(picture, outcome).get()
}

/// The address, the words and the place of each picture of the active sheet.
type Shown = Vec<(Option<Validated<ContentHash>>, String, FloatingPlace)>;

fn shown(state: &TrameState) -> Shown {
    let views = state.floating_views().into_iter();
    views
        .filter_map(|view| match view.body {
            FloatingBody::Picture(address) => Some((address, view.description, view.place)),
            _ => None,
        })
        .collect()
}

fn described(state: &mut TrameState, words: &str) {
    let id = state.floating_views().pop().expect("an object").id;
    let write = FloatingWrite::Describe {
        id,
        text: words.to_owned(),
    };
    let sheet_id = state.active_sheet.clone();
    state.handle_command(TrameCommand::Floating { sheet_id, write });
}

/// `TRAME-IO-135`, `TRAME-IO-137`: each picture leaves in both files, and comes
/// back on its cells with its size, its words and its file.
#[test]
fn a_picture_comes_back_from_a_workbook_file() {
    for format in [SheetFile::Xlsx, SheetFile::Ods] {
        let mut state = TrameState::with_peer(PeerId::new(1));
        let mut relay = Relay::default();
        insert(&mut state, &mut relay, 2, vec![png(40, 30)]);
        described(&mut state, "A red box");
        insert(&mut state, &mut relay, 9, vec![png(20, 50)]);
        ask_export(&mut state, format);
        relay.serve(&mut state);
        let (file, report) = exported(convert(&mut state));
        assert_eq!(pictures(&report, Outcome::Carried), 2);
        assert_eq!(pictures(&report, Outcome::Dropped), 0);

        let mut back = TrameState::with_peer(PeerId::new(2));
        let mut other = Relay::default();
        ask_import(&mut back, file, format);
        let told = other.serve(&mut back);
        let report = finished(&mut back, told);
        assert_eq!(pictures(&report, Outcome::Carried), 2);
        assert_eq!(shown(&back), shown(&state), "{format:?}");
        let files = |relay: &Relay| -> Vec<_> { relay.0.iter().map(|(_, f)| f.clone()).collect() };
        assert_eq!(files(&other), files(&relay));
    }
}

/// `TRAME-IO-139`: the cells leave as the command found them, whatever the user
/// edits while the files come. A file is asked once, however many pictures show
/// it.
#[test]
fn an_export_waits_for_its_pictures_and_keeps_its_cells() {
    let mut state = TrameState::with_peer(PeerId::new(1));
    let mut relay = Relay::default();
    state.enter_text(Pos::new(0), Pos::new(0), "before".to_owned());
    insert(&mut state, &mut relay, 2, vec![png(40, 30)]);
    let copy = state.floating_views().pop().expect("a picture").id;
    let sheet_id = state.active_sheet.clone();
    let write = FloatingWrite::Duplicate { id: copy };
    state.handle_command(TrameCommand::Floating { sheet_id, write });
    ask_export(&mut state, SheetFile::Xlsx);
    assert!(state.take_file_requests().is_empty(), "it waits");
    assert_eq!(state.pictures.requests.len(), 1, "one file");
    state.enter_text(Pos::new(0), Pos::new(0), "after".to_owned());
    relay.serve(&mut state);
    let (file, report) = exported(convert(&mut state));
    assert_eq!(pictures(&report, Outcome::Carried), 2);
    let read = ambre_xlsx::read(&file).expect("the file reads");
    let cells = &read.workbook.sheets[0].cells;
    let before = ambre_xlsx::model::Value::Text("before".to_owned());
    assert_eq!(cells[0].content, ambre_xlsx::model::Content::Value(before));
}

/// `TRAME-IO-136`: a picture whose file does not come costs itself in each of
/// the three files, and the report counts it.
#[test]
fn a_picture_whose_file_is_gone_is_counted() {
    let mut state = TrameState::with_peer(PeerId::new(1));
    let mut relay = Relay::default();
    insert(&mut state, &mut relay, 2, vec![png(40, 30), png(30, 40)]);
    relay.0.pop();
    for format in [SheetFile::Xlsx, SheetFile::Ods] {
        ask_export(&mut state, format);
        relay.serve(&mut state);
        let (_, report) = exported(convert(&mut state));
        assert_eq!(pictures(&report, Outcome::Carried), 1);
        assert_eq!(pictures(&report, Outcome::Dropped), 1);
    }
    let (_, dropped) = print(&mut state, &mut relay);
    assert_eq!(dropped, 1);
}

/// `TRAME-IO-136`: the files one export holds stay under their bound.
#[test]
fn an_export_holds_its_files_under_a_bound() {
    let mut state = TrameState::with_peer(PeerId::new(1));
    let mut relay = Relay::default();
    insert(&mut state, &mut relay, 2, vec![png(40, 30), png(30, 40)]);
    let half = EXPORT_BYTES_CAP.get() as usize / 2 + 1;
    for (_, file) in &mut relay.0 {
        let mut bytes = file.as_bytes().to_vec();
        bytes.resize(half, 0);
        *file = Payload::new(bytes);
    }
    ask_export(&mut state, SheetFile::Xlsx);
    relay.serve(&mut state);
    let (_, report) = exported(convert(&mut state));
    assert_eq!(pictures(&report, Outcome::Carried), 1);
    assert_eq!(pictures(&report, Outcome::Dropped), 1);
}

/// `TRAME-IO-137`: nothing is written before each file is stored. The import is
/// then one step, and one file that was not stored costs its picture.
#[test]
fn an_import_lands_whole_once_its_pictures_are_stored() {
    let mut source = TrameState::with_peer(PeerId::new(1));
    let mut relay = Relay::default();
    source.enter_text(Pos::new(0), Pos::new(0), "told".to_owned());
    insert(&mut source, &mut relay, 2, vec![png(40, 30), png(30, 40)]);
    ask_export(&mut source, SheetFile::Xlsx);
    relay.serve(&mut source);
    let (file, _) = exported(convert(&mut source));

    let mut state = TrameState::with_peer(PeerId::new(2));
    let sheets = state.all_sheet_ids().len();
    ask_import(&mut state, file, SheetFile::Xlsx);
    assert_eq!(state.all_sheet_ids().len(), sheets, "nothing is written");
    let asked = state.take_media_requests();
    let [first, second] = &asked[..] else {
        panic!("two files");
    };
    assert!(!state.media_lands(first.id()));
    let stored = RestEvent::MediaUploaded {
        document_id: Id::<Document>::from_bytes([7; 16]),
        content_hash: address('a'),
    };
    let waits = state.handle_media_answer(first.id(), Some(stored));
    assert!(waits.expect("its own").update.is_none());
    assert!(state.media_lands(second.id()));
    let lands = state.handle_media_answer(second.id(), None);
    let report = finished(&mut state, lands.expect("its own").display);
    assert_eq!(pictures(&report, Outcome::Carried), 1);
    assert_eq!(pictures(&report, Outcome::Dropped), 1);
    assert_eq!(shown(&state).len(), 1);
    state.handle_command(TrameCommand::Undo);
    assert_eq!(state.all_sheet_ids().len(), sheets, "one step");
}

/// `TRAME-UI-404`: a file read from a workbook is stored without the words it
/// carried.
#[test]
fn an_imported_picture_loses_its_metadata() {
    use ambre_xlsx::book::BookSheet;
    let mut state = TrameState::with_peer(PeerId::new(1));
    let book = Book {
        media: [written(&png(40, 30))].into_iter().collect(),
        sheets: Vec::<BookSheet>::new(),
        ..Book::default()
    };
    let report = XlReport::default();
    state.store_book(Box::new(book), report, SheetFile::Xlsx, ImportPace::Slice);
    let [MediaRequest::Upload { data, .. }] = &state.take_media_requests()[..] else {
        panic!("one upload");
    };
    let mut parts = data.as_bytes().windows(5);
    assert!(!parts.any(|part| part == b"Alice"));
}

/// The pages of the active sheet, and how many pictures the report misses.
fn print(state: &mut TrameState, relay: &mut Relay) -> (Vec<Vec<DrawOp>>, u32) {
    state.print_start(PdfExport::default()).expect("it starts");
    relay.serve(state);
    let mut fonts = shipped_font_context();
    while state.is_printing() {
        state.print_slice(&mut fonts, PrintPace::Slice);
    }
    let mut pages = Vec::new();
    let mut dropped = 0;
    for (ticket, asked) in state.take_file_requests() {
        if let Conversion::WritePdf { document } = asked {
            pages = document.pages;
        }
        let file = Ok(Converted::File(Payload::new(Vec::new())));
        let landed = state.handle_file_converted(ticket, file);
        let (_, report) = exported(landed.expect("its own").display);
        dropped = pictures(&report, Outcome::Dropped);
    }
    (pages, dropped)
}

fn images(page: &[DrawOp]) -> usize {
    let drawn = |op: &&DrawOp| matches!(op, DrawOp::EncodedImage { .. });
    page.iter().filter(drawn).count()
}

/// `TRAME-IO-138`: a page draws the stored file of each picture, over its
/// cells. A sheet with no text prints for its picture alone.
#[test]
fn a_page_draws_the_file_of_a_picture() {
    let mut state = TrameState::with_peer(PeerId::new(1));
    let mut relay = Relay::default();
    insert(&mut state, &mut relay, 2, vec![png(40, 30), png(30, 40)]);
    state.print_start(PdfExport::default()).expect("it starts");
    assert!(!state.is_printing(), "it waits for the files");
    assert!(!state.has_pending_work());
    relay.serve(&mut state);
    let (pages, dropped) = print(&mut state, &mut relay);
    assert_eq!(pages.len(), 1);
    assert_eq!((images(&pages[0]), dropped), (2, 0));
}

/// `TRAME-IO-140`: the export keeps its sheet when the user opens another one
/// before the files came, and the view keeps the other. A sheet deleted since
/// answers that there is nothing to print.
#[test]
fn a_print_keeps_its_sheet_while_its_files_come() {
    let mut state = TrameState::with_peer(PeerId::new(1));
    let mut relay = Relay::default();
    insert(&mut state, &mut relay, 2, vec![png(40, 30)]);
    let first = state.active_sheet.clone();
    let name = crate::message::SheetName::new("Other").expect("a name");
    state.handle_command(TrameCommand::CreateSheet { name });
    let ids = state.all_sheet_ids();
    let other = ids.into_iter().find(|id| *id != first).expect("a sheet");
    let open = |state: &mut TrameState, sheet_id: &Id<_>| {
        let sheet_id = sheet_id.clone();
        state.handle_command(TrameCommand::ActivateSheet { sheet_id });
    };
    let mut fonts = shipped_font_context();
    for deleted in [false, true] {
        open(&mut state, &first);
        state.print_start(PdfExport::default()).expect("it starts");
        open(&mut state, &other);
        if deleted {
            let sheet_id = first.clone();
            state.handle_command(TrameCommand::DeleteSheet { sheet_id });
        }
        relay.serve(&mut state);
        let told = state.print_slice(&mut fonts, PrintPace::Slice).display;
        assert!(!state.is_printing());
        assert_eq!(state.active_sheet, other);
        let mut asked = state.take_file_requests().into_iter();
        let page = asked.find_map(|(_, asked)| match asked {
            Conversion::WritePdf { document } => document.pages.into_iter().next(),
            _ => None,
        });
        assert_eq!(page.map(|page| images(&page)), (!deleted).then_some(1));
        let stopped = InteropAnswer::failed(
            Direction::Export,
            InteropError::Stopped(StopCause::NothingToConvert),
        );
        let stopped = told
            .iter()
            .any(|event| matches!(event, TrameEvent::Interop(answer) if *answer == stopped));
        assert_eq!(stopped, deleted);
    }
}

/// A photograph of 40 by 20 pixels, held on its side by the camera.
fn on_its_side() -> Payload<MediaBytes> {
    let mut file = vec![0xFF, 0xD8];
    file.extend(picture::orientation_segment(Orientation::Rotate90));
    file.extend([0xFF, 0xC0, 0, 8, 8, 0, 20, 0, 40, 0]);
    file.extend([0xFF, 0xDA, 0, 2, 1, 2, 3, 0xFF, 0xD9]);
    Payload::new(file)
}

/// `TRAME-IO-141`: the drawing states the turn of a photograph and its file
/// none, as Excel shows a file. The import puts the turn back in the file.
#[test]
fn a_photograph_on_its_side_leaves_upright_and_comes_back() {
    for format in [SheetFile::Xlsx, SheetFile::Ods] {
        let mut state = TrameState::with_peer(PeerId::new(1));
        let mut relay = Relay::default();
        insert(&mut state, &mut relay, 2, vec![on_its_side()]);
        ask_export(&mut state, format);
        relay.serve(&mut state);
        let (file, report) = exported(convert(&mut state));
        assert_eq!(pictures(&report, Outcome::Carried), 1);
        let read = match format {
            SheetFile::Xlsx => ambre_xlsx::read(&file),
            SheetFile::Ods => ambre_xlsx::read_ods(&file),
        };
        let mut book = read.expect("a workbook").workbook;
        let held = book.media.get(Pos::new(0)).cloned().flatten();
        let held = held.expect("its file");
        assert_eq!(held.turn, Orientation::Rotate90);
        let plain: Payload<MediaBytes> = held.bytes.clone().into_role();
        assert_eq!(picture::orientation_of(&plain), Orientation::Upright);

        let mut back = TrameState::with_peer(PeerId::new(2));
        let mut other = Relay::default();
        ask_import(&mut back, file, format);
        let told = other.serve(&mut back);
        finished(&mut back, told);
        assert_eq!(shown(&back), shown(&state), "{format:?}");
        assert_eq!(other.0.first(), relay.0.first());

        // A PNG holds no turn: it shows upright, and the report says so.
        let still = png(40, 30).into_role();
        book.media = [Some(PictureFile {
            bytes: still,
            ..held
        })]
        .into_iter()
        .collect();
        let written = ambre_xlsx::write(&book).expect("a workbook that writes");
        let mut last = TrameState::with_peer(PeerId::new(3));
        ask_import(&mut last, written.bytes, SheetFile::Xlsx);
        let told = Relay::default().serve(&mut last);
        let report = finished(&mut last, told);
        assert_eq!(pictures(&report, Outcome::Approximated), 1);
    }
}
