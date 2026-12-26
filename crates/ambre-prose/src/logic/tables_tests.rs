use super::*;
use crate::logic::outcome::{block_id, tree_id};
use crate::message::DocChar;
use crate::message::ProseCommand;
use crate::message::{CellBorder, MergeMode, ProseEvent, VAlign};
use ambre_core::crdt::CrdtName as _;
use ambre_core::{Rgb, StepDirection};
use loro::LoroValue;

/// The first table at the root of the document.
pub(crate) fn the_table(state: &ProseState) -> TreeID {
    let tree = document::blocks(state.document());
    document::roots(&tree)
        .into_iter()
        .find(|id| document::block_type_of(&tree, id) == Some(BlockType::Table))
        .expect("the document holds a table")
}

/// The cell at a row and a column.
pub(crate) fn cell_at(state: &ProseState, table: TreeID, row: usize, col: usize) -> TreeID {
    state
        .grid_of(&table)
        .and_then(|grid| {
            grid.cell(CellPos::new(
                Pos::<Row>::from_usize(row),
                Pos::<Col>::from_usize(col),
            ))
        })
        .expect("the grid holds that cell")
}

/// The first text block of a cell.
pub(crate) fn first_block_of(state: &ProseState, cell: TreeID) -> TreeID {
    block_in(state, cell).expect("a cell holds a paragraph")
}

/// The first text block of a cell, `None` when the cell lost its last one.
pub(crate) fn block_in(state: &ProseState, cell: TreeID) -> Option<TreeID> {
    first_text_block(&document::blocks(state.document()), &cell)
}

/// A document holding one table of `rows` by `cols` after its paragraph.
pub(crate) fn document_with_table(
    peer: ambre_core::PeerId,
    rows: u32,
    cols: u32,
) -> (ProseState, TreeID) {
    let mut state = ProseState::with_peer(peer).expect("a document is built");
    let root = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(root),
        rows: Len::<Row>::new(rows),
        cols: Len::<Col>::new(cols),
    });
    let table = the_table(&state);
    (state, table)
}

/// Type into the paragraph of one cell.
pub(crate) fn type_in(
    state: &mut ProseState,
    cell: TreeID,
    text: &str,
) -> Option<ambre_core::Payload<ambre_core::DeltaBytes>> {
    let block = first_block_of(state, cell);
    state
        .handle_command(ProseCommand::InsertText {
            block_id: block_id(block),
            pos: Pos::<DocChar>::ZERO,
            text: text.to_owned(),
        })
        .update
}

/// The text of every cell, row by row.
pub(crate) fn texts(state: &ProseState, table: TreeID) -> Vec<Vec<String>> {
    let grid = state.grid_of(&table).expect("a table");
    grid.cells
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| {
                    let block = first_block_of(state, *cell);
                    state.text_of(&block_id(block)).unwrap_or_default()
                })
                .collect()
        })
        .collect()
}

fn row_lengths(state: &ProseState, table: TreeID) -> Vec<usize> {
    state
        .grid_of(&table)
        .expect("a table")
        .cells
        .iter()
        .map(Vec::len)
        .collect()
}

fn refusal(outcome: &ProseOutcome) -> Option<ProseRefusal> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Error(error) => Some(error.reason.clone()),
        _ => None,
    })
}

fn merge(
    state: &mut ProseState,
    table: TreeID,
    start: (u32, u32),
    end: (u32, u32),
) -> ProseOutcome {
    state.handle_command(ProseCommand::MergeTableCells {
        table_id: block_id(table),
        start: pos(start),
        end: pos(end),
        mode: MergeMode::All,
    })
}

/// The grid position at a row and a column.
pub(crate) fn pos((row, col): (u32, u32)) -> CellPos {
    CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col))
}

// -- the state -------------------------------------------------------

#[test]
fn a_new_table_holds_one_cell_per_column_in_every_row() {
    let (state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 4);
    assert_eq!(row_lengths(&state, table), vec![4, 4, 4]);
    assert_eq!(state.column_widths(&table).len(), 4);
}

#[test]
fn every_table_command_leaves_every_row_one_cell_per_column() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    let first_row = state.grid_of(&table).expect("a table").rows[0];
    for command in [
        ProseCommand::InsertTableRow {
            table_id: block_id(table),
            after_row: Some(block_id(first_row)),
        },
        ProseCommand::InsertTableCol {
            table_id: block_id(table),
            at_col: Pos::<Col>::new(1),
            width: None,
        },
        ProseCommand::DeleteTableCol {
            table_id: block_id(table),
            col_index: Pos::<Col>::new(0),
        },
        ProseCommand::DeleteTableRow {
            row_id: block_id(first_row),
        },
    ] {
        state.handle_command(command);
        let widths = state.column_widths(&table).len();
        assert!(row_lengths(&state, table).iter().all(|len| *len == widths));
    }
}

