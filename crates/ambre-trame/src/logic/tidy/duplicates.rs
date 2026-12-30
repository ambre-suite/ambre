//! The rows that repeat another one, and their removal.

use ambre_core::index::Len;

use crate::logic::formula::closing::Repeat;
use crate::logic::hash::HashMap;
use crate::logic::pivot::filter_key;
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{
    CellPos, CellRect, Col, Compared, ComparedColumn, DuplicatesView, HeaderRow, PivotLabel,
    Tidied, TrameEvent,
};

impl TrameState {
    /// The cells to compare: the selection, or the block of filled cells
    /// around a lone one.
    pub(super) fn rows_to_compare(&self) -> CellRect {
        let selected = self.tidy_selection();
        if self.selected().every_cell().is_single_cell() {
            self.filled_around(self.active).unwrap_or(selected)
        } else {
            selected
        }
    }

    /// Which rows of `range` go, and the names of its columns.
    pub(super) fn duplicates_of(
        &self,
        range: CellRect,
        header: HeaderRow,
        left_out: &[Len<Col>],
    ) -> DuplicatesView {
        let columns = range.cols().into_iter().map(|col| {
            let title = match header {
                HeaderRow::Present => self.cell_text(CellPos::new(range.top_left.row, col)),
                HeaderRow::Absent => String::new(),
            };
            let compared = if left_out.contains(&col.len_from(range.top_left.col)) {
                Compared::No
            } else {
                Compared::Yes
            };
            ComparedColumn { title, compared }
        });
        let columns: Vec<_> = columns.collect();
        let repeats = self.repeats(range, header, &columns);
        DuplicatesView {
            sheet: self.active_sheet.clone(),
            range,
            header,
            columns,
            gone: repeats.into_iter().map(|repeat| repeat.row).collect(),
        }
    }

    /// Each row of `range` that repeats one above it. A row hidden by a
    /// filter is not compared (`TRAME-460`), nor one with no value in a
    /// compared column (`TRAME-459`).
    fn repeats(
        &self,
        range: CellRect,
        header: HeaderRow,
        columns: &[ComparedColumn],
    ) -> Vec<Repeat> {
        let compared: Vec<_> = range
            .cols()
            .into_iter()
            .zip(columns)
            .filter(|(_, column)| column.compared == Compared::Yes)
            .map(|(col, _)| col)
            .collect();
        let title = (header == HeaderRow::Present).then_some(range.top_left.row);
        let mut first_of: HashMap<Vec<PivotLabel>, _> = HashMap::default();
        let mut repeats = Vec::new();
        for row in range.rows() {
            if Some(row) == title || self.hidden_rows.contains(&row) {
                continue;
            }
            let key: Vec<PivotLabel> = compared
                .iter()
                .map(|&col| {
                    let cell = self.active_cell_id(CellPos::new(row, col));
                    filter_key(self.engine.evaluated_value(cell).as_ref())
                })
                .collect();
            if key.iter().all(|label| *label == PivotLabel::Empty) {
                continue;
            }
            match first_of.get(&key) {
                Some(&of) => repeats.push(Repeat { row, of }),
                None => {
                    first_of.insert(key, row);
                }
            }
        }
        repeats
    }

    /// Take the rows `view` shows as gone out of its range, in one undo. The
    /// cells beside the range stay (`TRAME-457`).
    pub(super) fn remove_duplicates(&mut self, view: &DuplicatesView) -> TrameOutcome {
        let repeats = self.repeats(view.range, view.header, &view.columns);
        let Some(block) = view.closing() else {
            return TrameOutcome::display_only(Vec::new());
        };
        let mut outcome = self.close_rows(block, &repeats);
        if outcome.update.is_some() {
            let gone = Len::of(repeats.len());
            let title = Len::of(usize::from(view.header == HeaderRow::Present));
            let left = view.range.row_count().saturating_sub(gone + title);
            let done = Tidied::Duplicates { gone, left };
            outcome.display.push(TrameEvent::Tidied(done));
        }
        outcome
    }
}
