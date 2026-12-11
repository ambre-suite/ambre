//! Tables: the grid, the merged regions, and the commands that change them
//! (`features/ambre-spec-prose-tables.md`).
//!
//! A table, a row and a cell are three block types of the tree. So a cell's
//! identity survives every insert, delete and move around it. A merged region
//! is stored as its two corner cells and a stamp, never as a span
//! (`PROSE-009`). The rectangle it covers is worked out here, from the grid the
//! table has now, every time it is read.
//!
//! **Who decides which region survives.** [`surviving_regions`] reads the
//! region records and the grid of live cells, and nothing else
//! (`PROSE-FEAT-229`). Every peer holds both once the documents converge, so
//! every peer keeps the same regions without exchanging anything more.

use ambre_core::index::{Len, Pos};
use ambre_core::{PrintLength, StoredAsI64};
use ambre_core::{Pt, Rgb, StepDirection};
use loro::{LoroDoc, LoroTree, LoroValue, TreeID, TreeParentId};

use crate::doc::{self, Region};
use crate::logic::outcome::{ProseOutcome, block_id};
use crate::message::{BlockType, CellBorder, ProseEvent, ProseRefusal, TableValue, VAlign};
use ambre_bus::app::grid::{CellPos, CellRect, Col, Row};

use super::ProseState;
use ambre_core::crdt::CrdtName as _;

/// A table as it stands: its rows in order, and each row's cells in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Grid {
    pub table: TreeID,
    pub rows: Vec<TreeID>,
    pub cells: Vec<Vec<TreeID>>,
}

impl Grid {
    /// The grid of a live table, or `None` when the id names no table.
    pub(crate) fn read(tree: &LoroTree, table: &TreeID) -> Option<Self> {
        if doc::block_type_of(tree, table) != Some(BlockType::Table) {
            return None;
        }
        let rows = doc::children_of(tree, Some(*table));
        let cells = rows
            .iter()
            .map(|row| doc::children_of(tree, Some(*row)))
            .collect();
        Some(Self {
            table: *table,
            rows,
            cells,
        })
    }

    /// The row and column a cell sits at.
    pub(crate) fn position_of(&self, cell: &TreeID) -> Option<CellPos> {
        self.cells.iter().enumerate().find_map(|(row, cells)| {
            cells
                .iter()
                .position(|candidate| candidate == cell)
                .map(|col| CellPos::new(Pos::<Row>::from_usize(row), Pos::<Col>::from_usize(col)))
        })
    }

    /// The cell at a grid position, when its row holds one there.
    pub(crate) fn cell(&self, at: CellPos) -> Option<TreeID> {
        self.cells
            .get(at.row.to_usize())?
            .get(at.col.to_usize())
            .copied()
    }

    /// How many rows the grid holds.
    pub(crate) fn row_count(&self) -> Len<Row> {
        Len::<Row>::of(self.rows.len())
    }

    /// The grid position of a cell, then the cell itself, in reading order.
    fn reading_order(&self) -> impl Iterator<Item = (CellPos, TreeID)> + '_ {
        self.cells.iter().enumerate().flat_map(|(row, cells)| {
            cells.iter().enumerate().map(move |(col, cell)| {
                (
                    CellPos::new(Pos::<Row>::from_usize(row), Pos::<Col>::from_usize(col)),
                    *cell,
                )
            })
        })
    }
}

/// The rectangle a region covers in the grid the table has now.
///
/// `None` when either corner no longer resolves to a live cell of this table
/// (`PROSE-009`, `PROSE-FEAT-253`).
pub(crate) fn rect_of(grid: &Grid, region: &Region) -> Option<CellRect> {
    let anchor = grid.position_of(&region.anchor)?;
    let extent = grid.position_of(&region.extent)?;
    Some(CellRect::spanning(anchor, extent))
}

