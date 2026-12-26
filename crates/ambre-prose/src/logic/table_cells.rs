//! The merged regions, the look and the steps of the cells of a table
//! (`features/ambre-spec-prose-tables.md`). The grid they read lives in
//! `tables`.

use ambre_core::index::Len;
use ambre_core::{PrintLength, StoredAsI64};
use ambre_core::{Pt, Rgb, StepDirection};
use loro::{LoroTree, LoroValue, TreeID};

use crate::logic::document::{self, AttrKey, RefusalCause, WriteError};
use crate::logic::outcome::{ProseOutcome, block_id, tree_id};
use crate::message::{
    BlockId, BlockSeat, BlockType, CellBorder, MergeMode, ProseEvent, ProseRefusal, TableValue,
    VAlign,
};
use ambre_bus::app::grid::{CellPos, CellRect, Col};

use super::ProseState;
use ambre_core::crdt::CrdtName as _;

use super::tables::*;

impl ProseState {
    /// Merge the rectangle between two grid positions: into one region, or
    /// one region per row or per column (`PROSE-FEAT-408`, `PROSE-FEAT-409`).
    ///
    /// The positions are resolved to block ids before anything is written
    /// (`PROSE-FEAT-241`). A shape that is not a solid rectangle is refused
    /// (`PROSE-FEAT-047`). Every region the rectangle meets is removed, then
    /// one entry is written per region (`PROSE-FEAT-242`, `PROSE-FEAT-243`).
    /// The text of each covered cell moves into its anchor (`PROSE-FEAT-046`,
    /// `PROSE-FEAT-410`). The whole gesture is one commit.
    pub(super) fn merge_table_cells(
        &mut self,
        table: &TreeID,
        start: CellPos,
        end: CellPos,
        mode: MergeMode,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let Some(grid) = Grid::read(&tree, table) else {
            return Self::err_no_block(table);
        };
        let rect = CellRect::spanning(start, end);
        let cols = Len::<Col>::of(document::col_widths(&tree, table).len());
        if rect.bottom_right.row >= grid.row_count().as_end()
            || rect.bottom_right.col >= cols.as_end()
        {
            return ProseOutcome::refused(ProseRefusal::OutsideTheGrid);
        }
        // One cell is already one cell (`PROSE-FEAT-244`).
        let parts: Vec<CellRect> = merge_parts(rect, mode)
            .into_iter()
            .filter(|part| !part.is_single_cell())
            .collect();
        if parts.is_empty() {
            return ProseOutcome::nothing();
        }
        let mut planned = Vec::with_capacity(parts.len());
        for part in parts {
            let mut covered = Vec::new();
            for position in part.cells() {
                let Some(cell) = grid.cell(position) else {
                    return ProseOutcome::refused(ProseRefusal::MergeNotRectangular);
                };
                covered.push(cell);
            }
            let (Some(anchor), Some(extent)) =
                (grid.cell(part.top_left), grid.cell(part.bottom_right))
            else {
                return ProseOutcome::refused(ProseRefusal::MergeNotRectangular);
            };
            planned.push((part, anchor, extent, covered));
        }
        let stamp = next_stamp(&self.doc);
        let (standing, _) = surviving_regions(&grid, &document::regions(&tree, table));
        for (region, other) in standing {
            if other.overlaps(rect)
                && let Err(e) = self.drop_region(table, &region.anchor)
            {
                return Self::err_write(e);
            }
        }
        for (_, anchor, extent, covered) in planned {
            if let Err(e) = self.gather_into(&tree, &anchor, &covered) {
                return Self::err_write(e);
            }
            if let Err(e) = self.write_region(table, &anchor, &extent, stamp) {
                return Self::err_write(e);
            }
        }
        self.commit_with(Vec::new())
    }

