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

/// The reading shows the first cell's fill and alignment, the size of its
/// column and row, and the table's width, place and header rows.
#[test]
fn the_reading_shows_the_first_cell_its_lines_and_the_table() {
    let (mut logic, mut ui, table) = page(3, 2);
    let fill = Rgb::from_bits(0xfb_e7d2);
    for command in [
        ProseCommand::FormatTableCells {
            table_id: block_id(table),
            start: pos((1, 0)),
            end: pos((1, 0)),
            format: CellFormat::Fill(Some(fill)),
        },
        ProseCommand::FormatTableCells {
            table_id: block_id(table),
            start: pos((1, 0)),
            end: pos((1, 0)),
            format: CellFormat::VAlign(VAlign::Bottom),
        },
        ProseCommand::SizeTableCols {
            table_id: block_id(table),
            first: Pos::<Col>::ZERO,
            last: Pos::<Col>::ZERO,
            size: ColSize::Width(PrintLength::<Pt>::new(90.0)),
        },
        ProseCommand::SetTablePlace {
            table_id: block_id(table),
            place: TablePlace::Centre,
        },
        ProseCommand::RepeatHeaderRows {
            table_id: block_id(table),
            through: Pos::<Row>::ZERO,
        },
    ] {
        logic.handle_command(command);
    }
    lay(&mut logic, &mut ui);
    ui.set_caret(spot(&logic, table, 1, 0));
    let reading = ui.cell_reading().expect("a reading");
    assert_eq!(reading.fill, Some(fill));
    assert_eq!(reading.valign, CellVAlign::Bottom);
    assert!(
        (reading.col_width.get() - 90.0).abs() < 0.01,
        "{:?}",
        reading.col_width
    );
    assert!(reading.table_width > reading.col_width);
    assert_eq!(reading.place, TablePlace::Centre);
    assert_eq!(reading.header_rows, Len::<Row>::new(1));
}

/// Each command of a table names its edit or its pick, and no other
/// command names one.
#[test]
fn each_table_command_names_its_edit_or_its_pick() {
    use crate::ui::commands as c;
    for id in c::TABLE_MENU {
        assert!(table_command(id).is_some(), "{id:?}");
        assert!(
            ambre_commands::find(c::COMMANDS, id).is_some(),
            "{id:?} is in the table"
        );
    }
    assert_eq!(table_command(c::BOLD), None);
    assert_eq!(
        table_command(c::TABLE_SELECT_COL),
        Some(TableCommand::Pick(CellPickKind::Cols))
    );
}

/// A command sends its edit over the scope, and a pick writes nothing but
/// selects.
#[test]
fn a_command_edits_the_scope_and_a_pick_selects() {
    let (logic, mut ui, table) = page(2, 3);
    ui.set_caret(spot(&logic, table, 1, 1));
    assert_eq!(
        ui.format(crate::ui::commands::TABLE_INSERT_RIGHT),
        Some(ProseCommand::InsertTableLines {
            table_id: block_id(table),
            start: pos((1, 1)),
            end: pos((1, 1)),
            side: LineSide::Right,
        })
    );
    assert_eq!(ui.format(crate::ui::commands::TABLE_SELECT_ROW), None);
    assert_eq!(
        ui.pick_command(crate::ui::commands::TABLE_SELECT_ROW),
        Some(CellPickKind::Rows)
    );
    assert_eq!(
        ui.cell_scope().map(|s| s.rect),
        Some(CellRect::spanning(pos((1, 0)), pos((1, 2))))
    );
    assert_eq!(ui.pick_command(crate::ui::commands::BOLD), None);
}

/// Backspace over a selection of cells empties them, and over a whole table
/// deletes it.
#[test]
fn backspace_over_cells_empties_them_and_over_a_table_deletes_it() {
    let (logic, mut ui, table) = page(2, 2);
    ui.set_caret(spot(&logic, table, 0, 0));
    assert_eq!(ui.delete_over_cells(), None, "a caret deletes text");
    let (focus, offset) = spot(&logic, table, 0, 1);
    ui.cursor = Some(CursorPosition {
        block_id: focus,
        offset,
        anchor: Some(spot(&logic, table, 0, 0)),
    });
    assert_eq!(
        ui.delete_over_cells(),
        Some(ProseCommand::ClearTableCells {
            table_id: block_id(table),
            start: pos((0, 0)),
            end: pos((0, 1)),
        })
    );
    ui.pick_cells(crate::ui::cell_selection::CellPickKind::Table);
    assert_eq!(
        ui.delete_over_cells(),
        Some(ProseCommand::DeleteTable {
            table_id: block_id(table)
        })
    );
}
