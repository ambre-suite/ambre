// ambre-trame/src/ui/view/lifecycle.rs
// TrameView: the construction, the sends to the Logic thread, and what the
// chrome reads of the selection.

use super::*;
use ambre_bus::{Instant, PageLoad};
use ambre_canvas::BusyLevel;
use ambre_core::index::Pos;

impl TrameView {
    /// A view of `document_id` on a canvas of `canvas`, wired by `wiring`.
    /// The view reads time from the clock of `wiring`, never the browser's.
    pub fn new(
        document_id: Id<Document>,
        canvas: ambre_core::Size<ambre_core::Px<ambre_core::Surface>>,
        wiring: TrameWiring,
    ) -> Self {
        let TrameWiring {
            to_logic,
            from_logic,
            text_input,
            embedding,
            anchor,
            perf_pub,
            busy_pub,
            filter_open,
            list_open,
            theme_ctl,
            clock,
            #[cfg(target_arch = "wasm32")]
            signals,
        } = wiring;
        #[cfg(target_arch = "wasm32")]
        let TrameSignals {
            formula_ref,
            selection_ref,
            range_bar,
            object,
            sheet_setup,
            formula_text,
            formula_action,
            live_edit,
            sel_stats,
            ctx_scope,
            zoom: zoom_sig,
            look: look_sig,
            active_sheet,
            filter_active,
            place,
            find,
            view_cmd,
            dropped,
            cover,
            followed,
        } = signals;
        let (canvas_width, canvas_height) = (canvas.width, canvas.height);
        let theme = theme_ctl.get();

        // Focus the pipe up front so the keyboard works without a click. Park it
        // on the active cell so a first keystroke or IME opens there. Skipped for
        // an embedded child, which must not steal the caret from its host board.
        if embedding == ambre_canvas::Embedding::Standalone {
            text_input.name_content(ambre_canvas::ContentKind::Spreadsheet);
            text_input.focus();
        }

        Self {
            document_id,
            outbox: Outbox::new(to_logic),
            busy_pub,
            from_logic,
            state: TrameUiState::new(canvas_width, canvas_height),
            text_input,
            anchor,
            last_anchor: None,
            perf_pub,
            filter_open,
            list_open,
            #[cfg(target_arch = "wasm32")]
            sel_stats,
            #[cfg(target_arch = "wasm32")]
            ctx_scope,
            menu_scope: crate::ui::grid::CtxScope::default(),
            menu_key_at: None,
            theme_ctl,
            theme,
            #[cfg(target_arch = "wasm32")]
            formula_ref,
            #[cfg(target_arch = "wasm32")]
            selection_ref,
            #[cfg(target_arch = "wasm32")]
            range_bar,
            #[cfg(target_arch = "wasm32")]
            object_panel: object,
            #[cfg(target_arch = "wasm32")]
            sheet_setup,
            #[cfg(target_arch = "wasm32")]
            formula_text,
            formula: FormulaBar::default(),
            #[cfg(target_arch = "wasm32")]
            formula_action,
            #[cfg(target_arch = "wasm32")]
            live_edit,
            #[cfg(target_arch = "wasm32")]
            zoom_sig,
            #[cfg(target_arch = "wasm32")]
            look_sig,
            #[cfg(target_arch = "wasm32")]
            view_cmd,
            #[cfg(target_arch = "wasm32")]
            dropped,
            #[cfg(target_arch = "wasm32")]
            cover,
            #[cfg(target_arch = "wasm32")]
            active_sheet,
            #[cfg(target_arch = "wasm32")]
            filter_active,
            #[cfg(target_arch = "wasm32")]
            place,
            #[cfg(target_arch = "wasm32")]
            find,
            #[cfg(target_arch = "wasm32")]
            followed,
            editor: None,
            next_edit_session: ambre_bus::Token::FIRST,
            pending_commit: None,
            seed: None,
            lost_edits: Vec::new(),
            gone_session: None,
            layout: None,
            deferred_input: Vec::new(),
            editor_text_drag: false,
            edit_mode: EditMode::Edit,
            pick: None,
            offering: None,
            editor_field: None,
            selecting_drag: false,
            axis_drag: None,
            resize_drag: None,
            pending_column_fit: None,
            fill_drag: None,
            reorder_drag: None,
            hover_cursor: GridCursor::Unset,
            edit_dirty: false,
            caret_on: true,
            caret_drawn: None,
            last_blink: Instant::<PageLoad>::new(0.0),
            pending_input_mark: None,
            clock,
            text_pass: TextPass::WithText,
            draw_stats: DrawStats::default(),
            initial_viewport_sent: false,
            told_language: ambre_commands::Locale::En,
            window: WindowRead::Stale,
            stats_owed: false,
            pending_viewport: ViewportQueue::default(),
            fatal: false,
            needs_full: true,
            viewport_changed: false,
            data_dirty: false,
            prev_top_row: Pos::<Row>::ZERO,
            prev_left_col: Pos::<Col>::ZERO,
            scroll: Default::default(),
            drag_point: None,
            pointer: None,
            cut_pending: None,
            chart_held: None,
            copies: ambre_bus::KeptCopy::default(),
            picture_steps: Vec::new(),
        }
    }

