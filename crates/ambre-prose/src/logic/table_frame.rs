//! The width, the place and the header rows of a table
//! (`features/ambre-spec-prose-table-configuration.md`).

use ambre_bus::app::grid::Row;
use ambre_core::index::{Len, Pos};
use ambre_core::{PrintLength, Pt};
use loro::{LoroValue, TreeID};

use super::ProseState;
use super::tables::Grid;
use crate::logic::document::{self, AttrKey, RefusalCause, WriteError};
use crate::logic::outcome::ProseOutcome;
use crate::message::{ProseRefusal, TablePlace, TableValue};

impl ProseState {
    /// The width of the text column of the part that holds `block`, in points:
    /// the widest a table there may be.
    pub(crate) fn text_column(&self, block: &TreeID) -> PrintLength<Pt> {
        let format = self.page_at(block);
        (format.width - format.margin_left - format.margin_right).in_unit::<Pt>()
    }

    /// Scale every column so the table is `width` wide, each keeping its
    /// share. `None` fills the text column (`PROSE-FEAT-419`,
    /// `PROSE-FEAT-420`). A width past the text column is refused, and names
    /// the widest (`PROSE-FEAT-422`).
    pub(super) fn set_table_width(
        &mut self,
        table: &TreeID,
        width: Option<PrintLength<Pt>>,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        if Grid::read(&tree, table).is_none() {
            return Self::err_no_block(table);
        }
        let widest = self.text_column(table);
        let target = width.unwrap_or(widest);
        if !(target.is_finite() && target > PrintLength::<Pt>::ZERO) {
            return Self::err_table(TableValue::Width(target));
        }
        if target > widest {
            return Self::err_table(TableValue::TableWidth {
                asked: target,
                widest,
            });
        }
        let stored = document::col_widths(&tree, table);
        let sum: f32 = stored.iter().map(|width| width.get()).sum();
        let Some(list) = document::col_widths_read(&tree, table) else {
            return Self::err_write(WriteError::Refused(RefusalCause::NoWidthList));
        };
        if sum <= 0.0 {
            return Self::err_table(TableValue::Width(PrintLength::<Pt>::new(sum)));
        }
        let scale = target.get() / sum;
        for (index, width) in stored.iter().enumerate() {
            if let Err(e) = list.set(index, f64::from(width.get() * scale)) {
                return Self::err_write(e);
            }
        }
        self.commit_with(Vec::new())
    }

    /// Store where the table sits in the text column (`PROSE-FEAT-421`).
    pub(super) fn set_table_place(&mut self, table: &TreeID, place: TablePlace) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        if Grid::read(&tree, table).is_none() {
            return Self::err_no_block(table);
        }
        match self.write_table_place(table, place) {
            Ok(()) => self.commit_with(Vec::new()),
            Err(e) => Self::err_write(e),
        }
    }

    /// Mark as header rows every row from the first to `through`
    /// (`PROSE-FEAT-416`). When `through` is a header row already, mark none
    /// (`PROSE-FEAT-417`). Only the count is written (`PROSE-FEAT-418`).
    pub(super) fn repeat_header_rows(&mut self, table: &TreeID, through: Pos<Row>) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let Some(grid) = Grid::read(&tree, table) else {
            return Self::err_no_block(table);
        };
        if through >= grid.row_count().as_end() {
            return ProseOutcome::refused(ProseRefusal::OutsideTheGrid);
        }
        let headers = document::header_rows(&tree, table);
        let count = if through.to_usize() < headers.to_usize() {
            Len::<Row>::ZERO
        } else {
            Len::<Row>::through(through)
        };
        match self.write_header_rows(table, count) {
            Ok(()) => self.commit_with(Vec::new()),
            Err(e) => Self::err_write(e),
        }
    }

    /// Write the count of header rows. The caller commits.
    pub(super) fn write_header_rows(
        &self,
        table: &TreeID,
        count: Len<Row>,
    ) -> Result<(), WriteError> {
        self.write_table_attr(table, AttrKey::HeaderRows, i64::from(count.get()).into())
    }

    /// Write where the table sits. The caller commits.
    pub(super) fn write_table_place(
        &self,
        table: &TreeID,
        place: TablePlace,
    ) -> Result<(), WriteError> {
        self.write_table_attr(table, AttrKey::TablePlace, i64::from(place.code()).into())
    }

    /// Write one attribute of a table. The caller commits.
    fn write_table_attr(
        &self,
        table: &TreeID,
        key: AttrKey,
        value: LoroValue,
    ) -> Result<(), WriteError> {
        let Some(attrs) = self.table_attrs(table) else {
            return Err(WriteError::Refused(RefusalCause::AttrMapRefused));
        };
        attrs.insert(key, value)?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "table_frame_tests.rs"]
mod tests;
