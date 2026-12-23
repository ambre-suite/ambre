//! The size picker: where it opens, and the command its pick makes.

use ambre_bus::app::grid::{Col, Row};
use ambre_core::index::{Len, Pos};
use ambre_core::{Px, View};

use super::*;
use crate::logic::ProseState;
use crate::logic::outcome::block_id;
use crate::logic::tables::tests::{cell_at, first_block_of, the_table};
use crate::message::DocChar;

/// A laid-out page: a paragraph, then a table of one cell.
fn page() -> (ProseState, ProseUiState, BlockId, BlockId) {
    let mut logic = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    logic.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let first = logic.root_blocks()[0];
    logic.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(first),
        rows: Len::<Row>::new(1),
        cols: Len::<Col>::new(1),
    });
    let table = the_table(&logic);
    let cell = block_id(first_block_of(&logic, cell_at(&logic, table, 0, 0)));
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    if let Some(event) = logic.layout_event() {
        ui.apply_event(&event);
    }
    (logic, ui, first, cell)
}

fn size(rows: u32, cols: u32) -> TablePick {
    TablePick::Size(Len::<Row>::new(rows), Len::<Col>::new(cols))
}

/// `PROSE-UI-486`: the picker opens under the caret, on its block. A pick
/// makes one table after that block and closes it.
#[test]
fn the_picker_opens_under_the_caret_and_a_pick_closes_it() {
    let (_logic, mut ui, first, _) = page();
    ui.open_table_picker();
    assert_eq!(ui.table_picker, None, "no caret, no picker");
    ui.set_caret((first, Pos::<DocChar>::ZERO));
    ui.open_table_picker();
    let picker = ui.table_picker.expect("open");
    assert_eq!(picker.origin, first);
    assert!(ui.table_picker_at().is_some(), "it hangs under the caret");
    assert_eq!(
        ui.pick_table(size(2, 5)),
        Some(ProseCommand::PickTable {
            after_id: first,
            rows: Len::<Row>::new(2),
            cols: Len::<Col>::new(5),
        })
    );
    assert_eq!(ui.table_picker, None);
    ui.open_table_picker();
    assert_eq!(ui.pick_table(TablePick::Close), None);
    assert_eq!(ui.table_picker, None, "Close writes nothing and closes");
}

/// `PROSE-FEAT-440`: past 64 columns or 1 000 rows the picker names the
/// bound, writes nothing and stays open.
#[test]
fn a_size_past_the_bounds_is_named_and_writes_nothing() {
    let (_logic, mut ui, first, _) = page();
    ui.set_caret((first, Pos::<DocChar>::ZERO));
    ui.open_table_picker();
    assert_eq!(
        TableBound::of(Len::<Row>::new(1), Len::<Col>::new(65)),
        Some(TableBound::Cols)
    );
    assert_eq!(
        TableBound::of(Len::<Row>::new(1_001), Len::<Col>::new(2)),
        Some(TableBound::Rows)
    );
    assert_eq!(
        TableBound::of(Len::<Row>::new(1_000), Len::<Col>::new(64)),
        None
    );
    assert_eq!(TableBound::Cols.words().en, "At most 64 columns");
    assert_eq!(ui.pick_table(size(1, 65)), None);
    assert_eq!(ui.pick_table(size(1_001, 1)), None);
    assert!(ui.table_picker.is_some(), "the picker stays open");
}

/// `PROSE-UI-489`: with the caret in a cell, no table may land. The picker
/// does not open and a pick makes nothing.
#[test]
fn a_caret_in_a_cell_takes_no_table() {
    let (_logic, mut ui, first, cell) = page();
    ui.set_caret((first, Pos::<DocChar>::ZERO));
    assert_eq!(ui.table_room(), TableRoom::Open);
    ui.set_caret((cell, Pos::<DocChar>::ZERO));
    assert_eq!(ui.table_room(), TableRoom::Closed);
    assert_eq!(
        ui.picker_command(crate::ui::commands::INSERT_TABLE),
        Some(PickerCommand::Refused)
    );
    assert_eq!(ui.table_picker, None);
    assert_eq!(ui.pick_table(size(2, 2)), None);
    assert_eq!(NO_TABLE_IN_A_CELL.en, "A cell holds no table");
}