    /// Send a lossy `TrameCommand` to the Logic thread: a request that changes
    /// nothing, over a state the screen already draws.
    ///
    /// Returns whether the command reached the queue. A full one drops it and
    /// nothing holds it. The caller MUST read this and either offer the request
    /// again next frame or undo what it drew for it (`BUS-024`).
    /// A caller that ignores it leaves the screen ahead of the document, which
    /// is the state `BUS-018` bans.
    ///
    /// The class carries only a command `TrameCommand::traffic` names lossy:
    /// `send_lossy` refuses any other (`BUS-023`), which owes
    /// `send_command_lossless`.
    ///
    /// Runs on the page's main thread, so it must never block.
    pub(crate) fn send_command_lossy(&self, cmd: TrameCommand) -> bool {
        if self.fatal {
            return false;
        }
        let msg = LogicCommand::App {
            document_id: self.document_id,
            command: cmd,
        };
        match self.outbox.send_lossy(msg) {
            LossyOutcome::Sent => true,
            LossyOutcome::Dropped => {
                tracing::warn!("Trame: UI->Logic channel full, the lossy request was dropped");
                false
            }
            LossyOutcome::Refused => {
                tracing::error!("Trame: a lossless command was offered to the lossy class");
                false
            }
            LossyOutcome::Disconnected => {
                tracing::error!("Trame: UI->Logic channel disconnected");
                false
            }
        }
    }

    /// Send a lossless `TrameCommand` to the Logic thread (edits, cell
    /// selection) through the outbox.
    ///
    /// On a full queue the outbox holds the command for a later frame
    /// (`BUS-011`), and the grid refuses input until the queue drains
    /// (`BUS-016`). `Ok(())` therefore means the command is on its way, not
    /// that it already left.
    ///
    /// `Err` is the command the outbox took nowhere. A caller that mirrors it
    /// into its own grid cache MUST read this and decline (`BUS-018`). A cell
    /// showing an edit the document never received hides the loss.
    ///
    /// Every `Err` is logged here, so no caller can drop a command in silence
    /// (`TRAME-UI-142`). The fatal latch logged its own cause once.
    pub(crate) fn send_command_lossless(&mut self, cmd: TrameCommand) -> Result<(), SendError> {
        if self.fatal {
            return Err(SendError::Disconnected);
        }
        let msg = LogicCommand::App {
            document_id: self.document_id,
            command: cmd,
        };
        match self.outbox.send(msg) {
            SendOutcome::Sent => Ok(()),
            SendOutcome::Held => {
                tracing::warn!("Trame: UI->Logic channel full, command held for a later frame");
                Ok(())
            }
            SendOutcome::Refused => {
                tracing::error!("Trame: the outbox is full, a lossless command was refused");
                Err(SendError::Refused)
            }
            // The shell tells the user (`BUS-050`).
            SendOutcome::ReadOnly => Err(SendError::Refused),
            SendOutcome::Disconnected => {
                tracing::error!("Trame: UI->Logic channel disconnected, a command was lost");
                Err(SendError::Disconnected)
            }
        }
    }

    /// Offer the held lossless commands to the queue, then publish the busy
    /// level the chrome shows and the input gate reads (`BUS-016`).
    ///
    /// Called from the frame hook.
    pub(crate) fn flush_outbox(&mut self) {
        if self.fatal {
            return;
        }
        if self.outbox.flush() == SendOutcome::Disconnected {
            self.signal_fatal(ambre_commands::tr!("UI->Logic channel disconnected"));
            return;
        }
        if self
            .busy_pub
            .publish(BusyLevel::from_busy(self.outbox.is_busy()))
            && !self.outbox.is_busy()
        {
            tracing::info!("Trame: the UI->Logic channel cleared, input resumes");
        }
    }

    /// Whether the grid is refusing input because the outbox holds a command.
    pub(crate) fn is_busy(&self) -> bool {
        self.outbox.is_busy()
    }

