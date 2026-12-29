//! Where the content of a row or of a sheet ends, for the keys `End` and
//! `Ctrl+End` (`TRAME-UI-388`).

use ambre_bus::CellPos;
use ambre_commands::SelectionMode;
use ambre_core::index::Pos;

use super::cells::cell_value;
use super::*;
use crate::message::EndOf;

impl TrameState {
    /// Answer with the last cell that holds something, or with nothing when
    /// there is none: the cursor then stays. A row a filter hides holds
    /// nothing to go to.
    pub(super) fn content_end_query(
        &self,
        within: EndOf,
        from: CellPos,
        mode: SelectionMode,
    ) -> TrameOutcome {
        let at = match within {
            EndOf::Row => self.row_content_end(from.row),
            EndOf::Sheet => self.sheet_content_end(),
        };
        let answer = at.map(|at| TrameEvent::ContentEnd { from, mode, at });
        TrameOutcome::display_only(answer.into_iter().collect())
    }

    /// The last cell with content of the lowest row that has one. The rows
    /// are read from the bottom, so a full sheet costs one row.
    fn sheet_content_end(&self) -> Option<CellPos> {
        let last = self.used_range()?.bottom_right.row;
        (0..=last.get())
            .rev()
            .map(Pos::<Row>::new)
            .filter(|row| !self.hidden_rows.contains(row))
            .find_map(|row| self.row_content_end(row))
    }

    /// The last cell of `row` that holds a text or a figure of a pivot table.
    fn row_content_end(&self, row: Pos<Row>) -> Option<CellPos> {
        let last = self.used_range()?.bottom_right.col;
        let map = self.sheet_map(SheetRoot::Cells, &self.active_sheet);
        (0..=last.get())
            .rev()
            .map(|col| CellPos::new(row, Pos::<Col>::new(col)))
            .find(|at| {
                let stored = cell_value(&map, &self.index, *at);
                let text = matches!(stored, Some(LoroValue::String(text)) if !text.is_empty());
                let figure = self.figure_at(*at);
                // A merge covers the cells under it, whatever they keep.
                !self.covered.contains(at)
                    && (text || figure.is_some_and(|value| !matches!(value, CellValue::Empty)))
            })
    }
}