#[test]
fn a_table_of_no_row_or_no_column_is_refused() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    for (rows, cols) in [(0, 3), (3, 0)] {
        let outcome = state.handle_command(ProseCommand::InsertTable {
            parent_id: None,
            after_id: None,
            rows: Len::<Row>::new(rows),
            cols: Len::<Col>::new(cols),
        });
        assert_eq!(
            refusal(&outcome),
            Some(ProseRefusal::BadTableValue(TableValue::Size {
                rows: Len::<Row>::new(rows),
                cols: Len::<Col>::new(cols),
            }))
        );
        assert!(outcome.update.is_none());
    }
}

#[test]
fn a_region_is_stored_as_two_corners_and_a_stamp_alone() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 3);
    merge(&mut state, table, (0, 0), (1, 1));
    let tree = document::blocks(state.document());
    let map = document::merged_read(&tree, &table).expect("a region map");
    let LoroValue::Map(entries) = map.get_value() else {
        panic!("the region map reads as a map");
    };
    assert_eq!(entries.len(), 1);
    let (anchor, record) = entries.iter().next().expect("one region");
    assert_eq!(anchor, &cell_at(&state, table, 0, 0).to_string());
    let LoroValue::Map(record) = record else {
        panic!("a region is a record");
    };
    let mut keys: Vec<&str> = record.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            document::RegionKey::Extent.as_str(),
            document::RegionKey::Stamp.as_str()
        ]
    );
}

#[test]
fn the_regions_that_stand_are_decided_by_the_records_and_the_grid() {
    // Two records, the same grid: the answer is a function of the two, and
    // no text of any cell moves it.
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    merge(&mut state, table, (0, 0), (1, 1));
    let before = state.merged_rects(&table);
    let cell = cell_at(&state, table, 1, 1);
    let tree = document::blocks(state.document());
    let paragraph = first_text_block(&tree, &cell).expect("a paragraph");
    document::get_block_text(state.document(), &paragraph)
        .insert(0, "masked")
        .expect("a write");
    state.document().commit();
    assert_eq!(state.merged_rects(&table), before);
}

// -- insert a row or a column -----------------------------------------

#[test]
fn a_column_insert_splices_one_width_beside_the_cells() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    state.handle_command(ProseCommand::ResizeTableCol {
        table_id: block_id(table),
        col_index: Pos::<Col>::new(1),
        width: PrintLength::<Pt>::new(100.0),
    });
    let first = cell_at(&state, table, 0, 0);
    type_in(&mut state, first, "kept");
    state.handle_command(ProseCommand::InsertTableCol {
        table_id: block_id(table),
        at_col: Pos::<Col>::new(1),
        width: Some(PrintLength::<Pt>::new(50.0)),
    });
    assert_eq!(
        state.column_widths(&table),
        vec![
            document::DEFAULT_COLUMN_WIDTH,
            PrintLength::<Pt>::new(50.0),
            PrintLength::<Pt>::new(100.0)
        ]
    );
    assert_eq!(row_lengths(&state, table), vec![3, 3]);
    assert_eq!(texts(&state, table)[0], vec!["kept", "", ""]);
}

#[test]
fn a_column_insert_carrying_no_width_takes_the_default() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 1);
    state.handle_command(ProseCommand::InsertTableCol {
        table_id: block_id(table),
        at_col: Pos::<Col>::new(0),
        width: None,
    });
    assert_eq!(
        state.column_widths(&table),
        vec![document::DEFAULT_COLUMN_WIDTH; 2]
    );
}

#[test]
fn a_column_insert_past_the_grid_is_refused_and_reported() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    let outcome = state.handle_command(ProseCommand::InsertTableCol {
        table_id: block_id(table),
        at_col: Pos::<Col>::new(3),
        width: None,
    });
    assert_eq!(refusal(&outcome), Some(ProseRefusal::OutsideTheGrid));
    assert!(outcome.update.is_none());
    assert_eq!(row_lengths(&state, table), vec![2, 2]);
}