    /// Enter the inert fatal state: a worker thread is gone, so no command can
    /// be answered. Logged exactly once; the page may surface a fatal screen
    /// (see `ambre-spec-architecture.md`, `ARCH-008`).
    pub(crate) fn signal_fatal(&mut self, reason: &str) {
        if self.fatal {
            return;
        }
        self.fatal = true;
        tracing::error!("Trame: fatal -- {reason}; the UI is now inert");
        // Latch the canvas terminal screen. The page never waits on a
        // disconnection, which comes late. A panic latches through the hook,
        // and a failed Sync worker through its error event (`ARCH-014`).
        ambre_canvas::signal_fatal(reason);
    }

    /// Announce the active cell to screen readers via the live region (content
    /// a11y, 2.F): the cell reference plus its value, for example `"B2, 42"`. Called on
    /// every selection change so navigating the grid is audible, like a native
    /// spreadsheet.
    pub(crate) fn announce_active(&mut self) {
        let at = self.state.active_cell();
        let value = self.cell_seed(at);
        self.text_input.announce(&cell_announcement(at, &value));
        self.refresh_selection_stats();
    }

    /// Refresh the status-bar selection aggregates (`trame-status-bar`) after a
    /// selection change. A lone cell shows nothing, so we clear the signal
    /// locally. Any multi-cell selection asks the Logic thread (which holds every
    /// cell, not just the viewport) for the aggregates. The reply is a
    /// [`TrameEvent::SelectionStats`], mirrored into the signal by the launcher's
    /// event loop.
    ///
    /// The request is lossy, and a full queue drops it. The band is then
    /// cleared rather than left showing another selection's totals
    /// (`TRAME-UI-136`): an unanswered band reads as an absence, stale numbers
    /// as a fact. The refused request stays owed, and the frame offers it again
    /// until it leaves (`TRAME-UI-185`).
    pub(crate) fn refresh_selection_stats(&mut self) {
        let is_multi = self.state.selection.is_multi();
        let mut sent = false;
        if stats_band_clears(is_multi, || {
            sent = self.send_command_lossy(TrameCommand::RequestSelectionStats);
            sent
        }) {
            #[cfg(target_arch = "wasm32")]
            self.sel_stats.set(None);
        }
        self.stats_owed = is_multi && !sent;
    }

    /// Ask for the aggregates of the same selection on the next frame: the
    /// content under it changed (`TRAME-UI-251`). However many changes land in
    /// a frame, one request leaves. A lone cell shows nothing.
    pub(super) fn owe_selection_stats(&mut self) {
        self.stats_owed = self.state.selection.is_multi();
    }

