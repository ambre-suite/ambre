//! The caret's walk through the tables of the page
//! (`features/ambre-spec-prose-selection.md section 2`, moving through a
//! table). It reads the reading order of the text blocks, a table's cells
//! included, and the cell above or below a column.
//!
//! Everything here reads the layout in force. A table the window does not
//! carry has no shape, so a move passes it the way it passes a picture.

use ambre_bus::app::grid::Row;
use ambre_core::StepDirection;
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Point, Px, View};
use loro::TreeID;

use crate::logic::layout::run::{CellBlock, CellShape, Flow, ShapeCell, TableShape};
use crate::logic::outcome::{block_id, tree_id};
use crate::message::{BlockId, Page};
use crate::ui::hit::{Fragment, cell_frame};
use crate::ui::state::ProseUiState;

/// Where a block of a cell sat, in the last layout that carried its table.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CellSeat {
    block: BlockId,
    table: TreeID,
    place: (Pos<ShapeCell>, Pos<CellBlock>),
}

/// The place of a text block in the reading order of the document. It is the
/// block in the flow, then for a cell block the cell and the place there.
pub(crate) type ReadingRank = (Pos<Flow>, Option<(Pos<ShapeCell>, Pos<CellBlock>)>);

/// Which side of a row a vertical move enters a cell from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    /// From above: the move lands in the cell's first block.
    Top,
    /// From below: the move lands in the cell's last block.
    Bottom,
}

impl Entry {
    fn of(direction: StepDirection) -> Self {
        match direction {
            StepDirection::Forward => Self::Top,
            StepDirection::Backward => Self::Bottom,
        }
    }
}

/// The block of `cell` a move entering it from `entry` lands in.
fn entered(cell: &CellShape, entry: Entry) -> Option<BlockId> {
    let held = match entry {
        Entry::Top => cell.blocks.first(),
        Entry::Bottom => cell.blocks.as_slice().last(),
    };
    held.map(|(id, _, _)| block_id(*id))
}

/// The cell of `table` that covers `row` closest to the column `x`: the one
/// whose box holds it, or else the nearest edge. A merged region covers each
/// row it spans, so it answers once for the whole run of them.
fn cell_under(table: &TableShape, row: Pos<Row>, x: Px<Doc>) -> Option<&CellShape> {
    // A cell that holds the column wins over one whose edge touches it.
    let distance = |cell: &CellShape| {
        let right = cell.x + cell.width;
        if x < cell.x {
            (true, (cell.x - x).get())
        } else if x >= right {
            (true, (x - right).get())
        } else {
            (false, 0.0)
        }
    };
    table
        .cells
        .iter()
        .filter(|cell| cell.rows.contains(row))
        .min_by(|a, b| {
            let (a, b) = (distance(a), distance(b));
            a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
        })
}

/// The first row past `row` in `direction`, or `None` past the table's edge.
fn row_beside(table: &TableShape, row: Pos<Row>, direction: StepDirection) -> Option<Pos<Row>> {
    match direction {
        StepDirection::Forward => {
            let next = row.next();
            (next.len_from(Pos::<Row>::ZERO) < row_count(table)).then_some(next)
        }
        StepDirection::Backward => row.prev(),
    }
}

/// How many rows the shape of `table` holds.
fn row_count(table: &TableShape) -> Len<Row> {
    table.row_tops.len().saturating_sub(Len::<Row>::ONE)
}

impl ProseUiState {
    /// The table that holds the cell block `block`, its shape, and the cell
    /// and the place in that cell the block sits at.
    pub(crate) fn cell_place(
        &self,
        block: BlockId,
    ) -> Option<(TreeID, &TableShape, Pos<ShapeCell>, Pos<CellBlock>)> {
        let (table, cell, at) = self.shaped.cell_at(&tree_id(block))?;
        let shape = self.shaped.tables.get(&table)?;
        Some((table, shape, cell, at))
    }

    /// Where a text block stands in the reading order: a cell block sorts
    /// inside its table, cell by cell (`PROSE-UI-418`).
    pub(crate) fn reading_rank(&self, block: BlockId) -> Option<ReadingRank> {
        if let Some((table, _, cell, at)) = self.cell_place(block) {
            return Some((self.flow_index(&table)?, Some((cell, at))));
        }
        if let Some(index) = self.flow_index(&tree_id(block)) {
            return Some((index, None));
        }
        let seat = self.unloaded_seat(block)?;
        Some((self.flow_index(&seat.table)?, Some(seat.place)))
    }

    /// Where `block` sat in its table, while that table is not loaded. A
    /// table in view says itself what it holds: a merge may hide the cell.
    pub(super) fn unloaded_seat(&self, block: BlockId) -> Option<CellSeat> {
        let seat = self.cell_seats.iter().find(|seat| seat.block == block)?;
        (!self.shaped.tables.contains_key(&seat.table)).then_some(*seat)
    }

