//! What the page sends for each edit a test, a bench or a fixture makes on one
//! block, one line of a table or one cell.
//!
//! The page acts on a selection, and a test names one block. Each function
//! here turns the block into the selection that covers it.

use ambre_bus::app::grid::{CellPos, Col, Row};
use ambre_core::index::{Pos, Span};
use ambre_core::{AltText, ContentHash, Validated};
#[cfg(test)]
use ambre_core::{PrintLength, Pt};
#[cfg(test)]
use loro::TreeID;

use super::ProseState;
use super::marks::BAR_KEYS;
use super::outcome::{ProseOutcome, block_id, tree_id};
use super::table_selection::CellSelection;
use super::tables::Grid;
use crate::logic::document::{self, mark::MarkRoot, picture};
use crate::message::mark::MarkValue;
use crate::message::{
    BlockId, CellFormat, DisplaySize, DocChar, LineAxis, LineSide, MarkAction, MarkKey,
    ProseCommand, ProseRefusal,
};

/// Mark `range` of `block`. A key of the format bar takes no value.
#[must_use]
pub fn mark(
    block: BlockId,
    range: Span<DocChar>,
    key: MarkKey,
    value: Option<MarkValue>,
) -> ProseCommand {
    let (anchor, focus) = ((block, range.start), (block, range.end));
    if value.is_none() && on_the_bar(&key) {
        return ProseCommand::FormatSelection {
            anchor,
            focus,
            key,
            action: MarkAction::Apply,
        };
    }
    ProseCommand::MarkSelection {
        anchor,
        focus,
        key,
        value,
    }
}

/// Take the mark `key` off `range` of `block`.
#[must_use]
pub fn unmark(block: BlockId, range: Span<DocChar>, key: MarkKey) -> ProseCommand {
    let (anchor, focus) = ((block, range.start), (block, range.end));
    if on_the_bar(&key) {
        return ProseCommand::FormatSelection {
            anchor,
            focus,
            key,
            action: MarkAction::Remove,
        };
    }
    ProseCommand::MarkSelection {
        anchor,
        focus,
        key,
        value: None,
    }
}

fn on_the_bar(key: &MarkKey) -> bool {
    MarkRoot::exactly(key).is_some_and(|root| BAR_KEYS.contains(&root))
}

impl ProseState {
    /// Add one row under `after`, or above the first with `None`.
    pub fn add_table_row(&mut self, table: BlockId, after: Option<BlockId>) -> ProseOutcome {
        let row = after.map_or(Pos::ZERO, |row| self.row_index(row));
        let at = self.cell_of_row(table, row);
        self.handle_command(ProseCommand::InsertTableLines {
            table_id: table,
            start: at,
            end: at,
            side: match after {
                Some(_) => LineSide::Below,
                None => LineSide::Above,
            },
        })
    }

