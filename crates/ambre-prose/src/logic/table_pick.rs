//! The insert of a table the size picker hands
//! (`features/ambre-spec-prose-table-configuration.md section 4`, the size
//! picker).

use ambre_bus::app::grid::{CellPos, Col, Row};
use ambre_core::index::{Len, Pos};
use loro::TreeID;

use super::ProseState;
use super::tables::Grid;
use crate::logic::document::{self, RefusalCause, WriteError};
use crate::logic::outcome::{ProseOutcome, block_id};
use crate::message::{DocChar, ProseEvent, TableValue};

impl ProseState {
    /// A table of `rows` by `cols` after `after` (`PROSE-FEAT-437`). It fills
    /// the text column, each column one share (`PROSE-FEAT-438`). The caret
    /// lands in its first cell (`PROSE-FEAT-439`). A size past the bounds of
    /// the picker writes nothing (`PROSE-FEAT-440`).
    pub(super) fn pick_table(
        &mut self,
        after: &TreeID,
        rows: Len<Row>,
        cols: Len<Col>,
    ) -> ProseOutcome {
        let bounded = !rows.is_zero()
            && !cols.is_zero()
            && rows <= crate::message::MOST_TABLE_ROWS
            && cols <= crate::message::MOST_TABLE_COLS;
        if !bounded {
            return Self::err_table(TableValue::Size { rows, cols });
        }
        let table = match self.mint_table(None, Some(*after), rows, cols) {
            Ok(table) => table,
            Err(refused) => return refused,
        };
        let share = self.text_column(&table).get() / cols.get() as f32;
        let tree = document::blocks(&self.doc);
        let Some(list) = document::col_widths_read(&tree, &table) else {
            return Self::err_write(WriteError::Refused(RefusalCause::NoWidthList));
        };
        for index in 0..cols.to_usize() {
            if let Err(e) = list.set(index, f64::from(share)) {
                return Self::err_write(e);
            }
        }
        let first = Grid::read(&tree, &table)
            .and_then(|grid| grid.cell(CellPos::new(Pos::<Row>::ZERO, Pos::<Col>::ZERO)))
            .and_then(|cell| document::children_of(&tree, Some(cell)).first().copied());
        let display = first
            .map(|block| ProseEvent::CaretPlaced {
                block: block_id(block),
                offset: Pos::<DocChar>::ZERO,
            })
            .into_iter()
            .collect();
        self.commit_with(display)
    }
}

/// The tests of the `table_pick` module.
#[cfg(test)]
#[path = "table_pick_tests.rs"]
mod tests;
