//! The selection of cells, read from the view a host drives.

use ambre_bus::app::grid::{Col, Row};
use ambre_commands::SelectionMode;
use ambre_core::index::{Len, Pos};
use ambre_core::{Px, View};

use super::*;
use crate::logic::ProseState;
use crate::logic::tables::tests::{cell_at, first_block_of, pos, the_table};
use crate::message::{MergeMode, ProseCommand};
use crate::ui::caret::Direction;

/// A laid-out page holding one table of `rows` by `cols`.
struct Page {
    logic: ProseState,
    ui: ProseUiState,
    table: TreeID,
}

impl Page {
    fn new(rows: u32, cols: u32) -> Self {
        let mut logic =
            ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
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
        let mut page = Self { logic, ui, table };
        page.lay();
        page
    }

    fn lay(&mut self) {
        if let Some(event) = self.logic.layout_event() {
            self.ui.apply_event(&event);
        }
    }

    fn cell(&self, row: usize, col: usize) -> BlockId {
        block_id(first_block_of(
            &self.logic,
            cell_at(&self.logic, self.table, row, col),
        ))
    }

    /// A drag from the cell at `from` to the cell at `to`.
    fn drag(&mut self, from: (usize, usize), to: (usize, usize)) {
        let anchor = (self.cell(from.0, from.1), Pos::<DocChar>::ZERO);
        self.ui.cursor = Some(CursorPosition {
            block_id: self.cell(to.0, to.1),
            offset: Pos::<DocChar>::ZERO,
            anchor: Some(anchor),
        });
    }

    fn rect(&self) -> Option<((u32, u32), (u32, u32))> {
        self.ui.cell_range().map(|range| {
            let corner = |at: CellPos| (at.row.get(), at.col.get());
            (corner(range.rect.top_left), corner(range.rect.bottom_right))
        })
    }
}

/// `PROSE-FEAT-389`: a drag that leaves the cell it started in selects the
/// rectangle of cells between the two cells.
#[test]
fn a_drag_out_of_its_cell_selects_the_rectangle_between_the_two_cells() {
    let mut page = Page::new(4, 4);
    page.drag((2, 1), (1, 2));
    assert_eq!(page.rect(), Some(((1, 1), (2, 2))));
    page.drag((1, 1), (1, 1));
    assert_eq!(page.rect(), None, "a drag inside one cell selects its text");
}

/// `PROSE-FEAT-381`: a selection of cells grows to hold each merged region
/// it touches.
#[test]
fn a_selection_of_cells_grows_to_hold_each_region_it_touches() {
    let mut page = Page::new(4, 4);
    page.logic.handle_command(ProseCommand::MergeTableCells {
        table_id: block_id(page.table),
        start: pos((1, 2)),
        end: pos((2, 3)),
        mode: MergeMode::All,
    });
    page.lay();
    page.drag((0, 1), (1, 2));
    assert_eq!(page.rect(), Some(((0, 1), (2, 3))));
    // Three cells above, two beside, and the region counted once.
    assert_eq!(page.ui.cell_range().map(|r| r.cells.get()), Some(6));
}

/// `PROSE-FEAT-390`: Shift with an arrow at the edge of a cell's text grows
/// the selection. The next cell joins as a selection of cells.
#[test]
fn shift_with_an_arrow_past_a_cell_grows_a_selection_of_cells() {
    let mut page = Page::new(2, 2);
    page.ui.set_caret((page.cell(0, 0), Pos::<DocChar>::ZERO));
    page.ui.move_cursor(Direction::Right, SelectionMode::Extend);
    assert_eq!(page.rect(), Some(((0, 0), (0, 1))));
}

/// `PROSE-FEAT-391`, `PROSE-FEAT-392`: Select row,
/// Select column and Select table take in every cell of the rows, the
/// columns or the table.
#[test]
fn select_row_column_and_table_take_in_every_cell_they_name() {
    let mut page = Page::new(3, 4);
    page.drag((1, 1), (1, 2));
    page.ui.pick_cells(CellPickKind::Rows);
    assert_eq!(page.rect(), Some(((1, 0), (1, 3))));
    page.ui.set_caret((page.cell(0, 2), Pos::<DocChar>::ZERO));
    page.ui.pick_cells(CellPickKind::Cols);
    assert_eq!(page.rect(), Some(((0, 2), (2, 2))));
    page.ui.pick_cells(CellPickKind::Table);
    assert_eq!(page.rect(), Some(((0, 0), (2, 3))));
    assert_eq!(
        page.ui.table_focus(),
        TableFocus::Table {
            rows: Count::new(3),
            cols: Count::new(4)
        }
    );
    page.ui.move_cursor(Direction::Right, SelectionMode::Move);
    assert_eq!(page.rect(), None, "a caret move drops the pick");
}

/// `PROSE-FEAT-380`, `PROSE-FEAT-394`: a selection of cells writes nothing
/// to the document.
#[test]
fn a_selection_of_cells_writes_nothing() {
    let mut page = Page::new(3, 3);
    let before = page.logic.document().oplog_vv();
    page.drag((0, 0), (2, 2));
    page.ui.pick_cells(CellPickKind::Rows);
    page.ui.pick_cells(CellPickKind::Table);
    let _ = page.ui.table_focus();
    assert_eq!(page.logic.document().oplog_vv(), before);
}

/// The view names what of a table holds
/// the focus.
#[test]
fn the_view_names_a_caret_in_a_cell_a_selection_of_cells_or_nothing() {
    let mut page = Page::new(2, 3);
    page.ui
        .set_caret((page.logic.root_blocks()[0], Pos::<DocChar>::ZERO));
    assert_eq!(page.ui.table_focus(), TableFocus::Outside);
    page.ui.set_caret((page.cell(1, 1), Pos::<DocChar>::ZERO));
    assert_eq!(page.ui.table_focus(), TableFocus::Caret);
    page.drag((0, 0), (1, 1));
    assert_eq!(
        page.ui.table_focus(),
        TableFocus::Cells {
            cells: Count::new(4),
            rows: Count::new(2),
            cols: Count::new(2)
        }
    );
}

/// `PROSE-UI-430`: the bar over cells has a place while they are held, a
/// pick included. A caret in a cell gives it none.
#[test]
fn the_bar_of_the_cells_has_a_place_while_cells_are_held() {
    let mut page = Page::new(2, 2);
    page.ui.set_caret((page.cell(0, 0), Pos::<DocChar>::ZERO));
    assert_eq!(page.ui.cell_bar(), None, "a caret shows no bar");
    page.drag((0, 0), (1, 1));
    assert!(page.ui.cell_bar().is_some());
    page.ui.set_caret((page.cell(0, 0), Pos::<DocChar>::ZERO));
    page.ui
        .pick_cells(crate::ui::cell_selection::CellPickKind::Rows);
    assert!(page.ui.cell_bar().is_some(), "a pick shows it too");
}
