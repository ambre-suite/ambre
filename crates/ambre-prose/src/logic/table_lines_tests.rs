use ambre_core::Rgb;

use super::*;
use crate::logic::layout::pass::cell_style;
use crate::logic::tables::tests::{
    cell_at, document_with_table, first_block_of, pos, texts, type_in,
};
use crate::message::{BlockInit, CellFormat, MergeMode, ProseCommand};

fn lines(
    state: &mut ProseState,
    table: TreeID,
    start: (u32, u32),
    end: (u32, u32),
    side: LineSide,
) -> ProseOutcome {
    state.handle_command(ProseCommand::InsertTableLines {
        table_id: block_id(table),
        start: pos(start),
        end: pos(end),
        side,
    })
}

fn drop(state: &mut ProseState, table: TreeID, start: (u32, u32), end: (u32, u32), axis: LineAxis) {
    state.handle_command(ProseCommand::DeleteTableLines {
        table_id: block_id(table),
        start: pos(start),
        end: pos(end),
        axis,
    });
}

/// A table of `rows` by `cols` whose cell at (row, col) reads "rc".
fn labelled(rows: u32, cols: u32) -> (ProseState, TreeID) {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), rows, cols);
    for row in 0..rows as usize {
        for col in 0..cols as usize {
            let cell = cell_at(&state, table, row, col);
            type_in(&mut state, cell, &format!("{row}{col}"));
        }
    }
    (state, table)
}

fn row_texts(state: &ProseState, table: TreeID) -> Vec<String> {
    texts(state, table)
        .into_iter()
        .map(|row| row.join(","))
        .collect()
}

/// An insert above or below puts one row for each row the selection spans
/// (`PROSE-FEAT-412`).
#[test]
fn an_insert_puts_one_row_for_each_row_the_selection_spans() {
    let (mut state, table) = labelled(3, 2);
    lines(&mut state, table, (0, 0), (1, 1), LineSide::Below);
    assert_eq!(
        row_texts(&state, table),
        ["00,01", "10,11", ",", ",", "20,21"]
    );
    lines(&mut state, table, (0, 0), (0, 0), LineSide::Above);
    assert_eq!(
        row_texts(&state, table)[..2],
        [",".to_owned(), "00,01".to_owned()]
    );
}

/// An insert left or right puts one column for each column the selection
/// spans (`PROSE-FEAT-413`).
#[test]
fn an_insert_puts_one_column_for_each_column_the_selection_spans() {
    let (mut state, table) = labelled(2, 3);
    lines(&mut state, table, (0, 1), (1, 2), LineSide::Left);
    assert_eq!(row_texts(&state, table), ["00,,,01,02", "10,,,11,12"]);
    lines(&mut state, table, (0, 0), (0, 0), LineSide::Right);
    assert_eq!(row_texts(&state, table)[0], "00,,,,01,02");
    assert_eq!(state.column_widths(&table).len(), 6);
}

/// Delete row removes every row the selection spans, in one undo item
/// (`PROSE-FEAT-414`).
#[test]
fn delete_row_removes_every_row_the_selection_spans_in_one_undo_item() {
    let (mut state, table) = labelled(4, 2);
    drop(&mut state, table, (1, 0), (2, 1), LineAxis::Rows);
    assert_eq!(row_texts(&state, table), ["00,01", "30,31"]);
    state.handle_command(ProseCommand::Undo);
    assert_eq!(row_texts(&state, table).len(), 4);
}

/// Delete column removes every column the selection spans, in one undo
/// item (`PROSE-FEAT-415`).
#[test]
fn delete_column_removes_every_column_the_selection_spans_in_one_undo_item() {
    let (mut state, table) = labelled(2, 4);
    drop(&mut state, table, (0, 1), (1, 2), LineAxis::Cols);
    assert_eq!(row_texts(&state, table), ["00,03", "10,13"]);
    assert_eq!(state.column_widths(&table).len(), 2);
    state.handle_command(ProseCommand::Undo);
    assert_eq!(row_texts(&state, table), ["00,01,02,03", "10,11,12,13"]);
}

/// Delete table removes the table and every block under it
/// (`PROSE-FEAT-424`), and changes no block outside it (`PROSE-FEAT-426`).
#[test]
fn delete_table_removes_it_and_no_other_block() {
    let (mut state, table) = labelled(2, 2);
    let before: Vec<_> = state
        .root_blocks()
        .into_iter()
        .filter(|b| *b != block_id(table))
        .collect();
    let texts_before: Vec<_> = before.iter().map(|b| state.text_of(b)).collect();
    state.handle_command(ProseCommand::DeleteTable {
        table_id: block_id(table),
    });
    assert_eq!(state.root_blocks(), before);
    let texts_after: Vec<_> = before.iter().map(|b| state.text_of(b)).collect();
    assert_eq!(texts_after, texts_before);
    assert!(state.grid_of(&table).is_none());
}

fn caret(outcome: &ProseOutcome) -> Option<(crate::message::BlockId, Pos<DocChar>)> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::CaretPlaced { block, offset } => Some((*block, *offset)),
        _ => None,
    })
}

