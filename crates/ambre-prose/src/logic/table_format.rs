//! The formats and the sizes of a selection of cells
//! (`features/ambre-spec-prose-table-configuration.md section 3`).

use ambre_bus::app::grid::{CellPos, Col, Row};
use ambre_core::index::Pos;
use ambre_core::{Mm, PrintLength, Pt};
use loro::{LoroValue, TreeID};

use super::ProseState;
use super::table_selection::CellSelection;
use super::tables::{Floor, Grid, usable};
use crate::logic::document::{self, AttrKey, RefusalCause, WriteError};
use crate::logic::outcome::ProseOutcome;
use crate::message::{CellFormat, ColSize, ParagraphStyle, ProseRefusal, TableValue};

/// The narrowest a column may be: one character at 11 pt and the default
/// padding on both sides (`PROSE-FEAT-406`).
pub(crate) const NARROWEST_COLUMN: PrintLength<Pt> = PrintLength::<Mm>::new(5.0).in_unit::<Pt>();

impl ProseState {
    /// Write one format of the cell section over the rectangle between two
    /// cells, in one commit (`PROSE-FEAT-397`). A cell format goes on each
    /// cell no region covers (`PROSE-FEAT-395`). An alignment goes on each
    /// paragraph of those cells (`PROSE-FEAT-396`). No cell outside the
    /// rectangle is written (`PROSE-FEAT-398`).
    pub(super) fn format_table_cells(
        &mut self,
        table: &TreeID,
        start: CellPos,
        end: CellPos,
        format: CellFormat,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let selection = match CellSelection::read(&tree, table, start, end) {
            None => return Self::err_no_block(table),
            Some(Err(refusal)) => return ProseOutcome::refused(refusal),
            Some(Ok(selection)) => selection,
        };
        let write = match format {
            CellFormat::Fill(fill) => Some((
                AttrKey::CellBg,
                fill.map_or(LoroValue::Null, |fill| fill.to_string().into()),
            )),
            CellFormat::VAlign(valign) => Some((AttrKey::VAlign, i64::from(valign.code()).into())),
            CellFormat::Padding(padding) => {
                if !usable(padding, Floor::ZeroAllowed) {
                    return Self::err_table(TableValue::Padding(padding));
                }
                Some((AttrKey::Padding, f64::from(padding.get()).into()))
            }
            CellFormat::HAlign(_) => None,
        };
        for (cell, _) in &selection.units {
            let written = match (&write, format) {
                (Some((key, value)), _) => self.write_cell_attr(cell, *key, value.clone()),
                (None, CellFormat::HAlign(align)) => self.align_cell(cell, align),
                (None, _) => Ok(()),
            };
            if let Err(e) = written {
                return Self::err_write(e);
            }
        }
        self.commit_with(Vec::new())
    }

    /// Size each column from `first` to `last`: one width for each, or the
    /// mean of their widths (`PROSE-FEAT-402`, `PROSE-FEAT-405`). A width
    /// under the narrowest is refused (`PROSE-FEAT-406`).
    pub(super) fn size_table_cols(
        &mut self,
        table: &TreeID,
        first: Pos<Col>,
        last: Pos<Col>,
        size: ColSize,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        if Grid::read(&tree, table).is_none() {
            return Self::err_no_block(table);
        }
        let stored = document::col_widths(&tree, table);
        let (first, last) = (first.min(last).to_usize(), first.max(last).to_usize());
        let Some(spanned) = stored.get(first..=last) else {
            return ProseOutcome::refused(ProseRefusal::OutsideTheGrid);
        };
        let width = match size {
            ColSize::Width(width) => width,
            ColSize::Distribute => {
                let sum: f32 = spanned.iter().map(|width| width.get()).sum();
                PrintLength::<Pt>::new(sum / spanned.len() as f32)
            }
        };
        if !width.is_finite() || width < NARROWEST_COLUMN {
            return Self::err_table(TableValue::NarrowColumn {
                asked: width,
                narrowest: NARROWEST_COLUMN,
            });
        }
        let Some(list) = document::col_widths_read(&tree, table) else {
            return Self::err_write(WriteError::Refused(RefusalCause::NoWidthList));
        };
        for index in first..=last {
            if let Err(e) = list.set(index, f64::from(width.get())) {
                return Self::err_write(e);
            }
        }
        self.commit_with(Vec::new())
    }

    /// Write the height each row from `first` to `last` keeps at least
    /// (`PROSE-FEAT-403`, `PROSE-FEAT-404`). No other row moves
    /// (`PROSE-FEAT-407`).
    pub(super) fn resize_table_rows(
        &mut self,
        table: &TreeID,
        first: Pos<Row>,
        last: Pos<Row>,
        height: PrintLength<Pt>,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let Some(grid) = Grid::read(&tree, table) else {
            return Self::err_no_block(table);
        };
        if !usable(height, Floor::AboveZero) {
            return Self::err_table(TableValue::Width(height));
        }
        let (first, last) = (first.min(last).to_usize(), first.max(last).to_usize());
        let Some(rows) = grid.rows.get(first..=last) else {
            return ProseOutcome::refused(ProseRefusal::OutsideTheGrid);
        };
        for row in rows {
            let written =
                self.write_cell_attr(row, AttrKey::RowHeight, f64::from(height.get()).into());
            if let Err(e) = written {
                return Self::err_write(e);
            }
        }
        self.commit_with(Vec::new())
    }

    /// Write one attribute of a row or a cell. The caller commits.
    fn write_cell_attr(
        &self,
        block: &TreeID,
        key: AttrKey,
        value: LoroValue,
    ) -> Result<(), WriteError> {
        let tree = document::blocks(&self.doc);
        let Some(attrs) = document::node_of(&tree, block).and_then(|n| document::attrs_at(&n))
        else {
            return Err(WriteError::Refused(RefusalCause::AttrMapRefused));
        };
        match value {
            LoroValue::Null => attrs.delete(key)?,
            value => attrs.insert(key, value)?,
        }
        Ok(())
    }

    /// Write `align` on each paragraph of `cell`. The caller commits.
    fn align_cell(&self, cell: &TreeID, align: crate::message::Align) -> Result<(), WriteError> {
        let tree = document::blocks(&self.doc);
        let style = ParagraphStyle {
            align: Some(align),
            ..ParagraphStyle::default()
        };
        for block in document::children_of(&tree, Some(*cell)) {
            let Some(node) = document::node_of(&tree, &block) else {
                continue;
            };
            document::write_paragraph_style(&node, &style)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "table_format_tests.rs"]
mod tests;
