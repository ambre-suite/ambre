//! What a control of the table sections writes: the cells it captured at
//! its pick, and the one command its edit asks for
//! (`features/ambre-spec-prose-table-configuration.md section 4`).
//!
//! The scope is captured at the pick, as a text write captures its
//! selection (`PROSE-UI-281`), so a caret that moved since changes nothing.
//! Every edit is one command, so one undo takes it back (`PROSE-FEAT-397`).

use ambre_bus::app::grid::{CellPos, CellRect};
use ambre_core::{BorderPen, BorderPreset, CellHAlign, CellVAlign, PrintLength, Pt, Rgb};

use crate::message::{
    Align, BlockId, CellFormat, ColSize, LineAxis, LineSide, MergeMode, ProseCommand, TablePlace,
    VAlign,
};
use crate::ui::state::ProseUiState;

/// The cells a control writes over: a selection of cells, or the cell of
/// the caret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellScope {
    pub table: BlockId,
    pub rect: CellRect,
    /// The merged region the scope is, when it is exactly one.
    pub region: Option<BlockId>,
}

/// One edit of a control of the Cell, Rows and columns or Table section.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TableEdit {
    /// The fill, `None` for none.
    Fill(Option<Rgb>),
    /// A border preset, drawn with a pen.
    Borders {
        preset: BorderPreset,
        pen: BorderPen,
    },
    /// The alignment of the paragraphs of each cell.
    HAlign(CellHAlign),
    /// The vertical alignment of each cell.
    VAlign(CellVAlign),
    /// The padding of each cell.
    Padding(PrintLength<Pt>),
    /// A merge over the scope.
    Merge(MergeMode),
    /// The split of the one region the scope is.
    Unmerge,
    /// Lines inserted beside the scope.
    Insert(LineSide),
    /// The rows or the columns the scope spans, deleted.
    Delete(LineAxis),
    /// A typed width for each column the scope spans.
    ColWidth(PrintLength<Pt>),
    /// The columns the scope spans, given one width.
    Distribute,
    /// A height for each row the scope spans.
    RowHeight(PrintLength<Pt>),
    /// The width of the table, `None` for the full text column.
    Width(Option<PrintLength<Pt>>),
    /// The place of the table in the text column.
    Place(TablePlace),
    /// Repeat the header rows through the last row of the scope.
    RepeatHeaderRows,
    /// One empty paragraph in each cell of the scope.
    Clear,
    /// The table, deleted.
    DeleteTable,
}

/// A write of a table control: its scope and its edit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TableWrite {
    pub scope: CellScope,
    pub edit: TableEdit,
}

impl TableWrite {
    /// The one command the write asks for. `None` for a split over a scope
    /// that is no single region.
    #[must_use]
    pub fn command(self) -> Option<ProseCommand> {
        let CellScope {
            table: table_id,
            rect,
            region,
        } = self.scope;
        let (start, end) = (rect.top_left, rect.bottom_right);
        let format = |format| ProseCommand::FormatTableCells {
            table_id,
            start,
            end,
            format,
        };
        let cols = |size| ProseCommand::SizeTableCols {
            table_id,
            first: start.col,
            last: end.col,
            size,
        };
        Some(match self.edit {
            TableEdit::Fill(fill) => format(CellFormat::Fill(fill)),
            TableEdit::Borders { preset, pen } => ProseCommand::DrawTableBorders {
                table_id,
                start,
                end,
                preset,
                pen,
            },
            TableEdit::HAlign(align) => format(CellFormat::HAlign(align_of(align))),
            TableEdit::VAlign(align) => format(CellFormat::VAlign(valign_of(align))),
            TableEdit::Padding(padding) => format(CellFormat::Padding(padding)),
            TableEdit::Merge(mode) => ProseCommand::MergeTableCells {
                table_id,
                start,
                end,
                mode,
            },
            TableEdit::Unmerge => ProseCommand::UnmergeTableCell { cell_id: region? },
            TableEdit::Insert(side) => ProseCommand::InsertTableLines {
                table_id,
                start,
                end,
                side,
            },
            TableEdit::Delete(axis) => ProseCommand::DeleteTableLines {
                table_id,
                start,
                end,
                axis,
            },
            TableEdit::ColWidth(width) => cols(ColSize::Width(width)),
            TableEdit::Distribute => cols(ColSize::Distribute),
            TableEdit::RowHeight(height) => ProseCommand::ResizeTableRows {
                table_id,
                first: start.row,
                last: end.row,
                height,
            },
            TableEdit::Width(width) => ProseCommand::SetTableWidth { table_id, width },
            TableEdit::Place(place) => ProseCommand::SetTablePlace { table_id, place },
            TableEdit::RepeatHeaderRows => ProseCommand::RepeatHeaderRows {
                table_id,
                through: end.row,
            },
            TableEdit::Clear => ProseCommand::ClearTableCells {
                table_id,
                start,
                end,
            },
            TableEdit::DeleteTable => ProseCommand::DeleteTable { table_id },
        })
    }
}

/// The paragraph alignment a cell alignment writes. Prose offers no
/// automatic alignment, so it reads as the left.
fn align_of(align: CellHAlign) -> Align {
    match align {
        CellHAlign::Auto | CellHAlign::Left => Align::Left,
        CellHAlign::Centre => Align::Center,
        CellHAlign::Right => Align::Right,
        CellHAlign::Justify => Align::Justify,
    }
}

/// The vertical alignment a cell alignment writes.
fn valign_of(align: CellVAlign) -> VAlign {
    match align {
        CellVAlign::Top => VAlign::Top,
        CellVAlign::Middle => VAlign::Middle,
        CellVAlign::Bottom => VAlign::Bottom,
    }
}

impl ProseUiState {
    /// The cells a table control writes over: the selection of cells, else
    /// the cell of the caret. `None` outside a table.
    #[must_use]
    pub fn cell_scope(&self) -> Option<CellScope> {
        if let Some(range) = self.cell_range() {
            return Some(CellScope {
                table: range.table,
                rect: range.rect,
                region: self.region_of(range.table, range.rect),
            });
        }
        let cursor = self.cursor?;
        let (table, shape, cell, _) = self.cell_place(cursor.block_id)?;
        let held = shape.cells.get(cell)?;
        let rect = CellRect::spanning(
            CellPos::new(held.rows.start, held.cols.start),
            CellPos::new(held.rows.last()?, held.cols.last()?),
        );
        let table = crate::logic::outcome::block_id(table);
        Some(CellScope {
            table,
            rect,
            region: self.region_of(table, rect),
        })
    }

    /// The merged region of `table` that covers exactly `rect`, if any.
    fn region_of(&self, table: BlockId, rect: CellRect) -> Option<BlockId> {
        if rect.is_single_cell() {
            return None;
        }
        let shape = self
            .shaped
            .tables
            .get(&crate::logic::outcome::tree_id(table))?;
        shape
            .cells
            .iter()
            .find(|cell| {
                cell.rows.start == rect.top_left.row
                    && cell.cols.start == rect.top_left.col
                    && cell.rows.last() == Some(rect.bottom_right.row)
                    && cell.cols.last() == Some(rect.bottom_right.col)
            })
            .map(|cell| crate::logic::outcome::block_id(cell.cell))
    }
}

#[cfg(test)]
#[path = "table_write_tests.rs"]
mod tests;