/// After a delete, the caret lands at the start of the block after the
/// table, else at the end of the block before it (`PROSE-FEAT-425`).
#[test]
fn after_a_delete_the_caret_lands_beside_the_table() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 1);
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: first,
        pos: Pos::<DocChar>::ZERO,
        text: "Intro".to_owned(),
    });
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(block_id(table)),
        init: BlockInit::Paragraph,
        style_id: None,
    });
    let after = *state.root_blocks().last().expect("a block after");
    let outcome = state.handle_command(ProseCommand::DeleteTable {
        table_id: block_id(table),
    });
    assert_eq!(caret(&outcome), Some((after, Pos::<DocChar>::ZERO)));
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 1);
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: first,
        pos: Pos::<DocChar>::ZERO,
        text: "Intro".to_owned(),
    });
    let outcome = state.handle_command(ProseCommand::DeleteTable {
        table_id: block_id(table),
    });
    assert_eq!(caret(&outcome), Some((first, Pos::<DocChar>::new(5))));
}

/// The text of a footnote is no block after the table: Enter would be refused
/// there (`PROSE-FEAT-425`).
#[test]
fn after_a_delete_the_caret_never_lands_in_a_note() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 1);
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertFootnote {
        block_id: first,
        pos: Pos::<DocChar>::ZERO,
        note_text: "note".to_owned(),
    });
    let outcome = state.handle_command(ProseCommand::DeleteTable {
        table_id: block_id(table),
    });
    // The call of the note is the one character of the paragraph.
    assert_eq!(caret(&outcome), Some((first, Pos::<DocChar>::new(1))));
}

/// Clearing cells leaves one empty paragraph in each selected cell
/// (`PROSE-FEAT-427`). The grid, the widths, the merges and the format of
/// each cell stay (`PROSE-FEAT-428`).
#[test]
fn clearing_cells_leaves_one_empty_paragraph_and_keeps_the_rest() {
    let (mut state, table) = labelled(3, 3);
    let cell = cell_at(&state, table, 0, 0);
    let first = first_block_of(&state, cell);
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: Some(block_id(cell)),
        after_id: Some(block_id(first)),
        init: BlockInit::Paragraph,
        style_id: None,
    });
    state.handle_command(ProseCommand::MergeTableCells {
        table_id: block_id(table),
        start: pos((2, 0)),
        end: pos((2, 1)),
        mode: MergeMode::All,
    });
    state.handle_command(ProseCommand::FormatTableCells {
        table_id: block_id(table),
        start: pos((0, 0)),
        end: pos((0, 0)),
        format: CellFormat::Fill(Some(Rgb::from_bits(0xfb_e7d2))),
    });
    let tree = || document::blocks(state.document());
    let regions = document::regions(&tree(), &table);
    let widths = state.column_widths(&table);
    state.handle_command(ProseCommand::ClearTableCells {
        table_id: block_id(table),
        start: pos((0, 0)),
        end: pos((1, 1)),
    });
    let tree = document::blocks(state.document());
    for (row, col) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        let blocks = document::children_of(&tree, Some(cell_at(&state, table, row, col)));
        assert_eq!(blocks.len(), 1, "({row}, {col})");
        assert_eq!(state.text_of(&block_id(blocks[0])).as_deref(), Some(""));
    }
    // The region outside the selection keeps its text.
    assert_eq!(row_texts(&state, table)[2], "20,,22");
    assert_eq!(document::regions(&tree, &table), regions);
    assert_eq!(state.column_widths(&table), widths);
    let fill = cell_style(&tree, &cell_at(&state, table, 0, 0))
        .fill
        .map(|f| f.rgb());
    assert_eq!(fill, Some(Rgb::from_bits(0xfb_e7d2)));
}

/// `PROSE-FEAT-489`: a deleted row or column puts the caret in the cell that
/// took its place, else in the last one. A table deleted with its last line
/// takes no caret.
#[test]
fn a_deleted_line_puts_the_caret_in_the_cell_that_took_its_place() {
    let cases = [
        ((0, 1), (0, 1), LineAxis::Rows, Some("11")),
        ((2, 0), (2, 0), LineAxis::Rows, Some("10")),
        ((1, 0), (1, 1), LineAxis::Cols, Some("12")),
        ((1, 2), (1, 2), LineAxis::Cols, Some("11")),
        ((0, 0), (2, 0), LineAxis::Rows, None),
    ];
    for (start, end, axis, lands) in cases {
        let (mut state, table) = labelled(3, 3);
        let outcome = state.handle_command(ProseCommand::DeleteTableLines {
            table_id: block_id(table),
            start: pos(start),
            end: pos(end),
            axis,
        });
        let caret = outcome.display.iter().find_map(|event| match event {
            ProseEvent::CaretPlaced { block, offset } => {
                assert_eq!(*offset, Pos::<DocChar>::ZERO);
                state.text_of(block)
            }
            _ => None,
        });
        assert_eq!(caret.as_deref(), lands, "{start:?} {end:?} {axis:?}");
    }
}
