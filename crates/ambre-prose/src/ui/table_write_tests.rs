//! The scope a table control captures and the command it asks for.

use ambre_bus::app::grid::{Col, Row};
use ambre_core::index::{Len, Pos};
use ambre_core::{Px, View};
use loro::TreeID;

use super::*;
use crate::logic::ProseState;
use crate::logic::outcome::block_id;
use crate::logic::tables::tests::{cell_at, first_block_of, pos, the_table};
use crate::message::{CursorPosition, DocChar};

/// A laid-out page holding one table of `rows` by `cols`.
fn page(rows: u32, cols: u32) -> (ProseState, ProseUiState, TreeID) {
    let mut logic = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    logic.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let first = logic.root_blocks()[0];
    logic.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(first),
        rows: Len::<Row>::new(rows),
        cols: Len::<Col>::new(cols),
    });
    let table = the_table(&logic);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    lay(&mut logic, &mut ui);
    (logic, ui, table)
}

fn lay(logic: &mut ProseState, ui: &mut ProseUiState) {
    if let Some(event) = logic.layout_event() {
        ui.apply_event(&event);
    }
}

fn spot(logic: &ProseState, table: TreeID, row: usize, col: usize) -> (BlockId, Pos<DocChar>) {
    let block = first_block_of(logic, cell_at(logic, table, row, col));
    (block_id(block), Pos::<DocChar>::ZERO)
}

/// A caret in a cell scopes the cell, and a fill writes on it alone.
#[test]
fn a_caret_in_a_cell_scopes_its_cell() {
    let (logic, mut ui, table) = page(3, 3);
    ui.set_caret(spot(&logic, table, 1, 2));
    let scope = ui.cell_scope().expect("a scope");
    assert_eq!(scope.rect, CellRect::cell(pos((1, 2))));
    let write = TableWrite {
        scope,
        edit: TableEdit::Fill(None),
    };
    assert_eq!(
        write.command(),
        Some(ProseCommand::FormatTableCells {
            table_id: block_id(table),
            start: pos((1, 2)),
            end: pos((1, 2)),
            format: CellFormat::Fill(None),
        })
    );
}

/// A selection of cells scopes its rectangle, and a delete of rows takes
/// the rows it spans.
#[test]
fn a_selection_of_cells_scopes_its_rectangle() {
    let (logic, mut ui, table) = page(3, 3);
    let (focus, offset) = spot(&logic, table, 2, 1);
    ui.cursor = Some(CursorPosition {
        block_id: focus,
        offset,
        anchor: Some(spot(&logic, table, 0, 0)),
    });
    let scope = ui.cell_scope().expect("a scope");
    let write = TableWrite {
        scope,
        edit: TableEdit::Delete(LineAxis::Rows),
    };
    assert_eq!(
        write.command(),
        Some(ProseCommand::DeleteTableLines {
            table_id: block_id(table),
            start: pos((0, 0)),
            end: pos((2, 1)),
            axis: LineAxis::Rows,
        })
    );
}

/// A split asks for the one region the scope is, and nothing over plain
/// cells.
#[test]
fn a_split_names_the_one_region_the_scope_is() {
    let (mut logic, mut ui, table) = page(3, 3);
    ui.set_caret(spot(&logic, table, 0, 0));
    let plain = ui.cell_scope().expect("a scope");
    let split = |scope| TableWrite {
        scope,
        edit: TableEdit::Unmerge,
    };
    assert_eq!(split(plain).command(), None);
    logic.handle_command(ProseCommand::MergeTableCells {
        table_id: block_id(table),
        start: pos((0, 0)),
        end: pos((1, 1)),
        mode: MergeMode::All,
    });
    lay(&mut logic, &mut ui);
    ui.set_caret(spot(&logic, table, 0, 0));
    let region = ui.cell_scope().expect("a scope");
    assert_eq!(
        split(region).command(),
        Some(ProseCommand::UnmergeTableCell {
            cell_id: block_id(cell_at(&logic, table, 0, 0)),
        })
    );
}

/// The cell alignments map onto the paragraph alignments, the automatic
/// one onto the left.
#[test]
fn each_cell_alignment_writes_its_paragraph_alignment() {
    assert_eq!(align_of(CellHAlign::Auto), Align::Left);
    assert_eq!(align_of(CellHAlign::Centre), Align::Center);
    assert_eq!(align_of(CellHAlign::Justify), Align::Justify);
    assert_eq!(valign_of(CellVAlign::Middle), VAlign::Middle);
}

/// Outside a table no control has a scope.
#[test]
fn outside_a_table_there_is_no_scope() {
    let (logic, mut ui, _) = page(2, 2);
    ui.set_caret((logic.root_blocks()[0], Pos::<DocChar>::ZERO));
    assert_eq!(ui.cell_scope(), None);
}