    /// Delete one row.
    pub fn remove_table_row(&mut self, row: BlockId) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let table = Self::table_of(&tree, &tree_id(row)).map_or(row, block_id);
        let at = self.cell_of_row(table, self.row_index(row));
        self.handle_command(ProseCommand::DeleteTableLines {
            table_id: table,
            start: at,
            end: at,
            axis: LineAxis::Rows,
        })
    }

    /// Add one column at the index `at`. A column inside the table is added at
    /// the right of the one before it.
    pub fn add_table_col(&mut self, table: BlockId, at: Pos<Col>) -> ProseOutcome {
        let (col, side) = match at.to_usize().checked_sub(1) {
            Some(before) => (Pos::<Col>::from_usize(before), LineSide::Right),
            None => (Pos::ZERO, LineSide::Left),
        };
        let cell = self.cell_of_col(table, col);
        self.handle_command(ProseCommand::InsertTableLines {
            table_id: table,
            start: cell,
            end: cell,
            side,
        })
    }

    /// Delete the column at the index `at`.
    pub fn remove_table_col(&mut self, table: BlockId, at: Pos<Col>) -> ProseOutcome {
        let cell = self.cell_of_col(table, at);
        self.handle_command(ProseCommand::DeleteTableLines {
            table_id: table,
            start: cell,
            end: cell,
            axis: LineAxis::Cols,
        })
    }

    /// Write one format on `cell` alone.
    pub fn format_cell(&mut self, cell: BlockId, format: CellFormat) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let id = tree_id(cell);
        let place = Self::table_of(&tree, &id)
            .and_then(|table| Some((table, Grid::read(&tree, &table)?.position_of(&id)?)));
        let Some((table, at)) = place else {
            return Self::err_no_block(&id);
        };
        self.handle_command(ProseCommand::FormatTableCells {
            table_id: block_id(table),
            start: at,
            end: at,
            format,
        })
    }

    /// Write a picture block, as the engine does once the media flow answered
    /// the address of a file.
    pub fn insert_picture(
        &mut self,
        parent: Option<BlockId>,
        after: Option<BlockId>,
        address: &Validated<ContentHash>,
        alt: &Validated<AltText>,
        size: DisplaySize,
    ) -> ProseOutcome {
        let Ok(size) = picture::clamp_display(size) else {
            return ProseOutcome::refused(ProseRefusal::PictureWithoutArea);
        };
        match self.write_image(parent.map(tree_id), after.map(tree_id), address, alt, size) {
            Ok(_) => self.commit_with(Vec::new()),
            Err(refused) => refused,
        }
    }

    /// The four edges and the colour of a cell, as a build older than the pen
    /// wrote them.
    #[cfg(test)]
    pub(crate) fn write_old_border(
        &mut self,
        cell: &TreeID,
        width: PrintLength<Pt>,
        colour: ambre_core::Rgb,
    ) -> ProseOutcome {
        use document::AttrKey;
        let tree = document::blocks(&self.doc);
        let attrs = document::node_of(&tree, cell)
            .and_then(|node| document::attrs_at(&node))
            .expect("the cell takes attributes");
        for edge in [
            AttrKey::EdgeTop,
            AttrKey::EdgeBottom,
            AttrKey::EdgeLeft,
            AttrKey::EdgeRight,
        ] {
            attrs
                .insert(edge, f64::from(width.get()))
                .expect("the edge is written");
        }
        attrs
            .insert(AttrKey::EdgeColor, colour.to_string())
            .expect("the colour is written");
        self.commit_with(Vec::new())
    }

    fn row_index(&self, row: BlockId) -> Pos<Row> {
        let tree = document::blocks(&self.doc);
        let id = tree_id(row);
        Self::table_of(&tree, &id)
            .and_then(|table| Grid::read(&tree, &table))
            .and_then(|grid| grid.rows.iter().position(|r| *r == id))
            .map_or(Pos::ZERO, Pos::<Row>::from_usize)
    }

    /// A cell of `row` whose selection spans that row alone, or its first cell
    /// when a region covers each of them.
    fn cell_of_row(&self, table: BlockId, row: Pos<Row>) -> CellPos {
        let cols = document::col_widths(&document::blocks(&self.doc), &tree_id(table)).len();
        let cells = (0..cols).map(|col| CellPos::new(row, Pos::<Col>::from_usize(col)));
        self.first_alone(table, cells, LineAxis::Rows)
            .unwrap_or(CellPos::new(row, Pos::ZERO))
    }

    /// A cell of `col` whose selection spans that column alone, or its first
    /// cell when a region covers each of them.
    fn cell_of_col(&self, table: BlockId, col: Pos<Col>) -> CellPos {
        let rows = Grid::read(&document::blocks(&self.doc), &tree_id(table))
            .map_or(0, |grid| grid.rows.len());
        let cells = (0..rows).map(|row| CellPos::new(Pos::<Row>::from_usize(row), col));
        self.first_alone(table, cells, LineAxis::Cols)
            .unwrap_or(CellPos::new(Pos::ZERO, col))
    }

    /// The first of `cells` whose selection spans one line of `axis`.
    fn first_alone(
        &self,
        table: BlockId,
        mut cells: impl Iterator<Item = CellPos>,
        axis: LineAxis,
    ) -> Option<CellPos> {
        let tree = document::blocks(&self.doc);
        let id = tree_id(table);
        cells.find(|cell| {
            let Some(Ok(selection)) = CellSelection::read(&tree, &id, *cell, *cell) else {
                return false;
            };
            let (first, last) = (selection.rect.top_left, selection.rect.bottom_right);
            match axis {
                LineAxis::Rows => first.row == last.row,
                LineAxis::Cols => first.col == last.col,
            }
        })
    }
}