    /// Move the blocks of each covered cell that holds text to the end of
    /// `anchor`, in reading order. That cell keeps one empty paragraph
    /// (`PROSE-FEAT-046`). The caller commits.
    fn gather_into(
        &self,
        tree: &LoroTree,
        anchor: &TreeID,
        covered: &[TreeID],
    ) -> Result<(), WriteError> {
        for cell in covered.iter().filter(|cell| *cell != anchor) {
            if !holds_text(&self.doc, tree, cell) {
                continue;
            }
            for block in document::children_of(tree, Some(*cell)) {
                let at = document::children_of(tree, Some(*anchor)).len();
                tree.mov_to(block, *anchor, at)?;
            }
            if document::create_block(&self.doc, Some(*cell), BlockType::Paragraph).is_none() {
                return Err(WriteError::Refused(RefusalCause::TreeRefusedBlock));
            }
        }
        Ok(())
    }

    /// Write one region record: its anchor, its extent and its stamp
    /// (`PROSE-FEAT-243`). The caller has checked the rectangle.
    pub(super) fn write_region(
        &self,
        table: &TreeID,
        anchor: &TreeID,
        extent: &TreeID,
        stamp: ambre_core::LamportStamp,
    ) -> Result<(), WriteError> {
        let Some(map) = self
            .table_attrs(table)
            .and_then(|attrs| document::map_at(&attrs, AttrKey::Merged))
        else {
            return Err(WriteError::Refused(RefusalCause::RegionMapRefused));
        };
        let record = LoroValue::Map(
            [
                (
                    document::RegionKey::Extent.as_str().to_owned(),
                    LoroValue::from(extent.to_string()),
                ),
                (
                    document::RegionKey::Stamp.as_str().to_owned(),
                    LoroValue::I64(stamp.to_i64_saturating()),
                ),
            ]
            .into_iter()
            .collect::<std::collections::HashMap<_, _>>()
            .into(),
        );
        map.insert(&anchor.to_string(), record)
            .map_err(WriteError::from)
    }

    /// Remove the region `cell` anchors, or the one covering it
    /// (`PROSE-FEAT-245`). A cell in no region writes nothing
    /// (`PROSE-FEAT-247`).
    pub(super) fn unmerge_table_cell(&mut self, cell: &TreeID) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        if document::block_type_of(&tree, cell) != Some(BlockType::TableCell) {
            return Self::err_no_block(cell);
        }
        let Some(grid) = Self::table_of(&tree, cell).and_then(|t| Grid::read(&tree, &t)) else {
            return Self::err_no_block(cell);
        };
        let Some(position) = grid.position_of(cell) else {
            return Self::err_no_block(cell);
        };
        let (standing, _) = surviving_regions(&grid, &document::regions(&tree, &grid.table));
        let Some((region, rect)) = standing.iter().find(|(_, rect)| rect.contains(position)) else {
            return ProseOutcome::nothing();
        };
        if let Err(e) = self.drop_region(&grid.table, &region.anchor) {
            return Self::err_write(e);
        }
        // The text shows again, so a later merge over it is news.
        self.masked.retain(|cell| {
            let hidden = grid.position_of(cell).is_some_and(|at| rect.contains(at));
            !hidden
        });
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
        let tree = document::blocks(&self.doc);
        if document::block_type_of(&tree, cell) != Some(BlockType::TableCell) {
            return Self::err_no_block(cell);
        }
        let mut writes: Vec<(AttrKey, LoroValue)> = Vec::new();
        if let Some(bg) = bg {
            writes.push((AttrKey::CellBg, bg.to_string().into()));
        }
        if let Some(valign) = valign {
            writes.push((AttrKey::VAlign, i64::from(valign.code()).into()));
        }
        if let Some(border) = border {
            let width = border.width;
            if !usable(width, Floor::ZeroAllowed) {
                return Self::err_table(TableValue::Border(width));
            }
            for key in [
                AttrKey::EdgeTop,
                AttrKey::EdgeBottom,
                AttrKey::EdgeLeft,
                AttrKey::EdgeRight,
            ] {
                writes.push((key, f64::from(width.get()).into()));
            }
            writes.push((AttrKey::EdgeColor, border.color.to_string().into()));
        }
        if let Some(padding) = padding {
            if !usable(padding, Floor::ZeroAllowed) {
                return Self::err_table(TableValue::Padding(padding));
            }
            writes.push((AttrKey::Padding, f64::from(padding.get()).into()));
        }
        if writes.is_empty() {
            return ProseOutcome::nothing();
        }
        let Some(attrs) = document::node_of(&tree, cell).and_then(|n| document::attrs_at(&n))
        else {
            return Self::err_write(WriteError::Refused(RefusalCause::AttrMapRefused));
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
        let tree = document::blocks(&self.doc);
        let Some(table) = Self::table_of(&tree, cell) else {
            return Self::err_no_block(cell);
        };
        let Some(grid) = Grid::read(&tree, &table) else {
            return Self::err_no_block(cell);
        };
        let Some(position) = grid.position_of(cell) else {
            return Self::err_no_block(cell);
        };
        let (standing, _) = surviving_regions(&grid, &document::regions(&tree, &table));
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
        // The step passes while suggesting, but a row changes the structure
        // (`PROSE-FEAT-300`).
        if self.is_suggesting() {
            return ProseOutcome::refused(ProseRefusal::NotWhileSuggesting);
        }
        let last_row = grid.rows.last().copied();
        let row = match self.add_row(&table, last_row) {
            Ok(row) => row,
            Err(refused) => return refused,
        };
        let tree = document::blocks(&self.doc);
        let Some(first) = document::children_of(&tree, Some(row)).first().copied() else {
            return Self::err_write(WriteError::Refused(RefusalCause::AppendedRowEmpty));
        };
        let entered = Self::entered(&tree, first);
        self.commit_with(vec![entered])
    }

