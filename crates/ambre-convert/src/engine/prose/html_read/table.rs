//! The tables of a paste: their spans, their grid as a browser lays it out,
//! and the items the blocks and tables make.

use ambre_core::index::{Axis, Len, Pos, Span};
use ambre_prose_form::clip::{
    ClipBlock, ClipCell, ClipCover, ClipItem, ClipRow, ClipTable, PASTE_MAX_CELLS,
};

use crate::engine::prose::html_read::state::{
    COLSPAN_MAX, COLUMNS_MAX, GridCol, OpenTable, ROWSPAN_MAX, ReadBlock, ReadCell, ReadTable,
    Reader, RowReach, SpanAttr, TablePart, TableTag,
};
use crate::markup::{HtmlAttr, attr};

impl Reader {
    /// Open a table, or a cell of the kept one, once the block the element
    /// opens closed the block before it. A row holds no block of its own.
    pub(super) fn enter_table(&mut self, element: TableTag, attrs: &[HtmlAttr]) -> TablePart {
        let at = self.next_block();
        match (element, self.open_tables.last_mut()) {
            (TableTag::Table, None) => {
                self.open_tables.push(OpenTable::Kept(ReadTable {
                    blocks: Span::new(at, at),
                    rows: Vec::new(),
                }));
                TablePart::Table
            }
            (TableTag::Table, Some(_)) => {
                self.open_tables.push(OpenTable::Flattened);
                TablePart::Table
            }
            (TableTag::Row, Some(OpenTable::Kept(table))) => {
                table.rows.push(Vec::new());
                TablePart::Outside
            }
            (TableTag::Cell, Some(OpenTable::Kept(table))) => {
                if table.rows.is_empty() {
                    table.rows.push(Vec::new());
                }
                if let Some(row) = table.rows.last_mut() {
                    row.push(ReadCell {
                        blocks: Span::new(at, at),
                        cols: colspan(attrs),
                        rows: rowspan(attrs),
                    });
                }
                TablePart::Cell
            }
            _ => TablePart::Outside,
        }
    }

    /// Close a cell of the kept table, or a table, once the element's own
    /// block is written.
    pub(super) fn leave_table(&mut self, part: TablePart) {
        let end = self.next_block();
        match part {
            TablePart::Outside => {}
            TablePart::Cell => {
                if let Some(OpenTable::Kept(table)) = self.open_tables.last_mut()
                    && let Some(cell) = table.rows.last_mut().and_then(|row| row.last_mut())
                {
                    cell.blocks = Span::new(cell.blocks.start, end);
                }
            }
            TablePart::Table => {
                if let Some(OpenTable::Kept(mut table)) = self.open_tables.pop() {
                    table.blocks = Span::new(table.blocks.start, end);
                    self.tables.push(table);
                }
            }
        }
    }
}

/// The number an HTML span attribute holds, read as a browser reads it:
/// its leading digits, capped at `cap`. None, or zero, reads as `None`.
fn span_attr<A: Axis>(attrs: &[HtmlAttr], which: SpanAttr, cap: Len<A>) -> Option<Len<A>> {
    let name = match which {
        SpanAttr::Colspan => "colspan",
        SpanAttr::Rowspan => "rowspan",
    };
    let value = attr(attrs, name)?.trim();
    let digits = value
        .find(|c: char| !c.is_ascii_digit())
        .map_or(value, |end| value.get(..end).unwrap_or(""));
    // A number too long to parse is past every cap, so it reads as the cap.
    let span = if digits.is_empty() {
        0
    } else {
        digits.parse::<u32>().unwrap_or(u32::MAX)
    };
    (span > 0).then(|| Len::<A>::new(span).min(cap))
}

/// How many columns a cell covers: one unless its `colspan` asks more.
fn colspan(attrs: &[HtmlAttr]) -> Len<GridCol> {
    span_attr(attrs, SpanAttr::Colspan, COLSPAN_MAX).unwrap_or(Len::new(1))
}

/// How many rows a cell covers. A `rowspan` of zero reaches the end of the
/// table, and none reads as one row.
fn rowspan(attrs: &[HtmlAttr]) -> RowReach {
    if attr(attrs, "rowspan").map(str::trim) == Some("0") {
        return RowReach::ToEnd;
    }
    RowReach::Rows(span_attr(attrs, SpanAttr::Rowspan, ROWSPAN_MAX).unwrap_or(Len::new(1)))
}

/// One slot of a grid being laid out.
#[derive(Clone, Copy)]
enum Slot {
    Free,
    Own(Span<ReadBlock>),
    Covered(ClipCover),
}