    /// Remember where the ends of the selection sit in their tables, before
    /// the layout in force goes. The next one may not carry those tables
    /// (`PROSE-UI-698`).
    pub(super) fn keep_cell_seats(&mut self) {
        let Some(caret) = self.cursor else {
            self.cell_seats.clear();
            return;
        };
        let ends = [Some(caret.block_id), caret.anchor.map(|spot| spot.0)];
        let seats = ends.into_iter().flatten().filter_map(|block| {
            let read = self.cell_place(block).map(|(table, _, cell, at)| CellSeat {
                block,
                table,
                place: (cell, at),
            });
            let kept = || self.cell_seats.iter().find(|seat| seat.block == block);
            read.or_else(|| kept().copied())
        });
        self.cell_seats = seats.collect();
    }

    /// The table that holds the cell block `block`, and the top of the
    /// block's run from the top of the table.
    pub(crate) fn cell_top(&self, block: BlockId) -> Option<(TreeID, Px<Doc>)> {
        let (table, shape, cell, at) = self.cell_place(block)?;
        let held = shape.cells.get(cell)?;
        let frame = cell_frame(shape, held)?;
        let (_, top, _) = held.blocks.get(at)?;
        Some((table, frame.text_y + *top))
    }

    /// The page that shows `y`, a height down the flow block at `index`, and
    /// the fragment there. A height past the last fragment falls on the last
    /// page.
    pub(crate) fn flow_piece(&self, index: Pos<Flow>, y: Px<Doc>) -> Option<(Pos<Page>, Fragment)> {
        let block = self.shaped.block(index)?;
        let last = block.last_page();
        block.page_span().into_iter().find_map(|page| {
            let (pieces, _) = self.pieces(page);
            let piece = pieces.iter().find(|piece| piece.index == index)?.fragment;
            (page == last || y < piece.run_top + piece.height).then_some((page, piece))
        })
    }

    /// A point of the run of `block` on the canvas. A cell block counts from
    /// the top of its table, as the caret does (`PROSE-UI-419`). So a menu
    /// or a bar anchored to text inside a cell stands beside that text.
    pub(crate) fn run_to_screen(
        &self,
        block: BlockId,
        at: Point<Px<Doc>>,
    ) -> Option<Point<Px<View>>> {
        let Some((table, top)) = self.cell_top(block) else {
            let (page, piece) = self.fragment_at(block, at.y)?;
            return Some(self.to_screen(block, page, piece, at));
        };
        let y = top + at.y;
        let (page, piece) = self.flow_piece(self.flow_index(&table)?, y)?;
        let layout = &self.shaped.layout;
        let indent = self
            .run_of(block)
            .map_or(Px::<Doc>::ZERO, |run| run.indent());
        let page_x = layout.margin_left + self.text_left(block) + indent + at.x;
        let page_y = layout.body_top() + piece.top - piece.run_top + y;
        let scale = self.viewport.scale();
        Some(Point::new(
            self.column.left(&self.viewport) + Px::<View>::new(page_x.get() * scale),
            Px::<View>::new(
                (self.column.page_top_y(page) + page_y - self.viewport.scroll_y).get() * scale,
            ),
        ))
    }

    /// The left edge of the text of `block`, from the left of the column:
    /// inside its cell for a cell block, zero for any other.
    pub(crate) fn text_left(&self, block: BlockId) -> Px<Doc> {
        self.cell_place(block)
            .and_then(|(_, table, cell, _)| cell_frame(table, table.cells.get(cell)?))
            .map_or(Px::<Doc>::ZERO, |frame| frame.text_x)
    }

    /// The text block next to `block` in reading order (`PROSE-UI-416`). It
    /// is the next block of its cell, the next cell, then past the table.
    pub(crate) fn reading_neighbour(
        &self,
        block: BlockId,
        direction: StepDirection,
    ) -> Option<BlockId> {
        let Some((table, shape, cell, at)) = self.cell_place(block) else {
            let index = self.flow_index(&tree_id(block))?;
            return self.item_beside(index, direction, None);
        };
        let entry = Entry::of(direction);
        let cells = shape.cells.as_slice();
        let cell_index = cell.to_usize();
        let in_cell = cells.get(cell_index).and_then(|held| match direction {
            StepDirection::Forward => held.blocks.get(at.next()),
            StepDirection::Backward => at.prev().and_then(|prev| held.blocks.get(prev)),
        });
        if let Some((id, _, _)) = in_cell {
            return Some(block_id(*id));
        }
        let other_cell = match direction {
            StepDirection::Forward => cells
                .get(cell_index + 1..)
                .and_then(|rest| rest.iter().find_map(|held| entered(held, entry))),
            StepDirection::Backward => cells
                .get(..cell_index)
                .and_then(|rest| rest.iter().rev().find_map(|held| entered(held, entry))),
        };
        other_cell.or_else(|| self.item_beside(self.flow_index(&table)?, direction, None))
    }