#[test]
fn an_insert_leaves_widths_texts_and_corners_alone() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 3);
    merge(&mut state, table, (0, 0), (2, 1));
    let corner = cell_at(&state, table, 2, 2);
    type_in(&mut state, corner, "text");
    let regions = state.regions_of(&table);
    let widths = state.column_widths(&table);
    let second_row = state.grid_of(&table).expect("a table").rows[1];
    state.handle_command(ProseCommand::InsertTableRow {
        table_id: block_id(table),
        after_row: Some(block_id(second_row)),
    });
    assert_eq!(state.regions_of(&table), regions);
    assert_eq!(state.column_widths(&table), widths);
    assert_eq!(texts(&state, table)[3][2], "text");
    state.handle_command(ProseCommand::InsertTableCol {
        table_id: block_id(table),
        at_col: Pos::<Col>::new(1),
        width: Some(PrintLength::<Pt>::new(10.0)),
    });
    assert_eq!(state.regions_of(&table), regions);
    assert_eq!(texts(&state, table)[3][3], "text");
    // The region grew by what fell between its corners (`PROSE-FEAT-230`
    // on one peer).
    let (_, rect) = state.merged_rects(&table)[0];
    assert_eq!(rect.bottom_right, pos((3, 2)));
}

// -- delete a row or a column -----------------------------------------

#[test]
fn a_column_delete_removes_one_width_beside_the_cells() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 3);
    state.handle_command(ProseCommand::ResizeTableCol {
        table_id: block_id(table),
        col_index: Pos::<Col>::new(2),
        width: PrintLength::<Pt>::new(30.0),
    });
    state.handle_command(ProseCommand::DeleteTableCol {
        table_id: block_id(table),
        col_index: Pos::<Col>::new(1),
    });
    assert_eq!(
        state.column_widths(&table),
        vec![document::DEFAULT_COLUMN_WIDTH, PrintLength::<Pt>::new(30.0)]
    );
    assert_eq!(row_lengths(&state, table), vec![2, 2]);
}

#[test]
fn deleting_a_corner_drops_the_region_and_frees_its_cells() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 3);
    merge(&mut state, table, (0, 1), (1, 2));
    let first_row = state.grid_of(&table).expect("a table").rows[0];
    state.handle_command(ProseCommand::DeleteTableRow {
        row_id: block_id(first_row),
    });
    assert!(state.regions_of(&table).is_empty());
    assert!(state.merged_rects(&table).is_empty());
    // Every cell is a stop of its own again.
    let cell = cell_at(&state, table, 0, 1);
    let outcome = state.handle_command(ProseCommand::StepTableCell {
        cell_id: block_id(cell),
        direction: StepDirection::Forward,
    });
    assert!(matches!(
        outcome.display.first(),
        Some(ProseEvent::CellEntered { cell: next, .. }) if *next == block_id(cell_at(&state, table, 0, 2))
    ));
}

#[test]
fn a_column_delete_drops_a_region_cornered_in_it() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 3);
    merge(&mut state, table, (0, 0), (1, 1));
    state.handle_command(ProseCommand::DeleteTableCol {
        table_id: block_id(table),
        col_index: Pos::<Col>::new(1),
    });
    assert!(state.regions_of(&table).is_empty());
}

#[test]
fn a_region_a_delete_crosses_keeps_its_corners_and_narrows() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 3);
    merge(&mut state, table, (0, 0), (2, 2));
    let regions = state.regions_of(&table);
    let middle = state.grid_of(&table).expect("a table").rows[1];
    state.handle_command(ProseCommand::DeleteTableRow {
        row_id: block_id(middle),
    });
    state.handle_command(ProseCommand::DeleteTableCol {
        table_id: block_id(table),
        col_index: Pos::<Col>::new(1),
    });
    assert_eq!(state.regions_of(&table), regions);
    let (_, rect) = state.merged_rects(&table)[0];
    assert_eq!(rect.bottom_right, pos((1, 1)));
}

#[test]
fn deleting_the_last_column_deletes_the_table() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 1);
    state.handle_command(ProseCommand::DeleteTableCol {
        table_id: block_id(table),
        col_index: Pos::<Col>::new(0),
    });
    assert!(state.grid_of(&table).is_none());
    assert_eq!(state.root_blocks().len(), 1);
}

#[test]
fn deleting_the_last_row_deletes_the_table() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 2);
    let row = state.grid_of(&table).expect("a table").rows[0];
    state.handle_command(ProseCommand::DeleteTableRow {
        row_id: block_id(row),
    });
    assert!(state.grid_of(&table).is_none());
}