/// The grid a table's cells lay out on, as a browser places them. Each cell
/// takes the first free slot of its row, and covers the slots its spans
/// ask for. A span stops at a slot another cell holds, so no two cells
/// overlap. `None` when a cell reaches past [`COLUMNS_MAX`], when the grid
/// would hold more than [`PASTE_MAX_CELLS`] slots, or when the table holds
/// no cell.
///
/// A row of no cell still becomes a row as wide as the widest, and a span
/// covers rows of no cell. So the slots are counted as they are set, and
/// the grid is refused before it is filled (`PROSE-163`, audit `W709`).
fn layout(rows: &[Vec<ReadCell>]) -> Option<Vec<Vec<Slot>>> {
    let height = rows.len();
    let max = COLUMNS_MAX.to_usize();
    let cap = usize::try_from(PASTE_MAX_CELLS.get()).unwrap_or(usize::MAX);
    if height > cap {
        return None;
    }
    let mut grid: Vec<Vec<Slot>> = vec![Vec::new(); height];
    let mut placed: usize = 0;
    let free = |grid: &Vec<Vec<Slot>>, row: usize, col: usize| {
        grid.get(row)
            .is_some_and(|cells| matches!(cells.get(col), None | Some(Slot::Free)))
    };
    let set = |grid: &mut Vec<Vec<Slot>>, row: usize, col: usize, slot: Slot| {
        if let Some(cells) = grid.get_mut(row) {
            if cells.len() <= col {
                cells.resize(col + 1, Slot::Free);
            }
            if let Some(place) = cells.get_mut(col) {
                *place = slot;
            }
        }
    };
    for (row, cells) in rows.iter().enumerate() {
        let mut col = 0;
        for cell in cells {
            while !free(&grid, row, col) {
                col += 1;
            }
            let wanted = cell.cols.to_usize();
            if col + wanted > max {
                return None;
            }
            let width = (0..wanted)
                .take_while(|step| free(&grid, row, col + step))
                .count()
                .max(1);
            let below = height - row;
            let wanted = match cell.rows {
                RowReach::Rows(rows) => rows.to_usize().clamp(1, below),
                RowReach::ToEnd => below,
            };
            let depth = 1
                + (1..wanted)
                    .take_while(|down| (0..width).all(|step| free(&grid, row + down, col + step)))
                    .count();
            placed = placed.saturating_add(width.saturating_mul(depth));
            if placed > cap {
                return None;
            }
            set(&mut grid, row, col, Slot::Own(cell.blocks));
            for step in 1..width {
                set(&mut grid, row, col + step, Slot::Covered(ClipCover::Left));
            }
            for down in 1..depth {
                for step in 0..width {
                    set(
                        &mut grid,
                        row + down,
                        col + step,
                        Slot::Covered(ClipCover::Above),
                    );
                }
            }
            col += width;
        }
    }
    let width = grid.iter().map(Vec::len).max().unwrap_or(0);
    if width == 0 || height.saturating_mul(width) > cap {
        return None;
    }
    for cells in &mut grid {
        cells.resize(width, Slot::Free);
    }
    Some(grid)
}

/// The items the blocks of a walk and its kept tables make, in document
/// order. A table whose grid does not lay out reads as its blocks.
pub(super) fn items(blocks: Vec<ClipBlock>, tables: Vec<ReadTable>) -> Vec<ClipItem> {
    let end = Pos::<ReadBlock>::from_usize(blocks.len());
    let mut slots: Vec<Option<ClipBlock>> = blocks.into_iter().map(Some).collect();
    let mut take = |span: Span<ReadBlock>| -> Vec<ClipBlock> {
        slots
            .get_mut(span.to_usize_range())
            .map(|range| range.iter_mut().filter_map(Option::take).collect())
            .unwrap_or_default()
    };
    let mut items = Vec::new();
    let mut next = Pos::<ReadBlock>::ZERO;
    for table in tables {
        items.extend(
            take(Span::new(next, table.blocks.start))
                .into_iter()
                .map(ClipItem::Block),
        );
        next = table.blocks.end;
        let Some(grid) = layout(&table.rows) else {
            items.extend(take(table.blocks).into_iter().map(ClipItem::Block));
            continue;
        };
        let rows: Vec<ClipRow> = grid
            .into_iter()
            .map(|cells| ClipRow {
                cells: cells
                    .into_iter()
                    .map(|slot| match slot {
                        Slot::Free => ClipCell::Own(Vec::new()),
                        Slot::Own(span) => ClipCell::Own(take(span)),
                        Slot::Covered(cover) => ClipCell::Covered(cover),
                    })
                    .collect(),
            })
            .collect();
        // What the table holds outside its cells, a caption for example,
        // lands before it.
        items.extend(take(table.blocks).into_iter().map(ClipItem::Block));
        items.push(ClipItem::Table(ClipTable { rows }));
    }
    items.extend(take(Span::new(next, end)).into_iter().map(ClipItem::Block));
    items
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "table_tests.rs"]
mod tests;
