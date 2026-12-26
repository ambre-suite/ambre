//! The size picker of a new table: what it is open on, and the command a
//! size it hands makes (`features/ambre-spec-prose-table-configuration.md
//! section 4`, the size picker).

use ambre_bus::app::grid::{Col, Row};
use ambre_core::Flag as _;
use ambre_core::index::Len;
use ambre_core::{Point, Px, View};

use crate::message::{BlockId, MOST_TABLE_COLS, MOST_TABLE_ROWS, ProseCommand};
use crate::ui::state::ProseUiState;

/// The columns of the grid of the picker (`PROSE-UI-485`).
pub const GRID_COLS: Len<Col> = Len::new(10);

/// The rows of the grid of the picker (`PROSE-UI-485`).
pub const GRID_ROWS: Len<Row> = Len::new(8);

/// The size the picker opens with: three rows by three columns.
pub const START_SIZE: (Len<Row>, Len<Col>) = (Len::new(3), Len::new(3));

/// The picker open under the caret, after the slash item or the palette
/// (`PROSE-UI-486`). It holds the block the table lands after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TablePicker {
    pub origin: BlockId,
}

/// What a press of the picker hands the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TablePick {
    /// A table of this size.
    Size(Len<Row>, Len<Col>),
    /// The picker closes and writes nothing.
    Close,
}

/// The bound a size passes, which the picker names (`PROSE-FEAT-440`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableBound {
    /// No row or no column.
    Empty,
    /// More rows than [`MOST_TABLE_ROWS`].
    Rows,
    /// More columns than [`MOST_TABLE_COLS`].
    Cols,
}

impl TableBound {
    /// The bound `rows` by `cols` passes, if any.
    #[must_use]
    pub fn of(rows: Len<Row>, cols: Len<Col>) -> Option<Self> {
        if rows.is_zero() || cols.is_zero() {
            Some(Self::Empty)
        } else if rows > MOST_TABLE_ROWS {
            Some(Self::Rows)
        } else if cols > MOST_TABLE_COLS {
            Some(Self::Cols)
        } else {
            None
        }
    }

    /// The words the picker shows under its steppers.
    #[must_use]
    pub const fn words(self) -> ambre_commands::TitleWords {
        match self {
            Self::Empty => ambre_commands::words!("A table needs a row and a column"),
            Self::Rows => ambre_commands::words!("At most 1 000 rows"),
            Self::Cols => ambre_commands::words!("At most 64 columns"),
        }
    }
}

ambre_core::define_flag! {
    /// Whether a table may land at the caret (`PROSE-UI-489`).
    pub enum TableRoom {
        /// No caret, or a caret in a cell: a cell holds no table.
        Closed,
        /// A caret outside any cell.
        Open,
    }
}

/// What a command of the palette did to the picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerCommand {
    /// The picker opened under the caret.
    Opened,
    /// The caret takes no table, so nothing opened.
    Refused,
}

/// The words of the table entry with the caret in a cell, which shows
/// disabled (`PROSE-UI-489`).
pub const NO_TABLE_IN_A_CELL: ambre_commands::TitleWords =
    ambre_commands::words!("A cell holds no table");

/// Why an entry of the creation bar is off while a band or a note holds
/// the caret: each is one paragraph (`PROSE-UI-610`).
pub const NO_BLOCK_IN_A_BAND: ambre_commands::TitleWords =
    ambre_commands::words!("A header, a footer and a note hold text only");

impl ProseUiState {
    /// Whether a table may land at the caret: a caret outside any cell
    /// (`PROSE-UI-489`) and outside any band (`PROSE-UI-610`).
    #[must_use]
    pub fn table_room(&self) -> TableRoom {
        TableRoom::from_bool(self.cursor.is_some_and(|cursor| {
            self.cell_place(cursor.block_id).is_none() && !self.is_band(cursor.block_id)
        }))
    }

    /// Open the picker for the table entry of the palette
    /// (`PROSE-UI-486`). `None` for any other command.
    pub fn picker_command(
        &mut self,
        id: ambre_core::StaticKey<ambre_core::Commands>,
    ) -> Option<PickerCommand> {
        if id != crate::ui::commands::INSERT_TABLE {
            return None;
        }
        self.open_table_picker();
        Some(if self.table_picker.is_some() {
            PickerCommand::Opened
        } else {
            PickerCommand::Refused
        })
    }

    /// Open the picker under the caret (`PROSE-UI-486`). Nothing opens with
    /// no caret, or with the caret in a cell.
    pub fn open_table_picker(&mut self) {
        let Some(cursor) = self.cursor.filter(|_| self.table_room() == TableRoom::Open) else {
            return;
        };
        self.table_picker = Some(TablePicker {
            origin: cursor.block_id,
        });
    }

    /// Where the open picker hangs on the canvas: under the caret
    /// (`PROSE-UI-486`). `None` while it is closed.
    #[must_use]
    pub fn table_picker_at(&self) -> Option<Point<Px<View>>> {
        self.table_picker?;
        let cursor = self.cursor?;
        self.under((cursor.block_id, cursor.offset))
    }

    /// Act on a press of the picker. A size within the bounds makes one
    /// command after the block of the caret, and closes the picker. One past
    /// them writes nothing, and the picker stays open (`PROSE-FEAT-440`).
    pub fn pick_table(&mut self, pick: TablePick) -> Option<ProseCommand> {
        let TablePick::Size(rows, cols) = pick else {
            self.table_picker = None;
            return None;
        };
        if TableBound::of(rows, cols).is_some() || self.table_room() == TableRoom::Closed {
            return None;
        }
        let origin = self
            .table_picker
            .take()
            .map(|picker| picker.origin)
            .or_else(|| self.cursor.map(|cursor| cursor.block_id))?;
        Some(ProseCommand::PickTable {
            after_id: origin,
            rows,
            cols,
        })
    }
}

/// The tests of the `table_picker` module.
#[cfg(test)]
#[path = "table_picker_tests.rs"]
mod tests;