#[test]
fn a_delete_leaves_surviving_widths_and_texts_alone() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 3);
    state.handle_command(ProseCommand::ResizeTableCol {
        table_id: block_id(table),
        col_index: Pos::<Col>::new(0),
        width: PrintLength::<Pt>::new(20.0),
    });
    let kept = cell_at(&state, table, 1, 2);
    type_in(&mut state, kept, "kept");
    let first_row = state.grid_of(&table).expect("a table").rows[0];
    state.handle_command(ProseCommand::DeleteTableRow {
        row_id: block_id(first_row),
    });
    state.handle_command(ProseCommand::DeleteTableCol {
        table_id: block_id(table),
        col_index: Pos::<Col>::new(1),
    });
    assert_eq!(
        state.column_widths(&table),
        vec![PrintLength::<Pt>::new(20.0), document::DEFAULT_COLUMN_WIDTH]
    );
    assert_eq!(
        texts(&state, table),
        vec![vec!["".to_owned(), "kept".to_owned()]]
    );
}

// -- resize a column ----------------------------------------------------

#[test]
fn a_resize_rewrites_one_width_and_nothing_else() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 3);
    let cell = cell_at(&state, table, 0, 1);
    type_in(&mut state, cell, "x");
    state.handle_command(ProseCommand::ResizeTableCol {
        table_id: block_id(table),
        col_index: Pos::<Col>::new(1),
        width: PrintLength::<Pt>::new(144.0),
    });
    let d = document::DEFAULT_COLUMN_WIDTH;
    assert_eq!(
        state.column_widths(&table),
        vec![d, PrintLength::<Pt>::new(144.0), d]
    );
    assert_eq!(texts(&state, table)[0][1], "x");
    let outcome = state.handle_command(ProseCommand::ResizeTableCol {
        table_id: block_id(table),
        col_index: Pos::<Col>::new(3),
        width: PrintLength::<Pt>::new(10.0),
    });
    assert_eq!(refusal(&outcome), Some(ProseRefusal::OutsideTheGrid));
    assert_eq!(state.column_widths(&table).len(), 3);
}

// -- merge cells --------------------------------------------------------

#[test]
fn a_merge_over_a_ragged_grid_is_refused() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    let cell = cell_at(&state, table, 1, 1);
    state.handle_command(ProseCommand::DeleteBlock {
        block_id: block_id(cell),
    });
    let outcome = merge(&mut state, table, (0, 0), (1, 1));
    assert_eq!(refusal(&outcome), Some(ProseRefusal::MergeNotRectangular));
    assert!(state.regions_of(&table).is_empty());
}

/// The text of every paragraph a cell holds, in order.
fn paragraphs_of(state: &ProseState, cell: TreeID) -> Vec<String> {
    let tree = document::blocks(state.document());
    document::children_of(&tree, Some(cell))
        .into_iter()
        .map(|block| state.text_of(&block_id(block)).unwrap_or_default())
        .collect()
}

/// The regions that stand, as their corners.
fn region_corners(state: &ProseState, table: TreeID) -> Vec<((usize, usize), (usize, usize))> {
    let mut corners: Vec<_> = state
        .merged_rects(&table)
        .into_iter()
        .map(|(_, rect)| {
            (
                (rect.top_left.row.to_usize(), rect.top_left.col.to_usize()),
                (
                    rect.bottom_right.row.to_usize(),
                    rect.bottom_right.col.to_usize(),
                ),
            )
        })
        .collect();
    corners.sort_unstable();
    corners
}

fn merge_by(
    state: &mut ProseState,
    table: TreeID,
    start: (u32, u32),
    end: (u32, u32),
    mode: MergeMode,
) -> ProseOutcome {
    state.handle_command(ProseCommand::MergeTableCells {
        table_id: block_id(table),
        start: pos(start),
        end: pos(end),
        mode,
    })
}

/// A merge moves the blocks of each covered cell that holds text into the
/// anchor, after its own, in reading order. Each covered cell keeps one
/// empty paragraph, and the merge is one undo item (`PROSE-FEAT-046`).
#[test]
fn a_merge_gathers_the_text_of_each_covered_cell_into_the_anchor() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    for (row, col, text) in [(0, 0, "A"), (0, 1, "B"), (1, 1, "D")] {
        let cell = cell_at(&state, table, row, col);
        type_in(&mut state, cell, text);
    }
    let before = texts(&state, table);
    let outcome = merge(&mut state, table, (0, 0), (1, 1));
    assert!(outcome.update.is_some());
    let anchor = cell_at(&state, table, 0, 0);
    assert_eq!(paragraphs_of(&state, anchor), vec!["A", "B", "D"]);
    for (row, col) in [(0, 1), (1, 0), (1, 1)] {
        let covered = cell_at(&state, table, row, col);
        assert_eq!(paragraphs_of(&state, covered), vec![""], "({row}, {col})");
    }
    assert_eq!(region_corners(&state, table), vec![((0, 0), (1, 1))]);
    state.handle_command(ProseCommand::Undo);
    assert!(state.merged_rects(&table).is_empty());
    assert_eq!(texts(&state, table), before);
}

