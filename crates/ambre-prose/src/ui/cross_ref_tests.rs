//! What a page paints for a cross reference, from the command to the glyphs.

use super::*;
use crate::logic::ProseState;
use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of, type_in};
use crate::message::{
    BlockId, BlockInit, CrossRefKind, CrossRefTarget, DocChar, HeadingLevel, ProseCommand,
};
use crate::ui::paint::tests::palette;
use crate::ui::tests::append;
use ambre_core::{PrintLength, Pt, View};
use ambre_draw::list::{DrawOp, ListRecorder, PrintDocument, PrintPage, RecorderTables};

/// The text of every glyph the page paints, a missing glyph read as `#`.
fn painted(state: &mut ProseState) -> String {
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(state.shaped_layout());
    let side = PrintLength::<Pt>::new(900.0);
    let mut document = PrintDocument::new(PrintPage {
        width: side,
        height: side,
    });
    let mut tables = RecorderTables::default();
    let mut page = ListRecorder::new(&mut document, &mut tables);
    ui.paint(&mut page, &palette());
    page.finish();
    let mut out = String::new();
    for op in document.pages.iter().flatten() {
        if let DrawOp::Glyphs { glyphs, text, .. } = op {
            out.push_str(text);
            out.extend(
                glyphs
                    .iter()
                    .filter(|glyph| glyph.id.to_usize() == 0)
                    .map(|_| '#'),
            );
        }
    }
    out
}

/// A table of one cell, a paragraph "See ." and a heading "Results" after
/// it, on the faces the application ships.
fn document() -> (ProseState, [BlockId; 3]) {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 1);
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let cell = cell_at(&state, table, 0, 0);
    type_in(&mut state, cell, "In ");
    let cell = crate::logic::outcome::block_id(first_block_of(&state, cell));
    let body = append(&mut state, BlockInit::Paragraph, "See .");
    let heading = append(
        &mut state,
        BlockInit::Heading {
            level: HeadingLevel::H1,
        },
        "Results",
    );
    (state, [cell, body, heading])
}

fn refer(state: &mut ProseState, block: BlockId, pos: u32, target: BlockId, kind: CrossRefKind) {
    state.handle_command(ProseCommand::InsertCrossRef {
        block_id: block,
        pos: Pos::<DocChar>::new(pos),
        target: CrossRefTarget::Block(target),
        kind,
    });
}

/// `PROSE-UI-686`: the page paints the words of the target in the body, a
/// table and a note, and never the sign of a missing glyph. It follows the
/// target at the next pause.
#[test]
fn a_reference_is_painted_as_the_words_it_shows() {
    let (mut state, [cell, body, heading]) = document();
    refer(&mut state, body, 4, heading, CrossRefKind::Words);
    refer(&mut state, cell, 3, heading, CrossRefKind::Words);
    state.handle_command(ProseCommand::InsertFootnote {
        block_id: body,
        pos: Pos::<DocChar>::new(0),
        note_text: "as in ".to_owned(),
    });
    let note = state
        .shaped_layout()
        .layout
        .blocks
        .iter()
        .flat_map(|block| block.notes.clone())
        .next()
        .expect("a note");
    let note = crate::logic::outcome::block_id(note.block_id);
    refer(&mut state, note, 6, heading, CrossRefKind::Words);
    let text = painted(&mut state);
    for wanted in ["See Results.", "In Results", "as in Results"] {
        assert!(text.contains(wanted), "{wanted} in {text}");
    }
    assert!(!text.contains('#'), "a missing glyph in {text}");
    state.handle_command(ProseCommand::InsertText {
        block_id: heading,
        pos: Pos::<DocChar>::ZERO,
        text: "New ".to_owned(),
    });
    state.handle_command(ProseCommand::CountWords);
    let text = painted(&mut state);
    for wanted in ["See New Results.", "In New Results", "as in New Results"] {
        assert!(text.contains(wanted), "{wanted} in {text}");
    }
}

/// `PROSE-UI-686`: the page a reference paints follows its
/// target at the next pause, on the pages and in the flow of a narrow view.
#[test]
fn a_painted_page_number_follows_its_target() {
    for width in [None, Some(Px::<ambre_core::Doc>::new(320.0))] {
        let (mut state, [_, body, heading]) = document();
        state.handle_command(ProseCommand::FlowWidth {
            width,
            anchor: None,
        });
        let _ = painted(&mut state);
        state.handle_command(ProseCommand::CountWords);
        refer(&mut state, body, 4, heading, CrossRefKind::PageNumber);
        assert!(painted(&mut state).contains("See 1."), "{width:?}");
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(body),
            init: BlockInit::PageBreak,
            style_id: None,
        });
        state.handle_command(ProseCommand::CountWords);
        assert!(painted(&mut state).contains("See 2."), "{width:?}");
    }
}

/// `PROSE-UI-686`: a document that opens has no page yet. A reference to one
/// waits, and the first pause of the view gives it its page.
#[test]
fn a_page_reference_of_an_opened_document_takes_its_page_at_the_first_pause() {
    let (mut alice, [_, body, heading]) = document();
    refer(&mut alice, body, 4, heading, CrossRefKind::PageNumber);
    let mut bob = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document");
    bob.load_faces(&crate::logic::layout::fonts::shipped_faces());
    bob.import_snapshot(&alice.export_snapshot())
        .expect("the document opens");
    assert!(painted(&mut bob).contains("See \u{2026}."));
    bob.handle_command(ProseCommand::CountWords);
    assert!(painted(&mut bob).contains("See 1."));
}

/// `PROSE-FEAT-014`: a reference whose target is gone paints one sign, the
/// same on every screen, whatever its reader's language.
#[test]
fn a_broken_reference_paints_its_sign() {
    let (mut state, [_, body, heading]) = document();
    refer(&mut state, body, 4, heading, CrossRefKind::Words);
    assert!(painted(&mut state).contains("See Results."));
    state.handle_command(ProseCommand::DeleteBlock { block_id: heading });
    assert!(painted(&mut state).contains("See [?]."));
}

/// `PROSE-UI-695`: a whole line runs under a reference, in the accent of the
/// page, and a dashed one under a broken one. The text around takes none.
#[test]
fn a_line_runs_under_a_reference() {
    let lines = |state: &mut ProseState| {
        let mut ui = ProseUiState::default();
        ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
        ui.apply_layout(state.shaped_layout());
        let mut surface = ambre_draw::testing::RecordingSurface::new();
        ui.paint(&mut surface, &palette());
        let lines = surface.ops().iter().filter_map(|op| match op {
            ambre_draw::testing::DrawOp::StrokeLine { line, color, .. }
                if *color == palette().accent && line.p0.y == line.p1.y =>
            {
                Some(line.p1.x - line.p0.x)
            }
            _ => None,
        });
        lines.collect::<Vec<_>>()
    };
    let (mut state, [_, body, heading]) = document();
    assert_eq!(lines(&mut state), Vec::<f64>::new());
    refer(&mut state, body, 4, heading, CrossRefKind::Words);
    let whole = lines(&mut state);
    assert!(
        matches!(whole.as_slice(), [width] if *width > 20.0),
        "{whole:?}"
    );
    state.handle_command(ProseCommand::DeleteBlock { block_id: heading });
    let dashes = lines(&mut state);
    assert!(dashes.len() > 1, "{dashes:?}");
    assert!(dashes.iter().all(|width| *width <= 3.0), "{dashes:?}");
}
