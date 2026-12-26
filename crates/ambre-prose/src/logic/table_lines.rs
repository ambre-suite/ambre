//! The structure gestures over a selection of cells. They insert and delete
//! its lines, delete the table and clear its cells
//! (`features/ambre-spec-prose-table-configuration.md section 3`).

use ambre_bus::app::grid::{CellPos, Col};
use ambre_core::index::Pos;
use loro::{LoroTree, TreeID, TreeParentId};

use super::ProseState;
use super::table_selection::CellSelection;
use super::tables::{Grid, descendants};
use crate::logic::document::{self, RefusalCause, WriteError};
use crate::logic::outcome::{ProseOutcome, block_id};
use crate::message::{BlockType, DocChar, LineAxis, LineSide, ProseEvent};

impl ProseState {
    /// The selection between two cells, or the outcome that refuses it.
    fn selection_of(
        &self,
        table: &TreeID,
        start: CellPos,
        end: CellPos,
    ) -> Result<CellSelection, ProseOutcome> {
        let tree = document::blocks(&self.doc);
        match CellSelection::read(&tree, table, start, end) {
            None => Err(Self::err_no_block(table)),
            Some(Err(refusal)) => Err(ProseOutcome::refused(refusal)),
            Some(Ok(selection)) => Ok(selection),
        }
    }

    /// One row for each row the rectangle spans, above or below it
    /// (`PROSE-FEAT-412`). Or one column for each column it spans, left or
    /// right (`PROSE-FEAT-413`). All in one commit.
    pub(super) fn insert_table_lines(
        &mut self,
        table: &TreeID,
        start: CellPos,
        end: CellPos,
        side: LineSide,
    ) -> ProseOutcome {
        let selection = match self.selection_of(table, start, end) {
            Ok(selection) => selection,
            Err(refused) => return refused,
        };
        let rect = selection.rect;
        let (top, bottom) = (
            rect.top_left.row.to_usize(),
            rect.bottom_right.row.to_usize(),
        );
        let (left, right) = (
            rect.top_left.col.to_usize(),
            rect.bottom_right.col.to_usize(),
        );
        let written = match side {
            LineSide::Above | LineSide::Below => {
                let after = match side {
                    LineSide::Above => top.checked_sub(1),
                    _ => Some(bottom),
                }
                .and_then(|index| selection.grid.rows.get(index).copied());
                (top..=bottom).try_for_each(|_| self.add_row(table, after).map(|_| ()))
            }
            LineSide::Left | LineSide::Right => {
                let at = Pos::<Col>::from_usize(if side == LineSide::Left {
                    left
                } else {
                    right + 1
                });
                (left..=right).try_for_each(|_| self.add_col(table, at, None))
            }
        };
        match written {
            Ok(()) => self.commit_with(Vec::new()),
            Err(refused) => refused,
        }
    }

    /// Every row or every column the rectangle spans, in one commit
    /// (`PROSE-FEAT-414`, `PROSE-FEAT-415`). The last one takes the table.
    pub(super) fn delete_table_lines(
        &mut self,
        table: &TreeID,
        start: CellPos,
        end: CellPos,
        axis: LineAxis,
    ) -> ProseOutcome {
        let selection = match self.selection_of(table, start, end) {
            Ok(selection) => selection,
            Err(refused) => return refused,
        };
        let rect = selection.rect;
        let written = match axis {
            LineAxis::Rows => {
                let (top, bottom) = (
                    rect.top_left.row.to_usize(),
                    rect.bottom_right.row.to_usize(),
                );
                selection
                    .grid
                    .rows
                    .get(top..=bottom)
                    .unwrap_or_default()
                    .iter()
                    .try_for_each(|row| self.drop_row(row))
            }
            // From the right, so each index still names its column.
            LineAxis::Cols => (rect.top_left.col.to_usize()..=rect.bottom_right.col.to_usize())
                .rev()
                .try_for_each(|col| self.drop_col(table, Pos::<Col>::from_usize(col))),
        };
        if let Err(refused) = written {
            return refused;
        }
        let landing = self.landing_in_table(table, rect.top_left);
        self.commit_with(
            landing
                .map(|block| ProseEvent::CaretPlaced {
                    block: block_id(block),
                    offset: Pos::<DocChar>::ZERO,
                })
                .into_iter()
                .collect(),
        )
    }