    /// The kind of a block and the cell that holds it, for a key that asks
    /// (`PROSE-UI-503`).
    pub(super) fn seat_of(&self, block: &BlockId) -> BlockSeat {
        let tree = document::blocks(&self.doc);
        BlockSeat {
            kind: self.block_type_of(block),
            cell: Self::nearest(&tree, &tree_id(*block), BlockType::TableCell).map(block_id),
        }
    }

    /// The event that puts the caret at the start of a cell.
    pub(super) fn entered(tree: &LoroTree, cell: TreeID) -> ProseEvent {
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
    /// kept (`PROSE-FEAT-255`), once and not on each change after it
    /// (`PROSE-FEAT-493`). The pass writes region records alone, and the
    /// change that arrived is applied whatever it finds (`PROSE-FEAT-256`).
    pub(super) fn validate_tables(&mut self) -> Vec<ProseEvent> {
        let tree = document::blocks(&self.doc);
        let mut masked = Vec::new();
        for table in document::roots(&tree) {
            let Some(grid) = Grid::read(&tree, &table) else {
                continue;
            };
            let (standing, dropped) = surviving_regions(&grid, &document::regions(&tree, &table));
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
                        masked.push(cell);
                    }
                }
            }
        }
        let known = std::mem::replace(&mut self.masked, masked);
        let fresh = self.masked.iter().filter(|cell| !known.contains(*cell));
        fresh
            .map(|cell| ProseEvent::MergeConflictDetected {
                cell_id: block_id(*cell),
            })
            .collect()
    }

    /// The refusal of a dimension, a width or a colour the format cannot hold.
    pub(super) fn err_table(what: TableValue) -> ProseOutcome {
        ProseOutcome::refused(ProseRefusal::BadTableValue(what))
    }
}

/// The regions a merge of `rect` writes in `mode`, before the single cells
/// are dropped.
fn merge_parts(rect: CellRect, mode: MergeMode) -> Vec<CellRect> {
    let (first, last) = (rect.top_left, rect.bottom_right);
    match mode {
        MergeMode::All => vec![rect],
        MergeMode::Across => rect
            .rows()
            .into_iter()
            .map(|row| {
                CellRect::spanning(CellPos::new(row, first.col), CellPos::new(row, last.col))
            })
            .collect(),
        MergeMode::Down => rect
            .cols()
            .into_iter()
            .map(|col| {
                CellRect::spanning(CellPos::new(first.row, col), CellPos::new(last.row, col))
            })
            .collect(),
    }
}