/// The regions that stand, each with its rectangle, and the ones to drop.
///
/// A region whose corners no longer resolve is dropped (`PROSE-FEAT-253`). Of
/// two regions covering one cell the later stands (`PROSE-FEAT-254`). The
/// later is the greater stamp, then the greater anchor, so every peer breaks a
/// tie alike. The answer reads the records and the grid alone
/// (`PROSE-FEAT-229`).
pub(crate) fn surviving_regions(
    grid: &Grid,
    regions: &[Region],
) -> (Vec<(Region, CellRect)>, Vec<Region>) {
    let mut ordered: Vec<&Region> = regions.iter().collect();
    ordered.sort_by_key(|region| std::cmp::Reverse((region.stamp, region.anchor)));
    let mut kept: Vec<(Region, CellRect)> = Vec::new();
    let mut dropped = Vec::new();
    for region in ordered {
        match rect_of(grid, region) {
            Some(rect) if !kept.iter().any(|(_, other)| other.overlaps(rect)) => {
                kept.push((*region, rect));
            }
            _ => dropped.push(*region),
        }
    }
    kept.sort_by_key(|(region, _)| region.anchor);
    (kept, dropped)
}

/// The Lamport time the next operation of this document will carry.
///
/// A region written after another one was seen carries a greater stamp than
/// it, which is what "the later of the two" means (`PROSE-FEAT-254`). Two
/// concurrent writes may share a stamp, and the anchor breaks the tie.
pub(super) fn next_stamp(document: &LoroDoc) -> ambre_core::LamportStamp {
    let mut next = 0_i64;
    for id in document.oplog_frontiers().iter() {
        let Some(change) = document.get_change(id) else {
            continue;
        };
        let offset = i64::from(id.counter) - i64::from(change.id.counter);
        next = next.max(i64::from(change.lamport) + offset + 1);
    }
    ambre_core::LamportStamp::from_i64(next)
}

/// The blocks under `block`, depth first, children in order: the document
/// flow inside it. A peer writes the tree and nothing bounds its depth, so
/// the walk holds its own stack, never the call stack (`PROSE-140`).
fn descendants<'t>(tree: &'t LoroTree, block: &TreeID) -> impl Iterator<Item = TreeID> + 't {
    let mut pending: Vec<TreeID> = doc::children_of(tree, Some(*block));
    pending.reverse();
    std::iter::from_fn(move || {
        let next = pending.pop()?;
        pending.extend(doc::children_of(tree, Some(next)).into_iter().rev());
        Some(next)
    })
}

/// Whether any text block under `block` holds a character.
fn holds_text(document: &LoroDoc, tree: &LoroTree, block: &TreeID) -> bool {
    descendants(tree, block).any(|child| {
        doc::block_type_of(tree, &child).is_some_and(|t| t.has_body())
            && !doc::get_block_text(document, &child).is_empty()
    })
}

/// The first text block of a cell, where a caret entering it lands.
fn first_text_block(tree: &LoroTree, block: &TreeID) -> Option<TreeID> {
    descendants(tree, block)
        .find(|child| doc::block_type_of(tree, child).is_some_and(|t| t.has_body()))
}

/// A width or a padding the format holds: finite, and not negative. A column
/// width must also be above zero.
fn usable(value: PrintLength<Pt>, floor: Floor) -> bool {
    value.is_finite()
        && (value > PrintLength::<Pt>::ZERO
            || (floor == Floor::ZeroAllowed && value == PrintLength::<Pt>::ZERO))
}

/// The least a width or a padding may be.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Floor {
    /// A column width: above zero.
    AboveZero,
    /// A border or a padding: zero or more.
    ZeroAllowed,
}

/// The reads a test takes of a table. The layout reads the grid and the
/// regions itself, through [`Grid`] and [`surviving_regions`].
#[cfg(test)]
impl ProseState {
    /// The grid of a live table.
    #[must_use]
    pub(crate) fn grid_of(&self, table: &TreeID) -> Option<Grid> {
        Grid::read(&doc::blocks(&self.doc), table)
    }

