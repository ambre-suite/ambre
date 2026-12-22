//! A Word table read into the form
//! (`4-Prose/features/ambre-spec-prose-import-export.md section 3`).
//!
//! Each cell's blocks are read as the body's are. The grid widths are
//! fitted to the width between the page margins.

use ambre_core::Flag as _;
use ambre_docx::model::Table;

use crate::word_read::Reader;
use crate::{IrBlock, IrTableCell, IrTableRow, Merging, OwnStyle};

impl Reader<'_> {
    pub(super) fn table(&mut self, table: &Table) -> IrBlock {
        let merged = table.rows.iter().flat_map(|row| &row.cells).any(|cell| {
            cell.span.get() > 1 || cell.merge != ambre_docx::model::VerticalMerge::None
        });
        IrBlock::Table {
            merged: Merging::from_bool(merged),
            rows: table
                .rows
                .iter()
                .map(|row| IrTableRow {
                    role: row.role,
                    min_height: row.min_height,
                    cant_split: row.cant_split,
                    cells: row
                        .cells
                        .iter()
                        .map(|cell| IrTableCell {
                            styled: OwnStyle::Plain,
                            fill: cell.fill,
                            border: cell.border,
                            blocks: self.blocks(&cell.blocks),
                        })
                        .collect(),
                })
                .collect(),
            columns: self.columns(table),
            rules: table.rules,
            place: table.place,
        }
    }

    /// The width of each column of `table`. The widths scale down as a whole
    /// when the grid is wider than the text, as Word fits a table to its page. A
    /// grid with no width, or one that does not cover every cell, gives
    /// none.
    fn columns(&self, table: &Table) -> Vec<ambre_core::PrintLength<ambre_core::Pt>> {
        let cols = table
            .rows
            .iter()
            .map(|row| {
                row.cells
                    .iter()
                    .map(|cell| cell.span.get() as usize)
                    .sum::<usize>()
            })
            .max()
            .unwrap_or(0);
        let usable = table.columns.len() == cols
            && table
                .columns
                .iter()
                .all(|width| width.is_finite() && *width > ambre_core::PrintLength::ZERO);
        if !usable {
            return Vec::new();
        }
        let total: f32 = table.columns.iter().map(|width| width.get()).sum();
        let scale = self
            .text_width
            .map_or(1.0, |room| (room.get() / total).min(1.0));
        table.columns.iter().map(|width| *width * scale).collect()
    }
}
