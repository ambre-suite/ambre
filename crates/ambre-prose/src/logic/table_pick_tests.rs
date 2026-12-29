use ambre_bus::app::grid::{Col, Row};
use ambre_core::index::{Len, Pos};
use ambre_core::{PrintLength, Pt};
use loro::TreeID;

use super::*;
use crate::logic::outcome::tree_id;
use crate::message::{ProseCommand, ProseEvent};

/// A document of two paragraphs, `one` then `two`, and the first.
fn two_paragraphs() -> (ProseState, TreeID) {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: first,
        pos: Pos::ZERO,
        text: "one".into(),
    });
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: crate::message::BlockInit::Paragraph,
        style_id: None,
    });
    (state, tree_id(first))
}

fn pick(state: &mut ProseState, after: TreeID, rows: u32, cols: u32) -> ProseOutcome {
    state.handle_command(ProseCommand::PickTable {
        after_id: block_id(after),
        rows: Len::<Row>::new(rows),
        cols: Len::<Col>::new(cols),
    })
}

/// `PROSE-FEAT-437`, `PROSE-FEAT-441`: a pick inserts a table of that size
/// right after the block of the caret. No other block changes.
#[test]
fn a_pick_inserts_a_table_of_that_size_after_the_block_of_the_caret() {
    let (mut state, first) = two_paragraphs();
    let before = state.root_blocks();
    let text = state.body_of(&first).map(|t| t.to_string());
    assert!(pick(&mut state, first, 2, 3).update.is_some());
    let after = state.root_blocks();
    assert_eq!(after.len(), before.len() + 1);
    assert_eq!(after[0], before[0]);
    assert_eq!(after[2..], before[1..], "the blocks after it stay");
    let table = tree_id(after[1]);
    let tree = document::blocks(&state.doc);
    let grid = Grid::read(&tree, &table).expect("a table");
    assert_eq!(grid.rows.len(), 2);
    assert_eq!(state.column_widths(&table).len(), 3);
    assert_eq!(
        state.body_of(&first).map(|t| t.to_string()),
        text,
        "the block of the caret keeps its text"
    );
}

/// `PROSE-FEAT-438`: a new table fills the text column, every column one
/// share of it.
#[test]
fn a_new_table_fills_the_text_column_in_equal_shares() {
    let (mut state, first) = two_paragraphs();
    pick(&mut state, first, 1, 4);
    let table = tree_id(state.root_blocks()[1]);
    let share = state.text_column(&table).get() / 4.0;
    assert_eq!(
        state.column_widths(&table),
        vec![PrintLength::<Pt>::new(share); 4]
    );
}

/// `PROSE-FEAT-439`: the caret lands at the start of the first cell.
#[test]
fn the_caret_lands_in_the_first_cell() {
    let (mut state, first) = two_paragraphs();
    let outcome = pick(&mut state, first, 2, 2);
    let table = tree_id(state.root_blocks()[1]);
    let first_cell = crate::logic::tables::tests::cell_at(&state, table, 0, 0);
    let block = crate::logic::tables::tests::first_block_of(&state, first_cell);
    assert!(outcome.display.contains(&ProseEvent::CaretPlaced {
        block: block_id(block),
        offset: Pos::ZERO,
    }));
}

/// `PROSE-FEAT-440`: past 64 columns or 1 000 rows, the pick writes
/// nothing.
#[test]
fn a_size_past_the_bounds_writes_nothing() {
    let (mut state, first) = two_paragraphs();
    let blocks = state.root_blocks();
    for (rows, cols) in [(1, 65), (1_001, 1), (0, 3)] {
        assert!(pick(&mut state, first, rows, cols).update.is_none());
    }
    assert_eq!(state.root_blocks(), blocks);
    assert!(
        pick(&mut state, first, 1_000, 64).update.is_some(),
        "the bounds hold"
    );
}