    /// The column widths a table carries, in points.
    #[must_use]
    pub(crate) fn column_widths(&self, table: &TreeID) -> Vec<PrintLength<Pt>> {
        doc::col_widths(&doc::blocks(&self.doc), table)
    }

    /// The regions a table holds, as the document stores them.
    #[must_use]
    pub(crate) fn regions_of(&self, table: &TreeID) -> Vec<Region> {
        doc::regions(&doc::blocks(&self.doc), table)
    }

    /// The regions that stand, with the rectangle each covers today.
    #[must_use]
    pub(crate) fn merged_rects(&self, table: &TreeID) -> Vec<(Region, CellRect)> {
        let tree = doc::blocks(&self.doc);
        let Some(grid) = Grid::read(&tree, table) else {
            return Vec::new();
        };
        surviving_regions(&grid, &doc::regions(&tree, table)).0
    }
}

impl ProseState {
    /// The table a row or a cell sits in.
    fn table_of(tree: &LoroTree, block: &TreeID) -> Option<TreeID> {
        let mut current = *block;
        loop {
            if doc::block_type_of(tree, &current) == Some(BlockType::Table) {
                return Some(current);
            }
            match tree.parent(current) {
                Some(TreeParentId::Node(parent)) => current = parent,
                _ => return None,
            }
        }
    }

    /// Mint one cell at the end of a row, holding one empty paragraph.
    fn mint_cell(&self, row: &TreeID) -> Option<TreeID> {
        let cell = doc::create_block(&self.doc, Some(*row), BlockType::TableCell)?;
        doc::create_block(&self.doc, Some(cell), BlockType::Paragraph)?;
        Some(cell)
    }

    /// Mint one row at the end of a table, holding `cols` cells.
    fn mint_row(&self, table: &TreeID, cols: Len<Col>) -> Option<TreeID> {
        let row = doc::create_block(&self.doc, Some(*table), BlockType::TableRow)?;
        for _ in 0..cols.get() {
            self.mint_cell(&row)?;
        }
        Some(row)
    }

    /// The attribute map of a live table, minted when it has none.
    fn table_attrs(&self, table: &TreeID) -> Option<doc::Fields<doc::AttrKey>> {
        let tree = doc::blocks(&self.doc);
        doc::attrs_at(&doc::node_of(&tree, table)?)
    }

    /// Drop one region record.
    fn drop_region(&self, table: &TreeID, anchor: &TreeID) -> Result<(), doc::WriteError> {
        let Some(map) = self
            .table_attrs(table)
            .and_then(|attrs| doc::map_at(&attrs, doc::AttrKey::Merged))
        else {
            return Err(doc::WriteError::Refused(
                doc::RefusalCause::RegionMapRefused,
            ));
        };
        map.delete(&anchor.to_string())
            .map_err(doc::WriteError::from)
    }

    /// Drop every region with a corner in the given positions
    /// (`PROSE-FEAT-049`). A region the positions merely cross keeps both
    /// corners (`PROSE-FEAT-237`).
    fn drop_regions_cornered_in(
        &self,
        grid: &Grid,
        doomed: impl Fn(CellPos) -> bool,
    ) -> Result<(), doc::WriteError> {
        let tree = doc::blocks(&self.doc);
        for region in doc::regions(&tree, &grid.table) {
            let cornered = [region.anchor, region.extent]
                .iter()
                .any(|corner| grid.position_of(corner).is_some_and(&doomed));
            if cornered {
                self.drop_region(&grid.table, &region.anchor)?;
            }
        }
        Ok(())
    }

    // -- the commands --------------------------------------------------------

