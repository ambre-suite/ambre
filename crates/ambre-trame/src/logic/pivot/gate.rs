//! What a cell of a pivot table refuses (`PIVOT-025`).
//!
//! Its figures come from the source, so a text typed over one has nowhere to
//! go. A command that writes a cell of a table changes nothing at all. A
//! style is no text, and lands.

use ambre_core::index::Pos;

use super::settle::{Standing, Worked};
use crate::TrameEvent;
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::formula::types::EngineSheet;
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{
    CellPos, CellRect, Filled, PivotOrigin, TidyView, TrameCommand, TrameRefusal,
};

impl TrameState {
    /// The answer to `cmd` when it would write a cell of a table.
    pub(in crate::logic) fn shut_by_pivot(&mut self, cmd: &TrameCommand) -> Option<TrameOutcome> {
        if self.pivots.tables.is_empty() {
            return None;
        }
        let refusal = self
            .written_by(cmd)
            .into_iter()
            .find_map(|(sheet, rect)| self.pivot_refusal(sheet, rect))?;
        if let TrameCommand::CommitCellEdit { session, .. }
        | TrameCommand::FillCellEdit { session, .. } = cmd
        {
            drop(self.end_cell_edit(*session));
        }
        // The view drew the text ahead, and draws it back.
        Some(TrameOutcome::display_only(vec![
            TrameEvent::DataReset,
            TrameEvent::Error { refusal },
        ]))
    }

    /// The word that names the source of the table over a cell of `rect`.
    pub(in crate::logic) fn pivot_refusal(
        &self,
        sheet: Pos<EngineSheet>,
        rect: CellRect,
    ) -> Option<TrameRefusal> {
        let table = self
            .pivots
            .on(sheet)
            .find(|table| shuts(table).is_some_and(|shut| shut.overlaps(rect)))?;
        let origin = table.asked().source.and_then(|source| {
            let id = self.sheets_by_idx.get(source.sheet.to_usize())?;
            let mut range = source.rect;
            range.bottom_right.row = table.last();
            Some(PivotOrigin {
                sheet: self.sheet_title(id),
                range,
            })
        });
        Some(TrameRefusal::PivotFigure(origin))
    }

    /// The cells of the active sheet, or of the sheet of an open edit, that
    /// `cmd` writes a text in.
    fn written_by(&self, cmd: &TrameCommand) -> Vec<(Pos<EngineSheet>, CellRect)> {
        use TrameCommand as C;
        let cell = |at: &CellPos| (ACTIVE_SHEET, CellRect::cell(*at));
        let here = |rect: CellRect| vec![(ACTIVE_SHEET, rect)];
        match cmd {
            C::CommitCellEdit { session, .. } => self.edited_cell(*session).into_iter().collect(),
            C::FillCellEdit { session, cells, .. } => {
                let sheet = self
                    .edited_cell(*session)
                    .map_or(ACTIVE_SHEET, |(sheet, _)| sheet);
                match cells {
                    Filled::These(cells) => cells
                        .iter()
                        .map(|at| (sheet, CellRect::cell(*at)))
                        .collect(),
                    Filled::Selection => self.selected_blocks(),
                }
            }
            C::SetCellsBatch { cells } => cells.iter().map(|(at, _)| cell(at)).collect(),
            C::ClearSelection => self.selected_blocks(),
            C::SetCellLink { .. } | C::ReplaceOne { .. } => vec![cell(&self.active)],
            C::MergeSelection | C::MergeSelectionLines { .. } => here(self.selected_in_use()),
            C::PasteRange {
                target_row,
                target_col,
                payload,
            } => {
                let target = CellPos::new(*target_row, *target_col);
                let land = |dr, dc| CellPos::new(target.row + dr, target.col + dc);
                payload
                    .cells
                    .iter()
                    .map(|held| cell(&land(held.dr, held.dc)))
                    .collect()
            }
            C::PasteCut {
                ticket,
                target,
                payload,
            } => {
                let from = self.cut_block(*ticket);
                let span = from.map_or_else(
                    || ambre_bus::MergeSpan::new(payload.rows, payload.cols),
                    |(_, rect)| ambre_bus::MergeSpan::new(rect.row_count(), rect.col_count()),
                );
                let mut blocks = here(span.block_at(*target));
                blocks.extend(from);
                blocks
            }
            C::FillRange { src, dest, .. } => dest
                .cells()
                .filter(|at| !src.contains(*at))
                .map(|at| cell(&at))
                .collect(),
            C::Tidy { seen } => match &**seen {
                TidyView::Duplicates(view) => view.closing().map_or_else(Vec::new, here),
                TidyView::Split(view) => view.parts.iter().map(|part| cell(&part.at)).collect(),
            },
            _ => Vec::new(),
        }
    }

    fn selected_blocks(&self) -> Vec<(Pos<EngineSheet>, CellRect)> {
        let blocks = self.selection_rects().into_iter();
        blocks.map(|rect| (ACTIVE_SHEET, rect)).collect()
    }
}

/// The cells of `table` that take no text. The one that stops it is free to
/// go, in its corner too.
fn shuts(table: &Worked) -> Option<CellRect> {
    let corner = table.asked().corner;
    match table.standing() {
        Standing::Nowhere => None,
        Standing::Over(rect) => Some(rect),
        Standing::Blocked(at) if at == corner => None,
        _ => Some(CellRect::cell(corner)),
    }
}