    /// Tell the menu of the grid whether the sheet shown carries a filter.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn publish_filter(&self) {
        let shown = match self.state.filtered_col {
            Some(_) => crate::chrome::SheetFilter::Filtered,
            None => crate::chrome::SheetFilter::Unfiltered,
        };
        if self.filter_active.get_untracked() != shown {
            self.filter_active.set(shown);
        }
    }

    /// What the commands of the sheet depend on now (`CHROME-727`).
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn place(&self) -> crate::ui::why_off::Place {
        let selection = &self.state.selection;
        let live = selection.selected().every_cell();
        let sorted = (selection.rects()).fold(live, CellRect::union);
        crate::ui::why_off::Place {
            rows: live.row_count(),
            cols: live.col_count(),
            sorted: sorted.row_count(),
            merged: self.active_merge(),
            link: self.menu_link(),
            frozen: self.state.frozen,
            charts: self.state.floating.charts(),
            pictures: self.state.floating.pictures(),
            chart_cells: self.state.floating.chart_cells(),
        }
    }

    /// The reference of the whole selection, which the name box of the formula
    /// bar and the header of the context panel show (`TRAME-UI-091`). It names
    /// the live rectangle, such as `B2:D5`, whole lines, such as `B:B`, or the
    /// active cell alone.
    pub(crate) fn selection_ref(&self) -> crate::ui::panel::PanelSelection {
        let bounds = self.state.selection.selected().every_cell();
        let cells = ambre_core::Count::<ambre_core::Cells>::new(
            u64::from(bounds.row_count().get()) * u64::from(bounds.col_count().get()),
        );
        let reference = ambre_core::Validated::new(crate::ui::data_forms::a1(bounds));
        // The sizes the Size group reads, over every rectangle of the
        // selection (`CHROME-650`).
        let rects: Vec<_> = self.state.selection.rects().collect();
        let cols: Vec<_> = rects
            .iter()
            .map(|r| (r.top_left.col, r.bottom_right.col))
            .collect();
        let rows: Vec<_> = rects
            .iter()
            .map(|r| (r.top_left.row, r.bottom_right.row))
            .collect();
        crate::ui::panel::PanelSelection {
            reference,
            cells,
            insert_rows: crate::message::inserted_lines(bounds.rows(), crate::TOTAL_ROWS).len(),
            insert_cols: crate::message::inserted_lines(bounds.cols(), crate::TOTAL_COLS).len(),
            width: crate::ui::panel::size_reading(
                &self.state.col_widths,
                &cols,
                crate::ui::grid::COL_WIDTH,
            ),
            height: crate::ui::panel::size_reading(
                &self.state.row_heights,
                &rows,
                crate::ui::grid::ROW_HEIGHT,
            ),
            active: self.state.selection.active(),
        }
    }

    /// Where the range bar sits: the centre of the top edge of the selection
    /// in view pixels. `None` hides the bar: a lone cell, an open edit, a drag
    /// in progress, or a top row out of view (`CHROME-246`). A merged block
    /// spans two cells or more, so it shows the bar alone (`TRAME-UI-292`). A
    /// selected chart takes the bar for itself (`TRAME-UI-376`).
    #[cfg_attr(
        all(not(target_arch = "wasm32"), not(test)),
        expect(dead_code, reason = "the browser frame alone publishes it")
    )]
    pub(crate) fn range_bar_anchor(&self) -> Option<crate::ui::panel::RangeBarAnchor> {
        let bounds = self
            .state
            .expand_to_merges(self.state.selection.selected().every_cell());
        if self.state.floating.selected().is_some() {
            return self.chart_bar_anchor();
        }
        let dragging = self.selecting_drag
            || self.fill_drag.is_some()
            || self.axis_drag.is_some()
            || self.reorder_drag.is_some()
            || self.resize_drag.is_some();
        if bounds.is_single_cell() || self.editor.is_some() || dragging {
            return None;
        }
        let left = self.state.cell_pixel_rect(bounds.top_left)?;
        let right = self
            .state
            .cell_pixel_rect(CellPos::new(bounds.top_left.row, bounds.bottom_right.col))
            .unwrap_or(left);
        Some(crate::ui::panel::RangeBarAnchor {
            at: view_point(ambre_draw::Point::new(
                f64::midpoint(left.x0, right.x1),
                left.y0,
            )),
            over: crate::ui::panel::BarOver::Range,
            right: self.canvas_right(),
        })
    }

    /// The right side of the canvas, where the panel begins.
    pub(super) fn canvas_right(&self) -> ambre_core::Px<ambre_core::View> {
        let width = self.state.canvas_width.get();
        view_point(ambre_draw::Point::new(width, 0.0)).x
    }

    /// Recompute the active cell's on-screen anchor and publish it for the
    /// floating selection toolbar. The anchor is the centre of the cell's top
    /// edge in CSS px. It is `None` when the cell is scrolled out of the grid
    /// area. Cheap; called every frame so the toolbar tracks pans, but only
    /// forwarded to the chrome on change.
    pub(crate) fn publish_anchor(&mut self) {
        let next = self
            .state
            .cell_pixel_rect(self.state.active_cell())
            .map(|cell| view_point(ambre_draw::Point::new(cell.center().x, cell.y0)));
        if next != self.last_anchor {
            self.last_anchor = next;
            self.anchor.publish(next);
        }
    }

    /// Show the caret solid and restart its blink clock. Called on every edit
    /// interaction (typing, IME, caret motion). That is the one chokepoint where
    /// user input mutates the editor, so it also arms the input->caret latency
    /// probe.
    pub(crate) fn reset_blink(&mut self) {
        self.caret_on = true;
        let now = self.clock.now();
        self.last_blink = now;
        self.edit_dirty = true;
        // Arm the latency probe: timestamp now (~keydown), and drop a
        // `performance.mark` so the measure shows in the browser Performance panel.
        self.pending_input_mark = Some(now);
        performance_mark(PerfMark::Input);
    }
}

/// Whether the status band clears after a selection change, before any reply
/// (`TRAME-UI-136`).
///
/// A single-cell selection sends nothing and clears. A multi-cell one sends a
/// lossy request, and the band clears when that request did not reach the Logic
/// thread. No answer is coming, and the last selection's totals must not stay
/// up.
fn stats_band_clears(is_multi: bool, send: impl FnOnce() -> bool) -> bool {
    if is_multi { !send() } else { true }
}

/// The unit tests of the lifecycle module.
#[cfg(test)]
#[path = "lifecycle_tests.rs"]
mod tests;
