//! The sections of a document, through a file and back
//! (`features/ambre-spec-prose-sections.md section 3`).

use super::style_files_tests::{export, formats, import_into, imported};
use crate::logic::ProseState;
use crate::logic::outcome::block_id;
use crate::message::{
    Align, BandState, BlockId, BlockInit, DocChar, ExportFormat, HeaderField, HfTarget, PageEdit,
    PageMargin, PageNumbering, PageStart, ProseCommand, ReviewExport, SectionBands, SectionEdit,
    UnsupportedFeature,
};
use ambre_core::id::{Id, User};
use ambre_core::index::Pos;
use ambre_core::{Bounded, Mm, PrintLength};

const ALICE: Id<User> = Id::from_bytes([1; 16]);

fn mm(length: f32) -> PrintLength<Mm> {
    PrintLength::<Mm>::new(length)
}

fn insert(state: &mut ProseState, init: BlockInit) -> BlockId {
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: state.root_blocks().last().copied(),
        init,
        style_id: None,
    });
    *state.root_blocks().last().expect("a block")
}

fn write(state: &mut ProseState, block_id: BlockId, text: &str) {
    state.handle_command(ProseCommand::InsertText {
        block_id,
        pos: Pos::<DocChar>::ZERO,
        text: text.to_owned(),
    });
}

fn paragraph(state: &mut ProseState, text: &str) {
    let block = insert(state, BlockInit::Paragraph);
    write(state, block, text);
}

/// Open a section with these settings, and write `text` in it.
fn section(state: &mut ProseState, edits: &[SectionEdit], text: &str) -> BlockId {
    let block_id = insert(state, BlockInit::SectionBreak);
    for edit in edits {
        state.handle_command(ProseCommand::SetSection {
            block_id,
            edit: *edit,
        });
    }
    paragraph(state, text);
    block_id
}

/// Four sections. The second one stands on its side, under a header of its
/// own and no footer, and counts from 7. The third repeats the bands of the
/// second. The fourth has the footer alone.
fn report() -> ProseState {
    let mut state = ProseState::new().expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    state.set_user_id(ALICE);
    paragraph(&mut state, "Preface");
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: BandState::On,
    });
    state.handle_command(ProseCommand::SetFooterEnabled {
        shown: BandState::On,
    });
    let bands = state.sections()[0].bands;
    write(
        &mut state,
        block_id(bands.header.block.expect("a header")),
        "Handbook",
    );
    write(
        &mut state,
        block_id(bands.footer.block.expect("a footer")),
        "Draft",
    );
    let start = PageNumbering::From(Bounded::<PageStart>::of_u16::<7>());
    let side = PageEdit::Sheet {
        width: mm(297.0),
        height: mm(210.0),
    };
    let wide = PageEdit::Margin {
        margin: PageMargin::Left,
        to: mm(45.0),
    };
    section(
        &mut state,
        &[
            SectionEdit::Page(side),
            SectionEdit::Page(wide),
            SectionEdit::Bands(SectionBands::Own),
            SectionEdit::Footer(BandState::Off),
            SectionEdit::Numbers(start),
        ],
        "A wide table",
    );
    let header = state.sections()[1].bands.header.block.expect("a header");
    state.handle_command(ProseCommand::SetBandAlign {
        block_id: block_id(header),
        align: Align::Right,
    });
    write(&mut state, block_id(header), "Figures. ");
    let upright = PageEdit::Sheet {
        width: mm(210.0),
        height: mm(297.0),
    };
    section(&mut state, &[SectionEdit::Page(upright)], "The rest");
    let last = section(
        &mut state,
        &[
            SectionEdit::Bands(SectionBands::Own),
            SectionEdit::Header(BandState::Off),
            SectionEdit::Footer(BandState::On),
        ],
        "The notes",
    );
    let footer = state.sections()[3].bands.footer.block.expect("a footer");
    write(&mut state, block_id(footer), "Page ");
    state.handle_command(ProseCommand::InsertFooterField {
        part: Some(last),
        target: HfTarget::Regular,
        pos: Pos::<DocChar>::new(5),
        field: HeaderField::PageNumber,
    });
    state
}

/// What a reader of the file sees of each section: its sheet, where its text
/// stands, its two bands and its numbers. `source` says whose bands it draws.
#[derive(Debug, PartialEq)]
struct Seen {
    sheet: [i32; 2],
    margins: [i32; 4],
    source: SectionBands,
    header: Option<(String, Align)>,
    footer: Option<(String, Align)>,
    numbers: PageNumbering,
}

