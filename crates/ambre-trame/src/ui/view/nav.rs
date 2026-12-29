//! TrameView: the cursor moves, the canvas cursor, the context menu, and the
//! arming and the preview of a resize drag.

use super::*;
use crate::message::Selected;
use ambre_commands::SelectionMode;
use ambre_core::index::{Delta, Pos};
use ambre_core::{Point, Px, StepDirection, View};

impl TrameView {
    /// Move the active cell by `dr` rows and `dc` columns. With `extend`
    /// (Shift held) the selection range grows instead of collapsing.
    pub(crate) fn nav_move(&mut self, dr: Delta<Row>, dc: Delta<Col>, extend: SelectionMode) {
        let mv = self.state.move_cursor(dr, dc, extend);
        self.apply_cursor_move(mv);
    }

    /// Go to the next cell of the row, or back with `Backward`, and keep the
    /// run of `Tab` (`TRAME-UI-384`).
    pub(super) fn step_tab(&mut self, way: StepDirection) {
        let run = self.state.selection.tab_run();
        let from = self.state.active_cell().col;
        let step = Delta::<Col>::new(match way {
            StepDirection::Forward => 1,
            StepDirection::Backward => -1,
        });
        self.nav_move(Delta::<Row>::ZERO, step, SelectionMode::Move);
        self.state.selection.go_on_tabbing(run, from);
    }

    /// Go to the row under, at the column the run of `Tab` began in when one
    /// goes on (`TRAME-UI-384`).
    pub(super) fn step_enter(&mut self) {
        let from = self.state.active_cell();
        let under = self
            .state
            .step_from(from, Delta::<Row>::new(1), Delta::<Col>::ZERO);
        let col = self.state.selection.tab_run().unwrap_or(under.col);
        self.nav_goto(CellPos::new(under.row, col), SelectionMode::Move);
    }

    /// Jump the active cell to absolute `at` (Home / End / Ctrl+Home /
    /// Ctrl+End). With `extend` the range grows to the target (Shift+End,
    /// Shift+Ctrl+End...).
    pub(crate) fn nav_goto(&mut self, at: CellPos, extend: SelectionMode) {
        let mv = self.state.move_to(at, extend);
        self.apply_cursor_move(mv);
    }

    /// Ask where the content ends, to go there at the answer.
    pub(super) fn ask_content_end(&mut self, within: crate::message::EndOf, mode: SelectionMode) {
        let from = self.state.selection.lead(mode);
        let ask = TrameCommand::RequestContentEnd { within, from, mode };
        if self.send_command_lossless(ask).is_err() {
            tracing::error!("Trame: the jump was refused, the cursor stays");
        }
    }

    /// Go to the end of the content. A cursor that moved since the key, or an
    /// editor opened since, keeps its place (`TRAME-UI-389`).
    pub(super) fn go_to_content_end(&mut self, from: CellPos, mode: SelectionMode, at: CellPos) {
        if self.editor.is_none() && self.state.selection.lead(mode) == from {
            self.nav_goto(at, mode);
        }
    }

    /// Build the active-cell report from the current selection, carrying the
    /// whole selection (`trame-selection`): the live rectangle's corners, the
    /// committed disjoint rectangles and the band kind. The Logic thread needs
    /// all of it to resolve the parameterless intents against every rectangle.
    pub(crate) fn set_active_cmd(&self) -> TrameCommand {
        self.state.selection.report()
    }

    /// Extend the live selection rectangle to `at` (Shift+click / drag),
    /// keeping the anchor, which stays the active cell (`TRAME-UI-030`). Logic
    /// and the pipe stay in sync via the same path as a plain selection.
    pub(crate) fn extend_cell(&mut self, at: CellPos) {
        if at == self.state.selection.corner {
            return;
        }
        self.state.select_extend(at);
        self.viewport_changed = true;
        if let Err(SendError::Refused) = self.send_command_lossless(self.set_active_cmd()) {
            tracing::error!("Trame: the outbox is full, the selection extend was dropped");
        }
        self.park_input_on(self.state.active_cell());
        self.announce_active();
    }

    /// Add `at` as a fresh disjoint range (Ctrl+click), committing the
    /// previous live rectangle. The new cell becomes active.
    pub(crate) fn disjoin_cell(&mut self, at: CellPos) {
        self.state.select_disjoint(at);
        self.viewport_changed = true;
        if let Err(SendError::Refused) = self.send_command_lossless(self.set_active_cmd()) {
            tracing::error!("Trame: the outbox is full, the disjoint select was dropped");
        }
        self.park_input_on(at);
        self.announce_active();
    }

    /// Forward a cursor move to Logic and keep the text pipe / a11y in sync.
    /// Shared by relative ([`nav_move`](Self::nav_move)) and absolute
    /// ([`nav_goto`](Self::nav_goto)) navigation. A `None` move (clamped at an
    /// edge / no change) is a no-op; the key map still consumes its key.
    pub(crate) fn apply_cursor_move(&mut self, mv: Option<CursorMove>) {
        self.viewport_changed = true;
        if let Some(mv) = mv {
            if let Err(SendError::Refused) = self.send_command_lossless(mv.active) {
                tracing::error!("Trame: the outbox is full, the cursor move was dropped");
            }
            if let Some(scroll) = mv.scroll {
                self.pending_viewport.coalesce(scroll);
            }
            self.park_input_on(self.state.active_cell());
            self.announce_active();
        }
    }

