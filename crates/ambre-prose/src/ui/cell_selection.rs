//! The selection of cells: a rectangle of one table's grid
//! (`features/ambre-spec-prose-table-configuration.md section 3`, the
//! selection). The view holds it and the document never stores it
//! (`PROSE-FEAT-433`).
//!
//! A drag or a Shift move whose two ends sit in two cells of one table
//! reads as the cells between them (`PROSE-FEAT-442`, `PROSE-FEAT-443`).
//! Select row, Select column and Select table pick a rectangle the view
//! keeps until the caret moves (`PROSE-FEAT-444` to `PROSE-FEAT-446`).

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
/// (`PROSE-FEAT-434`).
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
    /// Every cell of the rows the selection spans (`PROSE-FEAT-444`).
    Rows,
    /// Every cell of the columns the selection spans (`PROSE-FEAT-445`).
    Cols,
    /// Every cell of the table (`PROSE-FEAT-446`).
    Table,
}

/// The rectangle a cell of the shape covers.
fn rect_of(cell: &CellShape) -> Option<CellRect> {
    Some(CellRect::spanning(
        CellPos::new(cell.rows.start, cell.cols.start),
        CellPos::new(cell.rows.last()?, cell.cols.last()?),
    ))
}

impl CellRange {
    /// Whether it takes `cell` in.
    pub(super) fn holds(&self, cell: &CellShape) -> bool {
        rect_of(cell).is_some_and(|rect| rect.overlaps(self.rect))
    }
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

    /// Where the bar over the selection of cells sits on the canvas: the
    /// top-centre of its first row, on the page that shows it
    /// (`PROSE-UI-478`). `None` with no selection of cells.
    #[must_use]
    pub fn cell_bar(&self) -> Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>> {
        use ambre_core::{Px, View};
        let range = self.cell_range()?;
        let table = tree_id(range.table);
        let shape = self.shaped.tables.get(&table)?;
        let top = shape.row_top(range.rect.top_left.row)?;
        let left = *shape.col_x.get(range.rect.top_left.col)?;
        let right = shape
            .col_x
            .get(range.rect.bottom_right.col.next())
            .copied()
            .unwrap_or(left);
        let index = self.flow_index(&table)?;
        let block = self.shaped.block(index)?;
        let last = block.last_page();
        let layout = &self.shaped.layout;
        let scale = self.viewport.scale();
        block.page_span().into_iter().find_map(|page| {
            let (pieces, _) = self.pieces(page);
            let piece = pieces.iter().find(|piece| piece.index == index)?.fragment;
            if page != last && top >= piece.run_top + piece.height {
                return None;
            }
            let x = layout.margin_left + (left + right) / 2.0;
            let y = self.column.page_top_y(page)
                + layout.body_top()
                + piece.top
                + (top.max(piece.run_top) - piece.run_top);
            Some(ambre_core::Point::new(
                self.column.left(&self.viewport) + Px::<View>::new(x.get() * scale),
                Px::<View>::new((y - self.viewport.scroll_y).get() * scale),
            ))
        })
    }

    /// What of a table holds the focus, for the panel (`PROSE-UI-472` to
    /// `PROSE-UI-475`).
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
        match (self.focused_cell(), self.selection()) {
            (Some(_), None) => TableFocus::Caret,
            (Some(_), Some(_)) => TableFocus::Text,
            (None, _) => TableFocus::Outside,
        }
    }

    /// A block of the cell that holds the caret, or the whole of a selection.
    ///
    /// A merge covers the cells after its first one, and the selection that
    /// made it keeps an end in one of them. No layout places that end, so the
    /// other one names the cell.
    pub(super) fn focused_cell(&self) -> Option<BlockId> {
        let cursor = self.cursor?;
        let at = cursor.block_id;
        let from = cursor.anchor.map_or(at, |(block, _)| block);
        let cell = |block| {
            let (table, _, cell, _) = self.cell_place(block)?;
            Some((table, cell))
        };
        let covered = |block| self.reading_rank(block).is_none();
        match (cell(at), cell(from)) {
            (Some(one), Some(other)) if one == other => Some(at),
            (Some(_), None) if covered(from) => Some(at),
            (None, Some(_)) if covered(at) => Some(from),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "cell_selection_tests.rs"]
mod tests;