    /// The text block a vertical move from `block` lands in, at the column
    /// `x` (`PROSE-UI-422`, `PROSE-UI-423`, `PROSE-UI-424`). It is the next
    /// block of its cell, the cell above or below under `x`, then past the
    /// table.
    pub(crate) fn vertical_neighbour(
        &self,
        block: BlockId,
        direction: StepDirection,
        x: Px<Doc>,
    ) -> Option<BlockId> {
        let Some((table, shape, cell, at)) = self.cell_place(block) else {
            let index = self.flow_index(&tree_id(block))?;
            return self.item_beside(index, direction, Some(x));
        };
        let held = shape.cells.get(cell)?;
        let in_cell = match direction {
            StepDirection::Forward => held.blocks.get(at.next()),
            StepDirection::Backward => at.prev().and_then(|prev| held.blocks.get(prev)),
        };
        if let Some((id, _, _)) = in_cell {
            return Some(block_id(*id));
        }
        // The row past the cell's span: a merged region is left in one move.
        let row = match direction {
            StepDirection::Forward => {
                Some(held.rows.end).filter(|row| row.len_from(Pos::<Row>::ZERO) < row_count(shape))
            }
            StepDirection::Backward => held.rows.start.prev(),
        };
        if let Some(found) = row.and_then(|row| enter_rows(shape, row, direction, x)) {
            return Some(found);
        }
        self.item_beside(self.flow_index(&table)?, direction, Some(x))
    }

    /// The first text block past the block at `index` in `direction`. A
    /// table on the way is entered. A horizontal move enters its first cell
    /// or its last, and a vertical one the cell under the column `x`.
    pub(super) fn item_beside(
        &self,
        index: Pos<Flow>,
        direction: StepDirection,
        x: Option<Px<Doc>>,
    ) -> Option<BlockId> {
        let mut items = self.shaped.window_blocks();
        let stop = |(at, placed): (Pos<Flow>, &crate::logic::layout::place::BlockLayout)| {
            let past = match direction {
                StepDirection::Forward => at > index,
                StepDirection::Backward => at < index,
            };
            if !past {
                return None;
            }
            self.stop_in(placed.block_id, direction, x)
        };
        match direction {
            StepDirection::Forward => items.find_map(stop),
            StepDirection::Backward => items.rev().find_map(stop),
        }
    }

    /// The text block a move in `direction` lands in at the top-level block
    /// `id`. A text block answers itself, and a table one of its cell
    /// blocks. Any other block answers `None`.
    fn stop_in(&self, id: TreeID, direction: StepDirection, x: Option<Px<Doc>>) -> Option<BlockId> {
        if self.shaped.blocks.contains_key(&id) {
            return Some(block_id(id));
        }
        let table = self.shaped.tables.get(&id)?;
        match x {
            Some(x) => {
                let row = match direction {
                    StepDirection::Forward => Pos::<Row>::ZERO,
                    StepDirection::Backward => row_count(table).last()?,
                };
                enter_rows(table, row, direction, x)
            }
            None => {
                let entry = Entry::of(direction);
                let cells = table.cells.as_slice();
                match direction {
                    StepDirection::Forward => cells.iter().find_map(|held| entered(held, entry)),
                    StepDirection::Backward => {
                        cells.iter().rev().find_map(|held| entered(held, entry))
                    }
                }
            }
        }
    }

    /// The first and the last text block of the document in reading order,
    /// when the window carries the document's first block or its last. A
    /// table at either end is entered by its first cell or its last
    /// (`PROSE-UI-417`).
    pub(crate) fn reading_end(&self, direction: StepDirection) -> Option<BlockId> {
        let mut items = self.shaped.window_blocks();
        let (edge, wanted) = match direction {
            StepDirection::Backward => (items.next()?, Pos::<Flow>::ZERO),
            StepDirection::Forward => (
                items.next_back()?,
                self.shaped
                    .block_count()
                    .last()
                    .unwrap_or(Pos::<Flow>::ZERO),
            ),
        };
        if edge.0 != wanted {
            return None;
        }
        let inward = match direction {
            StepDirection::Backward => StepDirection::Forward,
            StepDirection::Forward => StepDirection::Backward,
        };
        let mut items = self.shaped.window_blocks();
        let stop = |(_, placed): (Pos<Flow>, &crate::logic::layout::place::BlockLayout)| {
            self.stop_in(placed.block_id, inward, None)
        };
        match inward {
            StepDirection::Forward => items.find_map(stop),
            StepDirection::Backward => items.rev().find_map(stop),
        }
    }
}

/// The block a vertical move lands in when it enters `table` at `row` under
/// the column `x`. A row whose cell there holds no text is passed, in
/// `direction`.
fn enter_rows(
    table: &TableShape,
    row: Pos<Row>,
    direction: StepDirection,
    x: Px<Doc>,
) -> Option<BlockId> {
    let entry = Entry::of(direction);
    let mut row = Some(row);
    while let Some(at) = row {
        if let Some(found) = cell_under(table, at, x).and_then(|cell| entered(cell, entry)) {
            return Some(found);
        }
        row = row_beside(table, at, direction);
    }
    None
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "caret_table_tests.rs"]
mod tests;