    /// Clear the used cells of the lines selected (`TRAME-UI-338`). The Logic
    /// thread knows them, and its answer names the cells to draw again.
    fn clear_lines(&mut self) {
        if self
            .send_command_lossless(TrameCommand::ClearSelection)
            .is_err()
        {
            tracing::error!("Trame: the clear was dropped, the cells keep their text");
            return;
        }
        self.announce_active();
    }

    /// Clear every selected cell's content (Delete / Backspace in navigation
    /// mode). Forwards one `SetCellsBatch` of empty texts, then empties the
    /// local cache. A refused send leaves the cache as it was (`BUS-018`).
    pub(crate) fn clear_active_cell(&mut self) {
        let Some(cells) = self.state.selection.selected_cells() else {
            self.clear_lines();
            return;
        };
        // One batch command so the whole clear is a single undo item.
        let batch = cells.iter().map(|&at| (at, String::new())).collect();
        if self
            .send_command_lossless(TrameCommand::SetCellsBatch { cells: batch })
            .is_err()
        {
            tracing::error!("Trame: the cell clear was dropped, the cells keep their text");
            return;
        }
        for &at in &cells {
            self.state.set_cell_text(at, String::new());
        }
        self.needs_full = true;
        self.announce_active();
    }

    /// Set `cursor` on `#ambre-canvas` (`trame-resize`, `trame-autofill`);
    /// [`GridCursor::Unset`] resets it. No-op off-wasm.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn set_cursor(&self, cursor: GridCursor) {
        use wasm_bindgen::JsCast;
        if let Some(el) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("ambre-canvas"))
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = el.style().set_property("cursor", cursor.css());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn set_cursor(&self, _cursor: GridCursor) {}

    /// Publish the surface the latest right-click landed on so the launcher picks
    /// the cell vs header menu layout (`trame-context-menu`). Only re-writes
    /// the signal on a change (cheap). Off-wasm only the field is written.
    pub(crate) fn set_ctx_scope(&mut self, scope: crate::ui::grid::CtxScope) {
        self.publish_menu(scope, None);
    }

    /// Publish the scope of the menu, and the point a key named for it or
    /// `None` for a pointer. Off-wasm only the fields are written.
    pub(super) fn publish_menu(
        &mut self,
        scope: crate::ui::grid::CtxScope,
        keyed: Option<Point<Px<View>>>,
    ) {
        self.menu_scope = scope;
        if keyed.is_some() {
            self.menu_key_at = keyed;
        }
        #[cfg(target_arch = "wasm32")]
        {
            // A cell menu offers what the link of the active cell allows.
            let link = match scope {
                crate::ui::grid::CtxScope::Cell => self.menu_link(),
                _ => crate::ui::grid::MenuLink::None,
            };
            let next = crate::ui::grid::MenuScope {
                scope,
                keyed,
                link,
                merged: self.active_merge(),
            };
            // A key writes on every press, so a second press opens the menu again.
            if keyed.is_some() || self.ctx_scope.get_untracked() != next {
                self.ctx_scope.set(next);
            }
        }
    }

    /// Whether the active cell is part of a merged block.
    #[cfg_attr(
        all(not(target_arch = "wasm32"), not(test)),
        expect(dead_code, reason = "the browser menu alone reads it")
    )]
    pub(super) fn active_merge(&self) -> crate::message::Merge {
        let block = self.state.merge_master_at(self.state.active_cell());
        ambre_core::Flag::from_bool(block.is_some())
    }

    /// Open the context menu from a key, over the selection as it stands
    /// (`TRAME-UI-188`). A key names no target, so the selection stays. Its
    /// shape picks the scope: a band of columns or of rows takes the menu of
    /// its header. The view then names the point of the menu itself.
    pub(super) fn open_menu_from_keys(&mut self) {
        use crate::ui::grid::{CtxScope, SelKind};
        let scope = match self.state.selection.kind {
            SelKind::Cells => CtxScope::Cell,
            SelKind::Cols => CtxScope::Column,
            SelKind::Rows => CtxScope::Row,
        };
        let at = self.keyboard_menu_anchor();
        self.publish_menu(scope, Some(at));
    }

    /// Where a key opens the context menu, on the canvas (`TRAME-UI-189`).
    /// It is beside the selection, as the mockup places it (`CHROME-357`).
    /// It lies past the right edge of the selected range, by the gap of the
    /// mockup, at the top of the range. The point is held inside the grid area, so
    /// the menu never opens over a header strip.
    fn keyboard_menu_anchor(&self) -> Point<Px<View>> {
        let s = &self.state;
        // A band of rows reaches the far edge: the menu stays by its header.
        let range = match s.selection.selected() {
            Selected::Rows(_) => CellRect::cell(s.selection.active()),
            taken => s.expand_to_merges(taken.every_cell()),
        };
        let (first, last) = (range.top_left, range.bottom_right);
        // The edges hold for a range scrolled out of the grid area too. The
        // clamp then pins the menu at the edge the range lies past.
        let right = s.col_x(last.col) + s.col_width_of(last.col);
        self.menu_beside(right, s.row_y(first.row))
    }

    /// The point past the edge `right` of what is selected, at its `top`, held
    /// inside the grid area.
    pub(super) fn menu_beside(
        &self,
        right: Px<ambre_core::Surface>,
        top: Px<ambre_core::Surface>,
    ) -> Point<Px<View>> {
        let s = &self.state;
        // A grid pixel is a view pixel: the grid fills the canvas.
        let gap = Px::<ambre_core::Surface>::new(f64::from(ambre_commands::shared::MENU_GAP.get()));
        let x = (right + gap).clamp(s.header_w(), s.canvas_width.max(s.header_w()));
        let y = top.clamp(s.header_h(), s.grid_bottom());
        super::view_point(ambre_draw::Point::new(x.get(), y.get()))
    }

    /// Arm a column resize from a press on column `c`'s right border. Shows the
    /// live vertical guide at the pointer x.
    pub(crate) fn arm_col_resize(&mut self, c: Pos<Col>, x: Px<View>) {
        self.resize_drag = Some(HeaderHit::ColBorder(c));
        self.state.resize_preview = Some(crate::ui::grid::ResizePreview::Col(
            crate::ui::grid::on_grid(x),
        ));
        self.set_cursor(GridCursor::ColResize);
        self.edit_dirty = true;
    }

    /// Arm a row resize from a press on row `r`'s bottom border.
    pub(crate) fn arm_row_resize(&mut self, r: Pos<Row>, y: Px<View>) {
        self.resize_drag = Some(HeaderHit::RowBorder(r));
        self.state.resize_preview = Some(crate::ui::grid::ResizePreview::Row(
            crate::ui::grid::on_grid(y),
        ));
        self.set_cursor(GridCursor::RowResize);
        self.edit_dirty = true;
    }

    /// Move the live resize guide to the pointer, clamped so the dragged
    /// column/row stays inside the size range the Logic thread stores
    /// (`TRAME-UI-181`). The guide then never jumps at the confirmation.
    pub(crate) fn update_resize_preview(&mut self, at: Point<Px<View>>) {
        let (x, y) = (
            crate::ui::grid::on_grid(at.x),
            crate::ui::grid::on_grid(at.y),
        );
        match self.resize_drag {
            Some(HeaderHit::ColBorder(c)) => {
                // The guide is in logical px, so each bound is the base size
                // scaled by the current zoom.
                let left = self.state.col_x(c);
                let min_x = left + self.state.scaled(crate::ui::grid::MIN_COL_WIDTH);
                let max_x = left + self.state.scaled(crate::ui::grid::MAX_COL_WIDTH);
                self.state.resize_preview =
                    Some(crate::ui::grid::ResizePreview::Col(x.clamp(min_x, max_x)));
            }
            Some(HeaderHit::RowBorder(r)) => {
                let top = self.state.row_y(r);
                let min_y = top + self.state.scaled(crate::ui::grid::MIN_ROW_HEIGHT);
                let max_y = top + self.state.scaled(crate::ui::grid::MAX_ROW_HEIGHT);
                self.state.resize_preview =
                    Some(crate::ui::grid::ResizePreview::Row(y.clamp(min_y, max_y)));
            }
            _ => {}
        }
        self.edit_dirty = true;
    }

    /// Finish a resize drag: emit `ResizeCol` / `ResizeRow` for the new size and
    /// clear the guide. When the dragged column/row is part of a whole-axis
    /// selection, the size is applied to every band in the selection (`trame-resize`).
    pub(crate) fn end_resize_drag(&mut self) {
        let drag = self.resize_drag.take();
        let preview = self.state.resize_preview.take();
        self.set_cursor(GridCursor::Unset);
        self.edit_dirty = true;
        let (Some(drag), Some(preview)) = (drag, preview) else {
            return;
        };
        match (drag, preview) {
            (HeaderHit::ColBorder(c), crate::ui::grid::ResizePreview::Col(px)) => {
                // The guide is in logical (zoomed) px; the stored width is BASE
                // px (zoom-independent content). Divide the on-screen extent
                // back out by the zoom before persisting.
                let width = self.state.unscaled(px - self.state.col_x(c)).clamp(
                    crate::ui::grid::MIN_COL_WIDTH,
                    crate::ui::grid::MAX_COL_WIDTH,
                );
                for col in self.resize_target_cols(c) {
                    self.send_resize_col(col, width);
                }
            }
            (HeaderHit::RowBorder(r), crate::ui::grid::ResizePreview::Row(py)) => {
                let height = self.state.unscaled(py - self.state.row_y(r)).clamp(
                    crate::ui::grid::MIN_ROW_HEIGHT,
                    crate::ui::grid::MAX_ROW_HEIGHT,
                );
                for row in self.resize_target_rows(r) {
                    self.send_resize_row(row, height);
                }
            }
            _ => {}
        }
    }
}
