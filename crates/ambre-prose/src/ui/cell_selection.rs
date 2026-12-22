//! The selection of cells: a rectangle of one table's grid
//! (`features/ambre-spec-prose-table-configuration.md section 3`, the
//! selection). The view holds it and the document never stores it
//! (`PROSE-FEAT-380`).
//!
//! A drag or a Shift move whose two ends sit in two cells of one table
//! reads as the cells between them (`PROSE-FEAT-389`, `PROSE-FEAT-390`).
//! Select row, Select column and Select table pick a rectangle the view
//! keeps until the caret moves (`PROSE-FEAT-391` to `PROSE-FEAT-393`).

use ambre_bus::app::grid::{CellPos, CellRect};
use ambre_core::Count;
use ambre_core::Flag as _;
use loro::TreeID;

use crate::logic::layout::run::{CellShape, TableShape};
use crate::logic::outcome::{block_id, tree_id};
use crate::message::{BlockId, CursorPosition, DocChar};
use crate::ui::panel::{GridCount, TableFocus};
use crate::ui::state::ProseUiState;
use ambre_core::index::Pos;

/// A rectangle of cells of one table, grown to hold each region it touches
/// (`PROSE-FEAT-381`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellRange {
    pub table: BlockId,
    pub rect: CellRect,
    /// The cells it holds, a merged region counted once.
    pub cells: Count<GridCount>,
    /// Whether it holds every cell of the table.
    pub whole: Whole,
}

ambre_core::define_flag! {
    /// Whether a selection of cells holds every cell of its table.
    pub enum Whole {
        /// Some cells of the table stay out.
        Part,
        /// Every cell of the table.
        Table,
    }
}

/// A rectangle Select row, Select column or Select table picked, kept while
/// the caret stays where the pick left it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellPick {
    pub table: BlockId,
    pub rect: CellRect,
    pub at: CursorPosition,
}

/// What Select row, Select column or Select table takes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CellPickKind {
    /// Every cell of the rows the selection spans (`PROSE-FEAT-391`).
    Rows,
    /// Every cell of the columns the selection spans (`PROSE-FEAT-392`).
    Cols,
    /// Every cell of the table (`PROSE-FEAT-393`).
    Table,
}

/// The rectangle a cell of the shape covers.
fn rect_of(cell: &CellShape) -> Option<CellRect> {
    Some(CellRect::spanning(
        CellPos::new(cell.rows.start, cell.cols.start),
        CellPos::new(cell.rows.last()?, cell.cols.last()?),
    ))
}

/// The rectangle of the whole table.
fn whole_of(shape: &TableShape) -> Option<CellRect> {
    shape
        .cells
        .iter()
        .filter_map(rect_of)
        .reduce(CellRect::union)
}

/// `rect`, grown until no region of `shape` crosses its edge.
fn grown(shape: &TableShape, mut rect: CellRect) -> CellRect {
    loop {
        let next = shape
            .cells
            .iter()
            .filter_map(rect_of)
            .filter(|cell| cell.overlaps(rect))
            .fold(rect, CellRect::union);
        if next == rect {
            return rect;
        }
        rect = next;
    }
}

/// The range `rect` makes of `shape`, counted.
fn range_of(table: TreeID, shape: &TableShape, rect: CellRect) -> CellRange {
    let rect = grown(shape, rect);
    let held = shape
        .cells
        .iter()
        .filter_map(rect_of)
        .filter(|cell| cell.overlaps(rect))
        .count();
    CellRange {
        table: block_id(table),
        rect,
        cells: Count::new(u32::try_from(held).unwrap_or(u32::MAX)),
        whole: Whole::from_bool(whole_of(shape) == Some(rect)),
    }
}

impl ProseUiState {
    /// The selection of cells the view holds, if any.
    #[must_use]
    pub fn cell_range(&self) -> Option<CellRange> {
        let cursor = self.cursor?;
        if let Some(pick) = self.cell_pick.filter(|pick| pick.at == cursor) {
            let shape = self.shaped.tables.get(&tree_id(pick.table))?;
            return Some(range_of(tree_id(pick.table), shape, pick.rect));
        }
        let (anchor, _) = cursor.anchor?;
        let (table, shape, from, _) = self.cell_place(anchor)?;
        let (other, _, to, _) = self.cell_place(cursor.block_id)?;
        if other != table || from == to {
            return None;
        }
        let rect = rect_of(shape.cells.get(from)?)?.union(rect_of(shape.cells.get(to)?)?);
        Some(range_of(table, shape, rect))
    }

    /// Pick the rows, the columns or the whole table under the caret or the
    /// selection of cells. Nothing happens outside a table.
    pub fn pick_cells(&mut self, kind: CellPickKind) {
        let Some(cursor) = self.cursor else {
            return;
        };
        let Some((table, shape, cell, _)) = self.cell_place(cursor.block_id) else {
            return;
        };
        let Some(whole) = whole_of(shape) else {
            return;
        };
        let held = self
            .cell_range()
            .map(|range| range.rect)
            .or_else(|| shape.cells.get(cell).and_then(rect_of));
        let Some(held) = held else {
            return;
        };
        let rect = match kind {
            CellPickKind::Rows => CellRect::spanning(
                CellPos::new(held.top_left.row, whole.top_left.col),
                CellPos::new(held.bottom_right.row, whole.bottom_right.col),
            ),
            CellPickKind::Cols => CellRect::spanning(
                CellPos::new(whole.top_left.row, held.top_left.col),
                CellPos::new(whole.bottom_right.row, held.bottom_right.col),
            ),
            CellPickKind::Table => whole,
        };
        // The caret rests at the start of the cell under it, so the pick
        // holds until a key or a press moves it.
        let at = CursorPosition {
            block_id: cursor.block_id,
            offset: Pos::<DocChar>::ZERO,
            anchor: None,
        };
        self.cursor = Some(at);
        self.cell_pick = Some(CellPick {
            table: block_id(table),
            rect,
            at,
        });
    }

    /// What of a table holds the focus, for the panel (`PROSE-UI-425` to
    /// `PROSE-UI-428`).
    #[must_use]
    pub fn table_focus(&self) -> TableFocus {
        let count = |n: u32| Count::<GridCount>::new(n);
        if let Some(range) = self.cell_range() {
            let rows = count(range.rect.row_count().get());
            let cols = count(range.rect.col_count().get());
            return if range.whole == Whole::Table {
                TableFocus::Table { rows, cols }
            } else {
                TableFocus::Cells {
                    cells: range.cells,
                    rows,
                    cols,
                }
            };
        }
        match self.cursor {
            Some(cursor)
                if self.selection().is_none() && self.cell_place(cursor.block_id).is_some() =>
            {
                TableFocus::Caret
            }
            _ => TableFocus::Outside,
        }
    }
}

#[cfg(test)]
#[path = "cell_selection_tests.rs"]
mod tests;