/// Merge across writes one region per row of the selection, and gathers the
/// text of each row into its own anchor (`PROSE-FEAT-408`, `PROSE-FEAT-410`).
#[test]
fn merge_across_writes_one_region_per_row_and_gathers_each_row() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 3);
    for (row, col, text) in [(0, 1, "a"), (1, 0, "b"), (1, 2, "c")] {
        let cell = cell_at(&state, table, row, col);
        type_in(&mut state, cell, text);
    }
    merge_by(&mut state, table, (0, 0), (1, 2), MergeMode::Across);
    assert_eq!(
        region_corners(&state, table),
        vec![((0, 0), (0, 2)), ((1, 0), (1, 2))]
    );
    assert_eq!(
        paragraphs_of(&state, cell_at(&state, table, 0, 0)),
        vec!["", "a"]
    );
    assert_eq!(
        paragraphs_of(&state, cell_at(&state, table, 1, 0)),
        vec!["b", "c"]
    );
}

/// Merge down writes one region per column of the selection
/// (`PROSE-FEAT-409`).
#[test]
fn merge_down_writes_one_region_per_column() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 3);
    merge_by(&mut state, table, (0, 1), (2, 2), MergeMode::Down);
    assert_eq!(
        region_corners(&state, table),
        vec![((0, 1), (2, 1)), ((0, 2), (2, 2))]
    );
}

/// Merge across leaves a region outside the selection as it stands, and
/// moves no text outside it (`PROSE-FEAT-411`).
#[test]
fn merge_across_leaves_a_region_outside_the_selection() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 3);
    merge(&mut state, table, (2, 0), (2, 2));
    let outside = cell_at(&state, table, 0, 2);
    type_in(&mut state, outside, "stays");
    merge_by(&mut state, table, (0, 0), (1, 1), MergeMode::Across);
    assert_eq!(
        region_corners(&state, table),
        vec![((0, 0), (0, 1)), ((1, 0), (1, 1)), ((2, 0), (2, 2))]
    );
    assert_eq!(paragraphs_of(&state, outside), vec!["stays"]);
}

/// A merge across of a single column writes no region: each row is one cell
/// already.
#[test]
fn merge_across_one_column_writes_nothing() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 3);
    let outcome = merge_by(&mut state, table, (0, 1), (2, 1), MergeMode::Across);
    assert!(outcome.update.is_none());
    assert!(state.merged_rects(&table).is_empty());
}

#[test]
fn a_merge_resolves_its_positions_to_two_corner_ids() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 3);
    // The corners arrive in either order.
    merge(&mut state, table, (2, 2), (1, 1));
    let region = state.regions_of(&table)[0];
    assert_eq!(region.anchor, cell_at(&state, table, 1, 1));
    assert_eq!(region.extent, cell_at(&state, table, 2, 2));
}

#[test]
fn a_merge_supersedes_the_regions_it_overlaps() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 3);
    merge(&mut state, table, (0, 0), (1, 1));
    merge(&mut state, table, (2, 0), (2, 2));
    merge(&mut state, table, (1, 1), (2, 2));
    let regions = state.regions_of(&table);
    assert_eq!(regions.len(), 1);
    assert_eq!(regions[0].anchor, cell_at(&state, table, 1, 1));
}

#[test]
fn a_merge_writes_one_entry_keyed_on_the_anchor() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    merge(&mut state, table, (0, 0), (0, 1));
    let regions = state.regions_of(&table);
    assert_eq!(regions.len(), 1);
    assert_eq!(regions[0].anchor, cell_at(&state, table, 0, 0));
    assert_eq!(regions[0].extent, cell_at(&state, table, 0, 1));
}

#[test]
fn a_merge_of_one_cell_writes_nothing() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    let outcome = merge(&mut state, table, (1, 1), (1, 1));
    assert!(outcome.update.is_none());
    assert!(outcome.display.is_empty());
}

// -- unmerge ------------------------------------------------------------

#[test]
fn an_unmerge_from_any_cell_of_a_region_removes_it() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    for cell in [(0, 0), (1, 1)] {
        merge(&mut state, table, (0, 0), (1, 1));
        let named = cell_at(&state, table, cell.0, cell.1);
        state.handle_command(ProseCommand::UnmergeTableCell {
            cell_id: block_id(named),
        });
        assert!(state.regions_of(&table).is_empty());
    }
}

