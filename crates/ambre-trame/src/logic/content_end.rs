//! Where the content of a row, of a sheet or of a block ends. The keys are
//! `End`, `Ctrl+End` (`TRAME-UI-388`) and `Ctrl` with an arrow
//! (`TRAME-UI-397`).

use ambre_bus::CellPos;
use ambre_commands::SelectionMode;
use ambre_core::index::Pos;

use super::cells::cell_value;
use super::*;
use crate::logic::formula::ACTIVE_SHEET;
use crate::message::{EndOf, Toward};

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
            EndOf::Block(toward) => Some(self.block_end(from, toward, mode)),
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

    /// Where `Ctrl` with an arrow goes from `from`. It is the last filled cell
    /// of the run, else the next filled one. With none ahead, it is the last
    /// line of the sheet.
    ///
    /// An extension reads the line of the active cell, as Excel does. A blank
    /// in the column of the far corner then stops nothing (`TRAME-UI-398`).
    fn block_end(&self, from: CellPos, toward: Toward, mode: SelectionMode) -> CellPos {
        let read = match (mode, toward) {
            (SelectionMode::Move, _) => from,
            (SelectionMode::Extend, Toward::Up | Toward::Down) => {
                CellPos::new(from.row, self.active.col)
            }
            (SelectionMode::Extend, Toward::Left | Toward::Right) => {
                CellPos::new(self.active.row, from.col)
            }
        };
        let block = self.block_around(read);
        let last = self
            .used_range()
            .map_or(CellPos::ORIGIN, |used| used.bottom_right);
        match toward {
            Toward::Up => {
                let rows = (0..block
                    .top_left
                    .row
                    .get()
                    .min(last.row.get().saturating_add(1)))
                    .rev()
                    .map(Pos::<Row>::new);
                let row = self.run_end(read, self.shown(rows), |row| CellPos::new(row, read.col));
                let first = || self.shown((0..=from.row.get()).map(Pos::<Row>::new)).next();
                CellPos::new(row.or_else(first).unwrap_or(from.row), from.col)
            }
            Toward::Down => {
                let rows = block.bottom_right.row.next().get()..=last.row.get();
                let rows = self.shown(rows.map(Pos::<Row>::new));
                let row = self.run_end(read, rows, |row| CellPos::new(row, read.col));
                let end = || {
                    let rows = (from.row.get()..=crate::LAST_ROW.get()).rev();
                    self.shown(rows.map(Pos::<Row>::new)).next()
                };
                CellPos::new(row.or_else(end).unwrap_or(from.row), from.col)
            }
            Toward::Left => {
                let cols = (0..block
                    .top_left
                    .col
                    .get()
                    .min(last.col.get().saturating_add(1)))
                    .rev()
                    .map(Pos::<Col>::new);
                let col = self.run_end(read, cols, |col| CellPos::new(read.row, col));
                CellPos::new(from.row, col.unwrap_or(Pos::<Col>::ZERO))
            }
            Toward::Right => {
                let cols = block.bottom_right.col.next().get()..=last.col.get();
                let cols = cols.map(Pos::<Col>::new);
                let col = self.run_end(read, cols, |col| CellPos::new(read.row, col));
                CellPos::new(from.row, col.unwrap_or(crate::LAST_COL))
            }
        }
    }

    /// The line `lines` reach from `from`: the last filled one of an unbroken
    /// run, else the first filled one. `None` when no line ahead is filled.
    fn run_end<L: Copy>(
        &self,
        from: CellPos,
        mut lines: impl Iterator<Item = L>,
        cell: impl Fn(L) -> CellPos,
    ) -> Option<L> {
        let holds = |line: &L| self.holds_something(cell(*line));
        let next = lines.next()?;
        if self.holds_something(from) && holds(&next) {
            return Some(lines.take_while(holds).last().unwrap_or(next));
        }
        std::iter::once(next).chain(lines).find(holds)
    }

    /// `rows` without the ones a filter hides.
    fn shown(&self, rows: impl Iterator<Item = Pos<Row>>) -> impl Iterator<Item = Pos<Row>> {
        rows.filter(|row| !self.hidden_rows.contains(row))
    }

    /// The merged block `at` is in, or the cell alone.
    fn block_around(&self, at: CellPos) -> CellRect {
        let master = self.merge_master(at);
        CellRect::spanning(master, self.merges.get(&master).copied().unwrap_or(master))
    }

    /// Whether `at` holds something. Each cell of a merged block holds what
    /// the block shows.
    fn holds_something(&self, at: CellPos) -> bool {
        let at = self.merge_master(at);
        let stored = self
            .index
            .resolve(at)
            .is_some_and(|(row, col)| self.engine.is_filled(CellId::bound(ACTIVE_SHEET, row, col)));
        stored
            || self
                .figure_at(at)
                .is_some_and(|value| !matches!(value, CellValue::Empty))
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "content_end_tests.rs"]
mod tests;