    /// The first text of the cell that took the place `at`, or of the nearest
    /// one before it when the last lines went (`PROSE-FEAT-489`). `None` once
    /// the table went with its last line.
    fn landing_in_table(&self, table: &TreeID, at: CellPos) -> Option<TreeID> {
        let tree = document::blocks(&self.doc);
        let grid = Grid::read(&tree, table)?;
        let row = grid.rows.get(at.row.to_usize()).or(grid.rows.last())?;
        let cells = document::children_of(&tree, Some(*row));
        let cell = cells.get(at.col.to_usize()).or(cells.last())?;
        descendants(&tree, cell)
            .into_iter()
            .find(|id| document::block_type_of(&tree, id).is_some_and(|t| t.has_body()))
    }

    /// Remove the table and every block under it (`PROSE-FEAT-424`). The
    /// caret lands at the start of the block after it, else at the end of the
    /// block before it (`PROSE-FEAT-425`). No other block moves
    /// (`PROSE-FEAT-426`).
    pub(super) fn delete_table(&mut self, table: &TreeID) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        if document::block_type_of(&tree, table) != Some(BlockType::Table) {
            return Self::err_no_block(table);
        }
        let landing = self.landing_beside(&tree, table);
        if let Err(e) = document::hide_block(&self.doc, &tree, table) {
            return Self::err_write(e);
        }
        let display = landing
            .map(|(block, offset)| ProseEvent::CaretPlaced {
                block: block_id(block),
                offset,
            })
            .into_iter()
            .collect();
        self.commit_with(display)
    }

    /// Where the caret lands once `block` is gone. It is the start of the
    /// first text block after it, else the end of the last one before it. The
    /// text of a note or a band stands beside nothing.
    fn landing_beside(&self, tree: &LoroTree, block: &TreeID) -> Option<(TreeID, Pos<DocChar>)> {
        let parent = match tree.parent(*block) {
            Some(TreeParentId::Node(parent)) => Some(parent),
            _ => None,
        };
        let mut siblings = document::children_of(tree, parent);
        siblings.retain(|id| !document::is_aside(tree, id));
        let at = siblings.iter().position(|sibling| sibling == block)?;
        let has_body =
            |id: &TreeID| document::block_type_of(tree, id).is_some_and(|t| t.has_body());
        let texts_of = |id: &TreeID| {
            std::iter::once(*id)
                .chain(descendants(tree, id))
                .filter(has_body)
                .collect::<Vec<_>>()
        };
        if let Some(after) = siblings
            .get(at + 1..)
            .unwrap_or_default()
            .iter()
            .find_map(|s| texts_of(s).first().copied())
        {
            return Some((after, Pos::<DocChar>::ZERO));
        }
        let before = siblings
            .get(..at)
            .unwrap_or_default()
            .iter()
            .rev()
            .find_map(|s| texts_of(s).last().copied())?;
        let length = self.body_of(&before).map_or(0, |text| text.len_unicode());
        Some((before, Pos::<DocChar>::from_usize(length)))
    }

    /// Leave one empty paragraph in each cell of the rectangle
    /// (`PROSE-FEAT-427`). The grid, the widths, the merges and the format
    /// of each cell stay (`PROSE-FEAT-428`).
    pub(super) fn clear_table_cells(
        &mut self,
        table: &TreeID,
        start: CellPos,
        end: CellPos,
    ) -> ProseOutcome {
        let selection = match self.selection_of(table, start, end) {
            Ok(selection) => selection,
            Err(refused) => return refused,
        };
        let tree = document::blocks(&self.doc);
        for position in selection.rect.cells() {
            let Some(cell) = selection.grid.cell(position) else {
                continue;
            };
            for block in document::children_of(&tree, Some(cell)) {
                if let Err(e) = document::hide_block(&self.doc, &tree, &block) {
                    return Self::err_write(e);
                }
            }
            if document::create_block(&self.doc, Some(cell), BlockType::Paragraph).is_none() {
                return Self::err_write(WriteError::Refused(RefusalCause::TreeRefusedBlock));
            }
        }
        // The paragraph the caret stood in is gone: the caret goes to the
        // first cell emptied, where the author types next (`PROSE-UI-178`).
        let first = selection
            .rect
            .cells()
            .find_map(|at| selection.grid.cell(at));
        let entered = first.map(|cell| Self::entered(&tree, cell));
        self.commit_with(entered.into_iter().collect())
    }
}

#[cfg(test)]
#[path = "table_lines_tests.rs"]
mod tests;