#[test]
fn an_unmerge_of_a_cell_in_no_region_writes_nothing() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    let cell = cell_at(&state, table, 0, 0);
    let outcome = state.handle_command(ProseCommand::UnmergeTableCell {
        cell_id: block_id(cell),
    });
    assert!(outcome.update.is_none());
    assert!(outcome.display.is_empty());
}

// -- style a cell -------------------------------------------------------

#[test]
fn a_cell_style_lands_on_the_named_cell_alone() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 2);
    let styled = cell_at(&state, table, 0, 0);
    let other = cell_at(&state, table, 0, 1);
    type_in(&mut state, styled, "text");
    let widths = state.column_widths(&table);
    let regions = state.regions_of(&table);
    state.handle_command(ProseCommand::SetCellStyle {
        cell_id: block_id(styled),
        bg: Some(Rgb::from_bits(0x00ff_8800)),
        valign: Some(VAlign::Middle),
        border: Some(CellBorder {
            width: PrintLength::<Pt>::new(1.5),
            color: Rgb::from_bits(0x0012_3456),
        }),
        padding: Some(PrintLength::<Pt>::new(4.0)),
    });
    let tree = document::blocks(state.document());
    let attrs = document::attrs_read(&tree, &styled).expect("the cell carries its style");
    assert_eq!(
        attrs
            .get(document::AttrKey::CellBg)
            .and_then(|v| v.into_value().ok()),
        Some(LoroValue::from("#ff8800"))
    );
    assert_eq!(
        attrs
            .get(document::AttrKey::EdgeColor)
            .and_then(|v| v.into_value().ok()),
        Some(LoroValue::from("#123456"))
    );
    assert!(document::attrs_read(&tree, &other).is_none());
    assert_eq!(texts(&state, table)[0][0], "text");
    assert_eq!(state.column_widths(&table), widths);
    assert_eq!(state.regions_of(&table), regions);
}

#[test]
fn a_bad_width_or_padding_is_refused() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 1);
    let cell = cell_at(&state, table, 0, 0);
    let style = |padding| ProseCommand::SetCellStyle {
        cell_id: block_id(cell),
        bg: None,
        valign: None,
        border: None,
        padding,
    };
    let commands = [
        style(Some(PrintLength::<Pt>::new(-1.0))),
        style(Some(PrintLength::<Pt>::new(f32::NAN))),
        ProseCommand::ResizeTableCol {
            table_id: block_id(table),
            col_index: Pos::<Col>::new(0),
            width: PrintLength::<Pt>::new(f32::INFINITY),
        },
        ProseCommand::InsertTableCol {
            table_id: block_id(table),
            at_col: Pos::<Col>::new(0),
            width: Some(PrintLength::<Pt>::new(0.0)),
        },
    ];
    for command in commands {
        let outcome = state.handle_command(command);
        assert!(matches!(
            refusal(&outcome),
            Some(ProseRefusal::BadTableValue(_))
        ));
        assert!(outcome.update.is_none());
    }
}

// -- move the caret -------------------------------------------------------

fn step(state: &mut ProseState, cell: TreeID, direction: StepDirection) -> ProseOutcome {
    state.handle_command(ProseCommand::StepTableCell {
        cell_id: block_id(cell),
        direction,
    })
}

fn entered(outcome: &ProseOutcome) -> TreeID {
    outcome
        .display
        .iter()
        .find_map(|event| match event {
            ProseEvent::CellEntered { cell, .. } => Some(tree_id(*cell)),
            _ => None,
        })
        .expect("the caret entered a cell")
}

#[test]
fn traversal_lands_on_an_anchor_and_skips_what_it_covers() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 3);
    merge(&mut state, table, (0, 1), (1, 2));
    let first = cell_at(&state, table, 0, 0);
    let outcome = step(&mut state, first, StepDirection::Forward);
    let anchor = cell_at(&state, table, 0, 1);
    assert_eq!(entered(&outcome), anchor);
    // From the anchor, the next stop is the next row's first cell.
    let outcome = step(&mut state, anchor, StepDirection::Forward);
    assert_eq!(entered(&outcome), cell_at(&state, table, 1, 0));
    // And back again lands on the anchor, not on a covered cell.
    let from = cell_at(&state, table, 1, 0);
    let outcome = step(&mut state, from, StepDirection::Backward);
    assert_eq!(entered(&outcome), anchor);
}