    /// A table of `rows` by `cols`, every cell holding one empty paragraph and
    /// every column at the default width.
    pub(super) fn insert_table(
        &mut self,
        parent_id: Option<TreeID>,
        after_id: Option<TreeID>,
        rows: Len<Row>,
        cols: Len<Col>,
    ) -> ProseOutcome {
        if rows.is_zero() || cols.is_zero() {
            // A table of no column paints nothing and accepts no text
            // (`PROSE-FEAT-228`).
            return Self::err_table(TableValue::Size { rows, cols });
        }
        match self.mint_table(parent_id, after_id, rows, cols) {
            Ok(_) => self.commit_with(Vec::new()),
            Err(refused) => refused,
        }
    }

    /// Mint a table of `rows` by `cols` without committing it, for a caller
    /// that writes more in the same commit.
    pub(super) fn mint_table(
        &self,
        parent_id: Option<TreeID>,
        after_id: Option<TreeID>,
        rows: Len<Row>,
        cols: Len<Col>,
    ) -> Result<TreeID, ProseOutcome> {
        let table = self.mint_placed(parent_id, after_id, BlockType::Table)?;
        let Some(attrs) = self.table_attrs(&table) else {
            return Err(Self::err_write(doc::WriteError::Refused(
                doc::RefusalCause::AttrMapRefused,
            )));
        };
        let Some(widths) = doc::movable_list_at(&attrs, doc::AttrKey::ColWidths) else {
            return Err(Self::err_write(doc::WriteError::Refused(
                doc::RefusalCause::WidthListRefused,
            )));
        };
        for _ in 0..cols.get() {
            if let Err(e) = widths.push(f64::from(doc::DEFAULT_COLUMN_WIDTH.get())) {
                return Err(Self::err_write(e));
            }
        }
        if doc::map_at(&attrs, doc::AttrKey::Merged).is_none() {
            return Err(Self::err_write(doc::WriteError::Refused(
                doc::RefusalCause::RegionMapRefused,
            )));
        }
        for _ in 0..rows.get() {
            if self.mint_row(&table, cols).is_none() {
                return Err(Self::err_write(doc::WriteError::Refused(
                    doc::RefusalCause::TreeRefusedRow,
                )));
            }
        }
        Ok(table)
    }

    /// A row of one cell per column, after `after_row` or first
    /// (`PROSE-FEAT-227`).
    pub(super) fn insert_table_row(
        &mut self,
        table: &TreeID,
        after_row: Option<TreeID>,
    ) -> ProseOutcome {
        match self.add_row(table, after_row) {
            Ok(_) => self.commit_with(Vec::new()),
            Err(refused) => refused,
        }
    }

    /// The write half of a row insert, answering the new row.
    fn add_row(&self, table: &TreeID, after_row: Option<TreeID>) -> Result<TreeID, ProseOutcome> {
        let tree = doc::blocks(&self.doc);
        let Some(grid) = Grid::read(&tree, table) else {
            return Err(Self::err_no_block(table));
        };
        if let Some(after) = after_row
            && !grid.rows.contains(&after)
        {
            return Err(Self::err_no_block(&after));
        }
        let cols = Len::<Col>::of(doc::col_widths(&tree, table).len());
        let Some(row) = self.mint_row(table, cols) else {
            return Err(Self::err_write(doc::WriteError::Refused(
                doc::RefusalCause::TreeRefusedRow,
            )));
        };
        let moved = match after_row {
            Some(after) => tree.mov_after(row, after),
            None => tree.mov_to(row, *table, 0),
        };
        moved.map_err(Self::err_write)?;
        Ok(row)
    }