fn seen(state: &ProseState) -> Vec<Seen> {
    let tenths = |length: f32| (length * 10.0).round() as i32;
    state
        .sections()
        .iter()
        .map(|part| {
            let page = part.page;
            // The band stands in the margin of a file and inside the page of
            // a document: the two together put the text where it is.
            let lines = state.band_lines(&part.bands);
            let taken = |line: Option<PrintLength<ambre_core::Pt>>| {
                line.map_or(0.0, |line| line.in_unit::<Mm>().get())
            };
            let line = |shown: BandState, band: &crate::logic::document::Band| {
                band.block
                    .filter(|_| shown.is_on())
                    .and_then(|block| state.text_of(&block_id(block)))
                    .map(|text| (text, band.align))
            };
            Seen {
                sheet: [tenths(page.width.get()), tenths(page.height.get())],
                margins: [
                    tenths(page.margin_top.get() + taken(lines.0)),
                    tenths(page.margin_bottom.get() + taken(lines.1)),
                    tenths(page.margin_left.get()),
                    tenths(page.margin_right.get()),
                ],
                source: part.source,
                header: line(part.bands.header_enabled, &part.bands.header),
                footer: line(part.bands.footer_enabled, &part.bands.footer),
                numbers: part.numbers,
            }
        })
        .collect()
}

fn texts(state: &ProseState) -> Vec<String> {
    let of = |id: &BlockId| state.text_of(id);
    state.root_blocks().iter().filter_map(of).collect()
}

/// `PROSE-IO-215`, `PROSE-IO-216`: a section comes back from each file with its
/// page, its header, its footer and its numbers.
#[test]
fn the_sections_of_a_document_go_through_a_file() {
    for (export_as, import_as) in formats() {
        let mut state = report();
        let written = seen(&state);
        assert_eq!(written.len(), 4);
        assert!(written[1].header.is_some() && written[1].footer.is_none());
        let again = imported(export(&mut state, export_as), import_as);
        assert_eq!(seen(&again), written, "{import_as:?}");
        assert_eq!(texts(&again), texts(&state), "{import_as:?}");
    }
}

/// `PROSE-IO-218`: a file with sections, brought into a document that holds
/// text, leaves the page and the bands of the sections of that document.
#[test]
fn a_file_with_sections_keeps_those_of_the_document_it_joins() {
    for (export_as, import_as) in formats() {
        let file = export(&mut report(), export_as);
        let mut state = ProseState::new().expect("a document is built");
        state.set_user_id(ALICE);
        paragraph(&mut state, "Mine");
        let narrow = PageEdit::Sheet {
            width: mm(148.0),
            height: mm(210.0),
        };
        section(&mut state, &[SectionEdit::Page(narrow)], "Mine too");
        let before = seen(&state);
        import_into(&mut state, file, import_as);
        let after = seen(&state);
        assert_eq!(after.len(), 5, "{import_as:?}: three sections more");
        assert_eq!(after[..2], before, "{import_as:?}");
        assert_eq!(after[2].sheet, [2970, 2100], "{import_as:?}");
        // One undo takes the file back, its sections with it.
        state.handle_command(ProseCommand::Undo);
        assert_eq!(seen(&state), before, "{import_as:?}");
    }
}

/// `PROSE-IO-214`: a Markdown and an HTML file hold no page, so an export
/// names each section whose format it loses.
#[test]
fn a_file_without_pages_names_the_sections_it_loses() {
    use crate::message::{ProseConstruct, ProseEvent};
    use ambre_bus::interop::{InteropAnswer, InteropRequest, Outcome};
    let mut state = report();
    for format in [
        ExportFormat::Markdown,
        ExportFormat::Html(ReviewExport::Omitted),
    ] {
        let outcome = state.handle_converted(ProseCommand::Interop(InteropRequest::Export(
            format.clone(),
        )));
        let Some(ProseEvent::Interop(InteropAnswer::ExportReady { report, .. })) =
            outcome.display.into_iter().next()
        else {
            panic!("an export answers with a file");
        };
        let lost = report.count(
            ProseConstruct::Feature(UnsupportedFeature::Section),
            Outcome::Approximated,
        );
        assert_eq!(lost.get(), 3, "{format:?}");
    }
}
