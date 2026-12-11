//! The frozen pane a sheet stores (`features/ambre-spec-trame-grid-viewport.md
//! section 5`).
//!
//! `frozen_{sheet}` holds one key per axis: the count of leading rows, and
//! the count of leading columns, that stay on screen while the rest scrolls.
//! A key that is absent, or that holds a value no build writes, freezes
//! nothing on its axis. A write touches the axis it changes alone, so two
//! peers that freeze rows and columns at once keep both (`TRAME-UI-191`).

use loro::LoroValue;

use super::document::schema::{Fields, FrozenKey, SheetContainer, SheetRoot};
use super::*;
use crate::message::{FreezeIntent, FrozenPane};
use crate::{TOTAL_COLS, TOTAL_ROWS};
use ambre_core::index::{Axis, Len};

/// A stored count, bounded so the frozen band leaves at least one line of
/// its axis to scroll in a grid of `total` lines. A value that is no whole
/// number of zero or more reads as zero.
fn read_count<A: Axis>(value: Option<LoroValue>, total: Len<A>) -> Len<A> {
    let Some(LoroValue::I64(count)) = value else {
        return Len::<A>::ZERO;
    };
    let count = u32::try_from(count.max(0)).unwrap_or(u32::MAX);
    Len::<A>::new(count).min(total.saturating_sub(Len::<A>::ONE))
}

impl FrozenPane {
    /// The pane cut to the grid: each band leaves one line of its axis to
    /// scroll.
    #[must_use]
    pub(crate) fn within_grid(self) -> Self {
        Self {
            rows: self.rows.min(TOTAL_ROWS.saturating_sub(Len::<Row>::ONE)),
            cols: self.cols.min(TOTAL_COLS.saturating_sub(Len::<Col>::ONE)),
        }
    }
}

impl TrameState {
    /// The map that holds the frozen pane of `sheet`.
    fn frozen_fields(&self, sheet: &Id<Sheet>) -> Fields<FrozenKey> {
        Fields::new(
            self.doc
                .get_map(SheetContainer::of(SheetRoot::Frozen, sheet).as_str()),
        )
    }

    /// The frozen pane `sheet` stores. An absent or unreadable key freezes
    /// nothing on its axis.
    #[must_use]
    pub(crate) fn frozen_pane(&self, sheet: &Id<Sheet>) -> FrozenPane {
        let fields = self.frozen_fields(sheet);
        FrozenPane {
            rows: read_count(fields.value(FrozenKey::Rows), TOTAL_ROWS),
            cols: read_count(fields.value(FrozenKey::Cols), TOTAL_COLS),
        }
    }

    /// The frozen pane `sheet` stores, read without adding its container to
    /// the document: a sheet that stores none freezes nothing.
    #[must_use]
    pub(crate) fn stored_frozen_pane(&self, sheet: &Id<Sheet>) -> FrozenPane {
        let name = SheetContainer::of(SheetRoot::Frozen, sheet);
        if self.doc.get_by_str_path(name.as_str()).is_some() {
            self.frozen_pane(sheet)
        } else {
            FrozenPane::NONE
        }
    }

    /// Run `intent` against the active cell of the active sheet
    /// (`TRAME-UI-029`).
    pub(super) fn freeze(&mut self, intent: FreezeIntent) -> TrameOutcome {
        let sheet = self.active_sheet.clone();
        let stored = self.frozen_pane(&sheet);
        let next = match intent {
            FreezeIntent::RowsThroughActive => FrozenPane {
                rows: Len::through(self.active.row),
                ..stored
            },
            FreezeIntent::ColsThroughActive => FrozenPane {
                cols: Len::through(self.active.col),
                ..stored
            },
            FreezeIntent::Clear => FrozenPane::NONE,
        };
        self.set_frozen_pane(&sheet, next)
    }

    /// Write `pane`, cut to the grid, into the frozen pane map of `sheet`,
    /// with no commit. Only the axes that change are written, and an axis
    /// that freezes nothing is deleted: absence is the value
    /// (`ambre-spec-trame-schema.md section 3`).
    pub(super) fn write_frozen_pane(&self, sheet: &Id<Sheet>, pane: FrozenPane) {
        let next = pane.within_grid();
        let stored = self.frozen_pane(sheet);
        // A Loro map refuses a write only on a detached handler. A root map
        // is never detached, so the result is dropped, as the page setup does.
        let fields = self.frozen_fields(sheet);
        let write = |key: FrozenKey, count: u32, before: u32| {
            if count == before {
                return;
            }
            let _ = if count == 0 {
                fields.delete(key)
            } else {
                fields.insert(key, i64::from(count))
            };
        };
        write(FrozenKey::Rows, next.rows.get(), stored.rows.get());
        write(FrozenKey::Cols, next.cols.get(), stored.cols.get());
    }

    /// Store `pane` as the frozen pane of `sheet`, cut to the grid. One
    /// commit, so one undo item.
    pub(super) fn set_frozen_pane(&mut self, sheet: &Id<Sheet>, pane: FrozenPane) -> TrameOutcome {
        let next = pane.within_grid();
        let stored = self.frozen_pane(sheet);
        if next == stored {
            return TrameOutcome::display_only(vec![]);
        }
        self.write_frozen_pane(sheet, next);
        self.doc.commit();
        let update = self.flush_delta();
        // The window re-fetches, and its answer carries the new pane. The
        // sheet list carries it to the freeze control of the panel.
        let display = if *sheet == self.active_sheet {
            vec![TrameEvent::DataReset, self.sheet_list_event()]
        } else {
            vec![]
        };
        TrameOutcome {
            display,
            update,
            ephemeral: None,
        }
    }
}

/// The unit tests of the frozen module.
#[cfg(test)]
#[path = "frozen_tests.rs"]
mod tests;
