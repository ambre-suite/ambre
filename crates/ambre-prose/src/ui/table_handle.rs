//! The handle at the top left corner of a table
//! (`features/ambre-spec-prose-table-configuration.md section 3`, the
//! selection).
//!
//! The handle shows while the table holds the caret, never on a hover alone
//! (`CHROME-183`). A press on it selects the whole table, as Select table
//! does (`PROSE-FEAT-446`). It stands outside the corner, so a press on the
//! first cell still lands in its text.
//!
//! The geometry is the column's: document pixels from the page's left edge
//! and from the top of the column, as the painter draws in.

use ambre_core::{Doc, Point, Px, View};
use ambre_draw::{Consumed, DrawSurface, Rect};

use crate::ui::cell_selection::CellPickKind;
use crate::ui::state::ProseUiState;
use crate::ui::walk::PagePalette;

/// The side of the handle, in screen pixels. It is the same at every zoom.
const HANDLE_SIDE: Px<View> = Px::<View>::new(12.0);

/// The gap between the handle and the corner of the table, in screen
/// pixels.
const HANDLE_GAP: Px<View> = Px::<View>::new(2.0);

impl ProseUiState {
    /// The box of the handle of the table that holds the caret, on the
    /// column. `None` when the caret is in no table the layout carries.
    pub(crate) fn table_handle(&self) -> Option<Rect> {
        let cursor = self.cursor?;
        let (table, shape, _, _) = self.cell_place(cursor.block_id)?;
        let index = self.flow_index(&table)?;
        let (page, piece) = self.flow_piece(index, Px::<Doc>::ZERO)?;
        let layout = &self.shaped.layout;
        let left = layout.margin_left + shape.col_x.iter().next().copied()?;
        let top = self.column.page_top_y(page) + layout.body_top() + piece.top - piece.run_top;
        let scale = f64::from(self.viewport.scale());
        let side = f64::from(HANDLE_SIDE.get()) / scale;
        let gap = f64::from(HANDLE_GAP.get()) / scale;
        let (x, y) = (f64::from(left.get()), f64::from(top.get()));
        Some(Rect::new(x - gap - side, y - gap - side, x - gap, y - gap))
    }

    /// A press on the handle selects the whole table and moves no caret
    /// (`PROSE-FEAT-446`).
    pub(crate) fn press_table_handle(&mut self, at: Point<Px<View>>) -> Consumed {
        let Some(handle) = self.table_handle() else {
            return Consumed::No;
        };
        let at = self.column_point(at);
        let (x, y) = (f64::from(at.x.get()), f64::from(at.y.get()));
        if x < handle.x0 || x > handle.x1 || y < handle.y0 || y > handle.y1 {
            return Consumed::No;
        }
        self.pick_cells(CellPickKind::Table);
        Consumed::Yes
    }

    /// Draw the handle over the pages, in the column's space.
    pub(crate) fn paint_table_handle<S: DrawSurface>(
        &self,
        surface: &mut S,
        palette: &PagePalette,
    ) {
        if let Some(handle) = self.table_handle() {
            surface.fill_rect(handle, palette.accent);
        }
    }
}

/// The unit tests of the `table_handle` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "table_handle_tests.rs"]
mod tests;