    /// Remove a row, after dropping every region cornered in it
    /// (`PROSE-FEAT-049`). The last row takes the table with it
    /// (`PROSE-FEAT-293`).
    pub(super) fn delete_table_row(&mut self, row: &TreeID) -> ProseOutcome {
        let tree = doc::blocks(&self.doc);
        if doc::block_type_of(&tree, row) != Some(BlockType::TableRow) {
            return Self::err_no_block(row);
        }
        let Some(grid) = Self::table_of(&tree, row).and_then(|t| Grid::read(&tree, &t)) else {
            return Self::err_no_block(row);
        };
        let Some(index) = grid
            .rows
            .iter()
            .position(|r| r == row)
            .map(Pos::<Row>::from_usize)
        else {
            return Self::err_no_block(row);
        };
        let doomed = if grid.rows.len() == 1 {
            grid.table
        } else {
            *row
        };
        if let Err(e) = self.drop_regions_cornered_in(&grid, |at| at.row == index) {
            return Self::err_write(e);
        }
        if let Err(e) = doc::hide_block(&self.doc, &tree, &doomed) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// A cell in every row at `at_col`, and one width entry beside them, in
    /// the same operation (`PROSE-FEAT-231`).
    pub(super) fn insert_table_col(
        &mut self,
        table: &TreeID,
        at_col: Pos<Col>,
        width: Option<PrintLength<Pt>>,
    ) -> ProseOutcome {
        let tree = doc::blocks(&self.doc);
        let Some(grid) = Grid::read(&tree, table) else {
            return Self::err_no_block(table);
        };
        let width = width.unwrap_or(doc::DEFAULT_COLUMN_WIDTH);
        if !usable(width, Floor::AboveZero) {
            return Self::err_table(TableValue::Width(width));
        }
        let Some(widths) = doc::col_widths_read(&tree, table) else {
            return Self::err_write(doc::WriteError::Refused(doc::RefusalCause::NoWidthList));
        };
        let at = at_col.to_usize();
        if at > widths.len() {
            return ProseOutcome::refused(ProseRefusal::OutsideTheGrid);
        }
        for row in &grid.rows {
            let Some(cell) = self.mint_cell(row) else {
                return Self::err_write(doc::WriteError::Refused(
                    doc::RefusalCause::TreeRefusedCell,
                ));
            };
            // A row a concurrent edit left short takes the cell at its end.
            let index = at.min(doc::children_of(&tree, Some(*row)).len().saturating_sub(1));
            if let Err(e) = tree.mov_to(cell, *row, index) {
                return Self::err_write(e);
            }
        }
        if let Err(e) = widths.insert(at, f64::from(width.get())) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Remove the cell at `col_index` in every row and the matching width
    /// entry (`PROSE-FEAT-235`). The last column takes the table with it
    /// (`PROSE-FEAT-045`).
    pub(super) fn delete_table_col(&mut self, table: &TreeID, col: Pos<Col>) -> ProseOutcome {
        let tree = doc::blocks(&self.doc);
        let Some(grid) = Grid::read(&tree, table) else {
            return Self::err_no_block(table);
        };
        let Some(widths) = doc::col_widths_read(&tree, table) else {
            return Self::err_write(doc::WriteError::Refused(doc::RefusalCause::NoWidthList));
        };
        if col.to_usize() >= widths.len() {
            return ProseOutcome::refused(ProseRefusal::OutsideTheGrid);
        }
        if widths.len() == 1 {
            if let Err(e) = doc::hide_block(&self.doc, &tree, table) {
                return Self::err_write(e);
            }
            return self.commit_with(Vec::new());
        }
        if let Err(e) = self.drop_regions_cornered_in(&grid, |at| at.col == col) {
            return Self::err_write(e);
        }
        for row in (0..grid.rows.len()).map(Pos::<Row>::from_usize) {
            if let Some(cell) = grid.cell(CellPos::new(row, col))
                && let Err(e) = doc::hide_block(&self.doc, &tree, &cell)
            {
                return Self::err_write(e);
            }
        }
        if let Err(e) = widths.delete(col.to_usize(), 1) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Rewrite one width entry, and never the count (`PROSE-FEAT-239`).
    pub(super) fn resize_table_col(
        &mut self,
        table: &TreeID,
        col: Pos<Col>,
        width: PrintLength<Pt>,
    ) -> ProseOutcome {
        let tree = doc::blocks(&self.doc);
        if Grid::read(&tree, table).is_none() {
            return Self::err_no_block(table);
        }
        if !usable(width, Floor::AboveZero) {
            return Self::err_table(TableValue::Width(width));
        }
        let Some(widths) = doc::col_widths_read(&tree, table) else {
            return Self::err_write(doc::WriteError::Refused(doc::RefusalCause::NoWidthList));
        };
        if col.to_usize() >= widths.len() {
            return ProseOutcome::refused(ProseRefusal::OutsideTheGrid);
        }
        if let Err(e) = widths.set(col.to_usize(), f64::from(width.get())) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Merge the rectangle between two grid positions into one region.
    ///
    /// The positions are resolved to two block ids before anything is written
    /// (`PROSE-FEAT-241`). A shape that is not a solid rectangle is refused
    /// (`PROSE-FEAT-047`), and so is a covered cell that holds text
    /// (`PROSE-FEAT-046`). Every region the rectangle meets is removed, then
    /// one entry is written (`PROSE-FEAT-242`, `PROSE-FEAT-243`).
    pub(super) fn merge_table_cells(
        &mut self,
        table: &TreeID,
        start: CellPos,
        end: CellPos,
    ) -> ProseOutcome {
        let tree = doc::blocks(&self.doc);
        let Some(grid) = Grid::read(&tree, table) else {
            return Self::err_no_block(table);
        };
        let rect = CellRect::spanning(start, end);
        let cols = Len::<Col>::of(doc::col_widths(&tree, table).len());
        if rect.bottom_right.row >= grid.row_count().as_end()
            || rect.bottom_right.col >= cols.as_end()
        {
            return ProseOutcome::refused(ProseRefusal::OutsideTheGrid);
        }
        if rect.is_single_cell() {
            // One cell is already one cell (`PROSE-FEAT-244`).
            return ProseOutcome::nothing();
        }
        let mut covered = Vec::new();
        for position in rect.cells() {
            let Some(cell) = grid.cell(position) else {
                return ProseOutcome::refused(ProseRefusal::MergeNotRectangular);
            };
            covered.push(cell);
        }
        let (Some(anchor), Some(extent)) = (grid.cell(rect.top_left), grid.cell(rect.bottom_right))
        else {
            return ProseOutcome::refused(ProseRefusal::MergeNotRectangular);
        };
        if covered
            .iter()
            .filter(|cell| **cell != anchor)
            .any(|cell| holds_text(&self.doc, &tree, cell))
        {
            return ProseOutcome::refused(ProseRefusal::MergeOverText);
        }
        let stamp = next_stamp(&self.doc);
        let (standing, _) = surviving_regions(&grid, &doc::regions(&tree, table));
        for (region, other) in standing {
            if other.overlaps(rect)
                && let Err(e) = self.drop_region(table, &region.anchor)
            {
                return Self::err_write(e);
            }
        }
        if let Err(e) = self.write_region(table, &anchor, &extent, stamp) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Write one region record: its anchor, its extent and its stamp
    /// (`PROSE-FEAT-243`). The caller has checked the rectangle.
    pub(super) fn write_region(
        &self,
        table: &TreeID,
        anchor: &TreeID,
        extent: &TreeID,
        stamp: ambre_core::LamportStamp,
    ) -> Result<(), doc::WriteError> {
        let Some(map) = self
            .table_attrs(table)
            .and_then(|attrs| doc::map_at(&attrs, doc::AttrKey::Merged))
        else {
            return Err(doc::WriteError::Refused(
                doc::RefusalCause::RegionMapRefused,
            ));
        };
        let record = LoroValue::Map(
            [
                (
                    doc::RegionKey::Extent.as_str().to_owned(),
                    LoroValue::from(extent.to_string()),
                ),
                (
                    doc::RegionKey::Stamp.as_str().to_owned(),
                    LoroValue::I64(stamp.to_i64_saturating()),
                ),
            ]
            .into_iter()
            .collect::<std::collections::HashMap<_, _>>()
            .into(),
        );
        map.insert(&anchor.to_string(), record)
            .map_err(doc::WriteError::from)
    }

    /// Remove the region `cell` anchors, or the one covering it
    /// (`PROSE-FEAT-245`). A cell in no region writes nothing
    /// (`PROSE-FEAT-247`).
    pub(super) fn unmerge_table_cell(&mut self, cell: &TreeID) -> ProseOutcome {
        let tree = doc::blocks(&self.doc);
        if doc::block_type_of(&tree, cell) != Some(BlockType::TableCell) {
            return Self::err_no_block(cell);
        }
        let Some(grid) = Self::table_of(&tree, cell).and_then(|t| Grid::read(&tree, &t)) else {
            return Self::err_no_block(cell);
        };
        let Some(position) = grid.position_of(cell) else {
            return Self::err_no_block(cell);
        };
        let (standing, _) = surviving_regions(&grid, &doc::regions(&tree, &grid.table));
        let Some((region, _)) = standing.iter().find(|(_, rect)| rect.contains(position)) else {
            return ProseOutcome::nothing();
        };
        if let Err(e) = self.drop_region(&grid.table, &region.anchor) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Write the cell properties the command named on that cell alone
    /// (`PROSE-FEAT-248`).
    pub(super) fn set_cell_style(
        &mut self,
        cell: &TreeID,
        bg: Option<Rgb>,
        valign: Option<VAlign>,
        border: Option<CellBorder>,
        padding: Option<PrintLength<Pt>>,
    ) -> ProseOutcome {
        let tree = doc::blocks(&self.doc);
        if doc::block_type_of(&tree, cell) != Some(BlockType::TableCell) {
            return Self::err_no_block(cell);
        }
        let mut writes: Vec<(doc::AttrKey, LoroValue)> = Vec::new();
        if let Some(bg) = bg {
            writes.push((doc::AttrKey::CellBg, bg.to_string().into()));
        }
        if let Some(valign) = valign {
            writes.push((doc::AttrKey::VAlign, i64::from(valign.code()).into()));
        }
        if let Some(border) = border {
            let width = border.width;
            if !usable(width, Floor::ZeroAllowed) {
                return Self::err_table(TableValue::Border(width));
            }
            for key in [
                doc::AttrKey::EdgeTop,
                doc::AttrKey::EdgeBottom,
                doc::AttrKey::EdgeLeft,
                doc::AttrKey::EdgeRight,
            ] {
                writes.push((key, f64::from(width.get()).into()));
            }
            writes.push((doc::AttrKey::EdgeColor, border.color.to_string().into()));
        }
        if let Some(padding) = padding {
            if !usable(padding, Floor::ZeroAllowed) {
                return Self::err_table(TableValue::Padding(padding));
            }
            writes.push((doc::AttrKey::Padding, f64::from(padding.get()).into()));
        }
        if writes.is_empty() {
            return ProseOutcome::nothing();
        }
        let Some(attrs) = doc::node_of(&tree, cell).and_then(|n| doc::attrs_at(&n)) else {
            return Self::err_write(doc::WriteError::Refused(doc::RefusalCause::AttrMapRefused));
        };
        for (key, value) in writes {
            if let Err(e) = attrs.insert(key, value) {
                return Self::err_write(e);
            }
        }
        self.commit_with(Vec::new())
    }

    /// Step to the next or the previous stop in reading order.
    ///
    /// A region is one stop, on its anchor (`PROSE-FEAT-250`). Stepping writes
    /// nothing (`PROSE-FEAT-051`), except past the last cell, where a row is
    /// appended and the caret lands in its first cell (`PROSE-FEAT-251`).
    pub(super) fn step_table_cell(
        &mut self,
        cell: &TreeID,
        direction: StepDirection,
    ) -> ProseOutcome {
        let tree = doc::blocks(&self.doc);
        let Some(table) = Self::table_of(&tree, cell) else {
            return Self::err_no_block(cell);
        };
        let Some(grid) = Grid::read(&tree, &table) else {
            return Self::err_no_block(cell);
        };
        let Some(position) = grid.position_of(cell) else {
            return Self::err_no_block(cell);
        };
        let (standing, _) = surviving_regions(&grid, &doc::regions(&tree, &table));
        let stop_of = |position: CellPos, cell: TreeID| match standing
            .iter()
            .find(|(_, rect)| rect.contains(position))
        {
            Some((region, _)) => region.anchor,
            None => cell,
        };
        let mut stops: Vec<TreeID> = Vec::new();
        for (position, cell) in grid.reading_order() {
            let stop = stop_of(position, cell);
            if !stops.contains(&stop) {
                stops.push(stop);
            }
        }
        let here = stop_of(position, *cell);
        let Some(index) = stops.iter().position(|stop| *stop == here) else {
            return Self::err_no_block(cell);
        };
        let next = match direction {
            StepDirection::Backward => stops.get(index.saturating_sub(1)).copied(),
            StepDirection::Forward => stops.get(index + 1).copied(),
        };
        if let Some(next) = next {
            return ProseOutcome::display_only(vec![Self::entered(&tree, next)]);
        }
        let last_row = grid.rows.last().copied();
        let row = match self.add_row(&table, last_row) {
            Ok(row) => row,
            Err(refused) => return refused,
        };
        let tree = doc::blocks(&self.doc);
        let Some(first) = doc::children_of(&tree, Some(row)).first().copied() else {
            return Self::err_write(doc::WriteError::Refused(
                doc::RefusalCause::AppendedRowEmpty,
            ));
        };
        let entered = Self::entered(&tree, first);
        self.commit_with(vec![entered])
    }

    /// The event that puts the caret at the start of a cell.
    fn entered(tree: &LoroTree, cell: TreeID) -> ProseEvent {
        let block = first_text_block(tree, &cell).unwrap_or(cell);
        ProseEvent::CellEntered {
            cell: block_id(cell),
            block: block_id(block),
        }
    }

    /// Settle every table after a remote change.
    ///
    /// Each region whose corners no longer resolve is dropped, and of two
    /// regions covering one cell the later stands (`PROSE-FEAT-253`,
    /// `PROSE-FEAT-254`). A covered cell that still holds text is reported and
    /// kept (`PROSE-FEAT-255`). The pass writes region records alone, and the
    /// change that arrived is applied whatever it finds (`PROSE-FEAT-256`).
    pub(super) fn validate_tables(&mut self) -> Vec<ProseEvent> {
        let tree = doc::blocks(&self.doc);
        let mut events = Vec::new();
        for table in doc::roots(&tree) {
            let Some(grid) = Grid::read(&tree, &table) else {
                continue;
            };
            let (standing, dropped) = surviving_regions(&grid, &doc::regions(&tree, &table));
            for region in dropped {
                if let Err(e) = self.drop_region(&table, &region.anchor) {
                    tracing::warn!("Prose: a stale region could not be dropped: {e}");
                }
            }
            for (region, rect) in standing {
                for position in rect.cells() {
                    let Some(cell) = grid.cell(position) else {
                        continue;
                    };
                    if cell != region.anchor && holds_text(&self.doc, &tree, &cell) {
                        events.push(ProseEvent::MergeConflictDetected {
                            cell_id: block_id(cell),
                        });
                    }
                }
            }
        }
        events
    }

    /// The refusal of a dimension, a width or a colour the format cannot hold.
    fn err_table(what: TableValue) -> ProseOutcome {
        ProseOutcome::refused(ProseRefusal::BadTableValue(what))
    }
}

/// The unit tests of the `tables` module.
#[cfg(test)]
#[path = "tables_tests.rs"]
pub(crate) mod tests;