#[test]
fn stepping_between_cells_writes_nothing() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    let first = cell_at(&state, table, 0, 0);
    let outcome = step(&mut state, first, StepDirection::Forward);
    assert!(outcome.update.is_none());
    let outcome = step(&mut state, first, StepDirection::Backward);
    assert!(outcome.update.is_none());
}

#[test]
fn stepping_past_the_last_cell_appends_a_row_and_enters_it() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    let last = cell_at(&state, table, 1, 1);
    type_in(&mut state, last, "end");
    state.handle_command(ProseCommand::ResizeTableCol {
        table_id: block_id(table),
        col_index: Pos::<Col>::new(0),
        width: PrintLength::<Pt>::new(12.0),
    });
    merge(&mut state, table, (0, 0), (0, 1));
    let widths = state.column_widths(&table);
    let regions = state.regions_of(&table);
    let outcome = step(&mut state, last, StepDirection::Forward);
    assert!(outcome.update.is_some());
    assert_eq!(row_lengths(&state, table), vec![2, 2, 2]);
    let first_of_new = cell_at(&state, table, 2, 0);
    assert_eq!(entered(&outcome), first_of_new);
    let texts = texts(&state, table);
    assert_eq!(texts[1][1], "end");
    assert_eq!(state.column_widths(&table), widths);
    assert_eq!(state.regions_of(&table), regions);
}

// -- validate after a remote change ---------------------------------------

#[test]
fn a_region_whose_corner_is_gone_is_dropped_by_validation() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    merge(&mut state, table, (0, 0), (1, 1));
    // A delete the table command did not make: the corner goes, and the
    // record stays until a pass settles it.
    let corner = cell_at(&state, table, 1, 1);
    state.handle_command(ProseCommand::DeleteBlock {
        block_id: block_id(corner),
    });
    assert_eq!(state.regions_of(&table).len(), 1);
    state.validate_tables();
    assert!(state.regions_of(&table).is_empty());
}

#[test]
fn of_two_regions_over_one_cell_the_later_stands() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    merge(&mut state, table, (0, 0), (0, 1));
    let earlier = state.regions_of(&table);
    // A second record over the same cell, written as a peer's concurrent
    // merge lands: straight into the map, with a later stamp.
    let (anchor, extent) = (cell_at(&state, table, 0, 1), cell_at(&state, table, 1, 1));
    let later = earlier
        .first()
        .map_or(0, |region| region.stamp.to_i64_saturating())
        + 10;
    let map = state
        .table_attrs(&table)
        .and_then(|attrs| document::map_at(&attrs, document::AttrKey::Merged))
        .expect("the region map");
    let record = LoroValue::Map(
        [
            (
                document::RegionKey::Extent.as_str().to_owned(),
                LoroValue::from(extent.to_string()),
            ),
            (
                document::RegionKey::Stamp.as_str().to_owned(),
                LoroValue::I64(later),
            ),
        ]
        .into_iter()
        .collect::<std::collections::HashMap<_, _>>()
        .into(),
    );
    map.insert(&anchor.to_string(), record)
        .expect("the record lands");
    state.validate_tables();
    let standing = state.regions_of(&table);
    assert_eq!(standing.len(), 1);
    assert_eq!(standing[0].anchor, anchor);
    assert_eq!(standing[0].stamp, ambre_core::LamportStamp::from_i64(later));
}

/// `PROSE-FEAT-254`: the later region is the one with the greater Lamport
/// stamp, whatever order the records arrive in. A record stamped before
/// the standing one is the one dropped.
#[test]
fn region_resolution_orders_by_the_lamport_stamp() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    merge(&mut state, table, (0, 0), (0, 1));
    let first = state.regions_of(&table)[0];
    assert!(
        first.stamp > ambre_core::LamportStamp::new(0),
        "{}",
        first.stamp
    );
    let (anchor, extent) = (cell_at(&state, table, 0, 1), cell_at(&state, table, 1, 1));
    let map = state
        .table_attrs(&table)
        .and_then(|attrs| document::map_at(&attrs, document::AttrKey::Merged))
        .expect("the region map");
    let earlier = first.stamp.to_i64_saturating() - 1;
    let record = LoroValue::Map(
        [
            (
                document::RegionKey::Extent.as_str().to_owned(),
                LoroValue::from(extent.to_string()),
            ),
            (
                document::RegionKey::Stamp.as_str().to_owned(),
                LoroValue::I64(earlier),
            ),
        ]
        .into_iter()
        .collect::<std::collections::HashMap<_, _>>()
        .into(),
    );
    map.insert(&anchor.to_string(), record)
        .expect("the record lands");
    state.validate_tables();
    assert_eq!(state.regions_of(&table), [first], "the earlier stamp drops");
}

