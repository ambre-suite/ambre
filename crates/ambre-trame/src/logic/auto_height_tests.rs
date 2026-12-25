use super::MAX_AUTO_HEIGHT;
use crate::logic::test_support::at;
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{LineSize, StylePatch};
use crate::{CellPos, Col, ROW_HEIGHT, Row, SelectionKind, TrameCommand, TrameEvent};
use ambre_core::index::Pos;
use ambre_core::{Doc, FontSize, Px, Wrapping};

/// Four lines at the width of a default column.
const LONG: &str = "several words that a narrow column breaks into a few lines of text";

/// The base face the application ships, read from the workspace tree.
fn faces() -> Vec<ambre_draw::FontFace> {
    ["NotoSans-Regular.ttf", "NotoSans-Bold.ttf"]
        .iter()
        .map(|file| {
            let path = format!("{}/../ambre-app/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
            let bytes = std::fs::read(path).expect("the shipped face reads");
            ambre_draw::FontFace::new(ambre_core::Payload::new(bytes))
        })
        .collect()
}

fn sheet() -> TrameState {
    let mut state = TrameState::new();
    state.load_faces(&faces());
    state
}

fn put(state: &mut TrameState, cell: CellPos, text: &str) -> TrameOutcome {
    state.handle_command(TrameCommand::SetCellText {
        row: cell.row,
        col: cell.col,
        text: text.to_owned(),
    })
}

fn select(state: &mut TrameState, from: CellPos, to: CellPos) {
    state.handle_command(TrameCommand::SetActiveCell {
        row: from.row,
        col: from.col,
        corner_row: to.row,
        corner_col: to.col,
        extra: Vec::new(),
        kind: SelectionKind::Cells,
    });
}

fn style(state: &mut TrameState, cell: CellPos, patch: StylePatch) {
    select(state, cell, cell);
    state.handle_command(TrameCommand::SetCellStyle { patch });
}

fn wrap(state: &mut TrameState, cell: CellPos) {
    style(
        state,
        cell,
        StylePatch {
            wrap: Some(Wrapping::Wrap),
            ..StylePatch::default()
        },
    );
}

/// The heights the window of `rows` rows from `top` is served with.
fn served(state: &mut TrameState, top: u32, rows: u32) -> Vec<f32> {
    state
        .handle_command(TrameCommand::ScrollViewport {
            version: ambre_core::Seq::ZERO,
            row_start: Pos::<Row>::new(top),
            row_end: Pos::<Row>::new(top + rows - 1),
            col_start: Pos::<Col>::ZERO,
            col_end: Pos::<Col>::new(5),
        })
        .display
        .into_iter()
        .find_map(|event| match event {
            TrameEvent::ViewportData { row_heights, .. } => Some(row_heights),
            _ => None,
        })
        .expect("the window is served")
        .into_iter()
        .map(Px::get)
        .collect()
}

fn height(state: &mut TrameState, row: u32) -> f32 {
    served(state, row, 1)[0]
}

fn width(state: &mut TrameState, col: u32, width: f32) {
    let sheet_id = state.active_sheet.clone();
    state.handle_command(TrameCommand::ResizeCol {
        version: ambre_core::Seq::ZERO,
        sheet_id,
        col: Pos::<Col>::new(col),
        width: Px::<Doc>::new(width),
    });
}

fn repaints_whole(outcome: &TrameOutcome) -> bool {
    outcome
        .display
        .iter()
        .any(|event| matches!(event, TrameEvent::DataReset))
}

/// Runs the slices the loop would, and counts the re-fetches they owe.
fn settle_heights(state: &mut TrameState) -> usize {
    let mut resets = 0;
    while state.has_pending_work() {
        resets += usize::from(repaints_whole(&state.resume()));
    }
    resets
}

fn peer_of(from: &TrameState) -> TrameState {
    let mut peer = sheet();
    peer.import_snapshot(&from.export_snapshot())
        .expect("the peer opens the sheet");
    peer
}

/// `TRAME-UI-272`: the row follows its tallest cell through an edit, a wrap,
/// a font size, a column width, a merge and an undo.
#[test]
fn a_row_takes_the_height_of_its_tallest_cell() {
    let mut state = sheet();
    let default = ROW_HEIGHT.get();
    put(&mut state, at(1, 0), LONG);
    put(&mut state, at(1, 1), "short");
    assert_eq!(served(&mut state, 0, 3), [default; 3], "no wrap, one line");

    wrap(&mut state, at(1, 0));
    let wrapped = height(&mut state, 1);
    assert!(wrapped > 2.0 * default, "{wrapped}");
    state.handle_command(TrameCommand::Undo);
    assert_eq!(height(&mut state, 1), default, "the undo of the wrap");
    state.handle_command(TrameCommand::Redo);
    assert_eq!(height(&mut state, 1), wrapped);

    width(&mut state, 0, 1_000.0);
    assert_eq!(
        height(&mut state, 1),
        default,
        "a wide column needs one line"
    );
    width(&mut state, 0, 60.0);
    assert!(height(&mut state, 1) > wrapped, "a narrow one needs more");
    state.handle_command(TrameCommand::Undo);
    state.handle_command(TrameCommand::Undo);

    // A block of one row wraps over its whole width.
    put(&mut state, at(1, 1), "");
    select(&mut state, at(1, 0), at(1, 3));
    state.handle_command(TrameCommand::MergeSelection);
    let merged = height(&mut state, 1);
    assert!(merged < wrapped, "{merged} under {wrapped}");

    put(&mut state, at(2, 0), "big");
    style(
        &mut state,
        at(2, 0),
        StylePatch {
            size: Some(Some(FontSize::from_whole_points(30))),
            ..StylePatch::default()
        },
    );
    assert_eq!(height(&mut state, 2), (40.0_f32 * 1.362 + 6.0).ceil());
    put(&mut state, at(4, 0), "one\ntwo");
    assert!(height(&mut state, 4) > default, "a line break");
}

/// `TRAME-UI-272`: a block over several rows asks nothing of its first row,
/// a wrapped number stays on one line, and no text passes the bound.
#[test]
fn a_tall_block_and_a_number_ask_for_no_height() {
    let mut state = sheet();
    put(&mut state, at(0, 0), LONG);
    wrap(&mut state, at(0, 0));
    select(&mut state, at(0, 0), at(3, 0));
    state.handle_command(TrameCommand::MergeSelection);
    put(&mut state, at(4, 0), "123456789012345678901234567890");
    wrap(&mut state, at(4, 0));
    assert_eq!(served(&mut state, 0, 5), [ROW_HEIGHT.get(); 5]);
    put(&mut state, at(5, 0), &LONG.repeat(80));
    wrap(&mut state, at(5, 0));
    assert_eq!(height(&mut state, 5), MAX_AUTO_HEIGHT.get());
}

/// `TRAME-UI-272`: an edit that moves a shown row repaints the whole window.
/// So does a peer's, and one in a column out of the window. An edit that
/// moves none repaints its cell alone.
#[test]
fn an_edit_that_moves_a_height_repaints_the_window() {
    let mut state = sheet();
    put(&mut state, at(1, 9), "short");
    wrap(&mut state, at(1, 9));
    let mut peer = peer_of(&state);
    served(&mut state, 0, 5);
    served(&mut peer, 0, 5);
    let same = put(&mut state, at(1, 9), "other");
    assert!(!repaints_whole(&same));
    let grown = put(&mut state, at(1, 9), LONG);
    assert!(repaints_whole(&grown));
    let deltas = [same, grown].map(|edit| edit.update.expect("the edit is written"));
    let events = peer.apply_remote_batch(&deltas);
    assert!(
        events.iter().any(|e| matches!(e, TrameEvent::DataReset)),
        "{events:?}"
    );
    let tall = height(&mut state, 1);
    assert!(tall > ROW_HEIGHT.get());
    assert_eq!(height(&mut peer, 1), tall, "both show one height");
}

/// `TRAME-UI-273`: opening, scrolling and editing write no height. Two peers
/// that measured the same sheet hold one document.
#[test]
fn an_automatic_height_is_never_written() {
    let mut state = sheet();
    put(&mut state, at(1, 0), LONG);
    wrap(&mut state, at(1, 0));
    let mut peer = peer_of(&state);
    let before = peer.doc.state_frontiers();
    assert_eq!(height(&mut peer, 1), height(&mut state, 1));
    assert_eq!(
        peer.doc.state_frontiers(),
        before,
        "a reader writes nothing"
    );
    assert!(state.row_heights.is_empty() && peer.row_heights.is_empty());
    let mut again = TrameState::new();
    again
        .import_snapshot(&state.export_snapshot())
        .expect("the sheet opens");
    assert!(again.row_heights.is_empty(), "the document holds no height");
}

/// `TRAME-UI-263`: a height set by hand stays whatever the text, until the
/// double press gives the row back. One undo restores the height set.
#[test]
fn a_height_set_by_hand_stays_until_the_row_is_fitted() {
    let mut state = sheet();
    put(&mut state, at(0, 0), LONG);
    wrap(&mut state, at(0, 0));
    let asked = height(&mut state, 0);
    select(&mut state, at(0, 0), at(0, 0));
    state.handle_command(TrameCommand::SizeSelection {
        size: LineSize::RowHeight(Px::<Doc>::new(30.0)),
    });
    put(&mut state, at(0, 0), &LONG.repeat(2));
    assert_eq!(height(&mut state, 0), 30.0);
    put(&mut state, at(0, 0), LONG);
    let fit = TrameCommand::FitRow {
        sheet_id: state.active_sheet.clone(),
        row: Pos::<Row>::ZERO,
    };
    assert!(state.handle_command(fit.clone()).update.is_some());
    assert_eq!(height(&mut state, 0), asked);
    let mut peer = peer_of(&state);
    assert_eq!(height(&mut peer, 0), asked, "the peer loses the height too");
    assert!(
        state.handle_command(fit).update.is_none(),
        "a row nobody sized writes nothing"
    );
    state.handle_command(TrameCommand::Undo);
    assert_eq!(height(&mut state, 0), 30.0);
}

/// `TRAME-UI-265`: with no face every row keeps the default. The first face
/// that moves a shown row owes one re-fetch, and a later one owes none.
#[test]
fn a_face_that_lands_measures_the_shown_rows_again() {
    let mut state = TrameState::new();
    put(&mut state, at(0, 0), LONG);
    wrap(&mut state, at(0, 0));
    assert_eq!(height(&mut state, 0), ROW_HEIGHT.get());
    assert_eq!(settle_heights(&mut state), 0, "no face landed");
    state.load_faces(&faces());
    assert_eq!(settle_heights(&mut state), 1);
    assert!(height(&mut state, 0) > ROW_HEIGHT.get());
    state.load_faces(&faces());
    assert_eq!(settle_heights(&mut state), 0, "no row moved");
}

/// `TRAME-UI-264`: a pass shapes a bounded number of texts. The rows on screen
/// come first, the others wait for the next slices, and one re-fetch shows
/// them. The re-fetch owes nothing more.
#[test]
fn a_window_of_long_texts_is_measured_in_slices() {
    let mut state = sheet();
    for row in 0..90 {
        for col in 0..5 {
            put(&mut state, at(row, col), &format!("{row} {col} {LONG}"));
        }
    }
    select(&mut state, at(0, 0), at(89, 4));
    state.handle_command(TrameCommand::SetCellStyle {
        patch: StylePatch {
            wrap: Some(Wrapping::Wrap),
            ..StylePatch::default()
        },
    });
    // Rows 31 to 90: the first screen of them stands above the visible ones.
    let first = served(&mut state, 30, 60);
    let shaped = state.auto.measurer.as_ref().unwrap().layouts.cache_size();
    assert!((128..133).contains(&shaped.get()), "{shaped:?} texts");
    let tall = |heights: &[f32]| heights.iter().filter(|h| **h > ROW_HEIGHT.get()).count();
    assert_eq!(tall(&first[..20]), 0, "the rows above wait");
    assert_eq!(tall(&first[20..45]), 25, "the rows on screen are measured");
    assert!(state.has_pending_work(), "the loop comes back unasked");
    assert_eq!(settle_heights(&mut state), 1);
    assert_eq!(tall(&served(&mut state, 30, 60)), 60);
    assert!(!state.has_pending_work(), "the re-fetch owes nothing");
}

/// `TRAME-UI-264`: a window measures its own rows alone, whatever the sheet
/// holds under and over it.
#[test]
fn a_window_measures_its_own_rows_alone() {
    let mut state = sheet();
    for row in 0..200 {
        put(&mut state, at(row, 0), &format!("{row} {LONG}"));
        wrap(&mut state, at(row, 0));
    }
    let shaped = |state: &TrameState| {
        let measurer = state.auto.measurer.as_ref().expect("the faces landed");
        measurer.layouts.cache_size().get()
    };
    assert_eq!(
        shaped(&state),
        0,
        "an edit out of any window shapes nothing"
    );
    served(&mut state, 50, 20);
    assert_eq!(shaped(&state), 20);
    assert_eq!(state.auto.tall.len(), 20);
    served(&mut state, 55, 20);
    assert_eq!(shaped(&state), 25, "a scroll shapes the entering rows");
}

/// `TRAME-IO-129`: an export cuts its pages on the heights the text asks
/// for, whether or not a window showed the rows. It measures a long range in
/// slices, and writes nothing.
#[test]
fn an_export_cuts_its_pages_on_the_heights_of_the_text() {
    use crate::message::PdfExport;
    use crate::{PrintPace, TrameState as State};
    let mut font_cx = ambre_draw::sealed_font_context();
    for face in faces() {
        ambre_draw::register_face(&mut font_cx, &face);
    }
    let mut slices = |state: &mut State| {
        state.print_start(PdfExport::default()).expect("it starts");
        let mut count = 0;
        while state.is_printing() {
            let _ = state.print_slice(&mut font_cx, PrintPace::Slice);
            count += 1;
        }
        count
    };
    let mut state = sheet();
    for row in 0..60 {
        put(&mut state, at(row, 0), LONG);
    }
    assert_eq!(slices(&mut state), 2, "sixty rows of one line");
    for row in 0..60 {
        wrap(&mut state, at(row, 0));
    }
    let before = state.doc.state_frontiers();
    let pages = slices(&mut state);
    assert!(pages > 4, "{pages} pages of wrapped rows");
    assert_eq!(state.doc.state_frontiers(), before);
    // A far cell: two slices measure before the pages, one page each, follow.
    let mut long = sheet();
    put(&mut long, at(1_100, 0), "end");
    let per_page = 1_101_u32.div_ceil(slices(&mut long) - 2);
    assert!((35..=45).contains(&per_page), "{per_page} rows a page");
}