/// A cell holds one text block under ten thousand blocks without a body.
/// It finds that block, and reads its text, on a stack of 1 MiB. Both
/// reads recursed once per level (`PROSE-140`, audit `P36`).
#[test]
fn a_deep_cell_finds_its_text_on_a_small_stack() {
    let found = std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| {
            let document = LoroDoc::new();
            let cell = document::create_block(&document, None, BlockType::TableCell);
            let mut parent = cell;
            for _ in 0..10_000 {
                parent = document::create_block(&document, parent, BlockType::HRule);
            }
            let text = document::create_block(&document, parent, BlockType::Paragraph);
            if let Some(id) = &text {
                document::get_block_text(&document, id)
                    .insert(0, "deep")
                    .expect("the text");
            }
            let tree = document::blocks(&document);
            let cell = cell.expect("the cell");
            (
                first_text_block(&tree, &cell) == text,
                holds_text(&document, &tree, &cell),
            )
        })
        .expect("a thread")
        .join()
        .expect("no stack overflow");
    assert_eq!(found, (true, true));
}

/// `PROSE-156`, audit `W452`: a region whose rectangle a row backs with no
/// cell at its right edge resolves to nothing. A ragged table has five
/// thousand rows, one cell in the first and five thousand in the last. One
/// region between those two corners lists no position. A region every
/// row backs still resolves.
#[test]
fn a_region_over_a_ragged_table_resolves_to_nothing() {
    let id = |counter: usize| TreeID::new(1, i32::try_from(counter).expect("fits"));
    let rows = 5_000;
    let mut next = 0;
    let mut mint = || {
        next += 1;
        id(next)
    };
    let mut cells: Vec<Vec<TreeID>> = (0..rows).map(|_| vec![mint()]).collect();
    if let Some(last) = cells.last_mut() {
        last.extend((1..rows).map(|_| mint()));
    }
    let grid = Grid {
        table: mint(),
        rows: (0..rows).map(|_| mint()).collect(),
        cells,
    };
    let corner = |row: usize, col: usize| grid.cells[row][col];
    let region = |anchor, extent| document::Region {
        anchor,
        extent,
        stamp: ambre_core::LamportStamp::new(1),
    };
    assert_eq!(
        rect_of(&grid, &region(corner(0, 0), corner(rows - 1, rows - 1))),
        None
    );
    assert!(rect_of(&grid, &region(corner(0, 0), corner(rows - 1, 0))).is_some());
}

/// `PROSE-159`, audit `W456`: twenty thousand regions over a table of two
/// hundred rows resolve as the pairwise rule does. Each region of one cell
/// on the diagonal stands. Each region a row wide covers one of them, and
/// drops, however many came before it.
#[test]
fn many_regions_resolve_as_the_pairwise_rule() {
    let id = |counter: usize| TreeID::new(1, i32::try_from(counter).expect("fits"));
    let size = 200;
    let mut next = 0;
    let mut mint = || {
        next += 1;
        id(next)
    };
    let cells: Vec<Vec<TreeID>> = (0..size)
        .map(|_| (0..size).map(|_| mint()).collect())
        .collect();
    let grid = Grid {
        table: mint(),
        rows: (0..size).map(|_| mint()).collect(),
        cells,
    };
    let corner = |row: usize, col: usize| grid.cells[row][col];
    let region = |anchor, extent, stamp: u64| document::Region {
        anchor,
        extent,
        stamp: ambre_core::LamportStamp::new(stamp),
    };
    let mut regions: Vec<document::Region> = (0..size)
        .map(|at| region(corner(at, at), corner(at, at), 1_000_000))
        .collect();
    for copy in 0..100 {
        for row in 0..size {
            let stamp = u64::try_from(copy).expect("fits");
            regions.push(region(corner(row, 0), corner(row, size - 1), stamp));
        }
    }
    let (kept, dropped) = surviving_regions(&grid, &regions);
    assert_eq!(kept.len(), size);
    assert_eq!(dropped.len(), regions.len() - size);
    for (_, rect) in &kept {
        assert_eq!(rect.top_left, rect.bottom_right);
    }
    for (index, (_, rect)) in kept.iter().enumerate() {
        assert!(
            kept[index + 1..]
                .iter()
                .all(|(_, other)| !other.overlaps(*rect))
        );
    }
}
