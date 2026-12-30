// ambre-trame/src/ui/view/frame.rs
// TrameView: document binding, per-frame update and paint.

use super::*;
use ambre_core::StepDirection;
use ambre_core::index::Pos;
use ambre_core::{FracMs, Instant, PageLoad, TimeSpan};
#[cfg(target_arch = "wasm32")]
use leptos::prelude::WithUntracked as _;

impl TrameView {
    /// Swap the active document in place (SPA route change). Drop every
    /// document-scoped field back to its `new()` value, preserving the shared,
    /// route-independent plumbing (queues, text pipe, anchor, theme) and the
    /// current canvas size. Then force a full repaint and a fresh initial
    /// viewport fetch for the new document. No-op if already current.
    pub fn set_document(&mut self, document_id: Id<Document>) {
        if self.document_id == document_id {
            return;
        }
        // A commit the bar asked for belongs to the document that leaves. A
        // text typed with no commit goes with its editor.
        self.serve_formula_bar();
        self.show_formula_text(String::new());
        self.document_id = document_id;
        self.state = TrameUiState::new(self.state.canvas_width, self.state.canvas_height);
        self.editor = None;
        self.pick = None;
        self.offering = None;
        self.editor_field = None;
        self.seed = None;
        self.lost_edits.clear();
        self.gone_session = None;
        self.layout = None;
        self.edit_dirty = false;
        self.initial_viewport_sent = false;
        self.window = WindowRead::Stale;
        self.stats_owed = false;
        self.pending_viewport = ViewportQueue::default();
        self.needs_full = true;
        self.viewport_changed = false;
        self.data_dirty = false;
        self.prev_top_row = Pos::<Row>::ZERO;
        self.prev_left_col = Pos::<Col>::ZERO;
        self.cut_pending = None;
        self.chart_held = None;
        // Retract any floating-toolbar anchor from the previous document.
        self.last_anchor = None;
        self.anchor.publish(None);
    }

    /// Whether the grid shows the content of its document (`CHROME-673`).
    pub fn shows_content(&self) -> bool {
        self.window == WindowRead::Current
    }

    /// The Logic thread now holds the document: the shell sent its open. A
    /// fetch the view sent before that reached no live document, and the
    /// Logic thread dropped it. Every later change would then name a version
    /// the view never saw served. So the first fetch goes again on the next
    /// frame, after the open.
    pub fn document_opened(&mut self) {
        self.initial_viewport_sent = false;
    }

    /// Take the answers of the Logic thread, and publish what the reasons of a
    /// command read. A frame begins with it, and behind a modal nothing else runs
    /// (`CANVAS-119`). So no gesture moves on, no caret blinks and no editor
    /// opens before the modal closes.
    pub fn hear(&mut self) {
        // Offer the held commands to the queue first: the Logic thread drained
        // while the frame was out. The grid stays busy for as long as one
        // command waits (`BUS-011`, `BUS-016`).
        self.flush_outbox();
        // Drain every queued UiEvent without blocking. A `Disconnected` error
        // means the Logic thread is gone (panic=abort or shutdown). There is
        // no recovery, so flip to the fatal state instead of silently looping.
        loop {
            match self.from_logic.try_recv() {
                // Single entry point for every Trame logic message: an exhaustive
                // dispatcher (`dispatch_trame`) decides the canvas-side reaction.
                // The chrome side (toasts / toolbar / command store) consumes the
                // same event in the switchboard; the two never overlap.
                Ok(UiEvent::Viewport { event, .. } | UiEvent::Presence { event, .. }) => {
                    self.dispatch_trame(event);
                }
                Ok(UiEvent::FatalError { cause }) => {
                    self.signal_fatal(ambre_commands::failure::fatal(cause))
                }
                // Other UiEvent variants (session, CRUD, channels...) are not yet
                // consumed by the Trame view; ignore them for now.
                Ok(_) => {}
                Err(ambre_bus::conduit::TryRecvError::Empty) => break,
                Err(ambre_bus::conduit::TryRecvError::Disconnected) => {
                    self.signal_fatal(ambre_commands::tr!("Logic thread disconnected"));
                    break;
                }
            }
        }
        self.publish_place();
    }

    /// Publish what the reasons of a command read, on a change alone.
    fn publish_place(&self) {
        #[cfg(target_arch = "wasm32")]
        {
            let place = self.place();
            if self.place.get_untracked() != place {
                self.place.set(place);
            }
        }
    }

    pub fn update(&mut self) {
        self.hear();
        self.reopen_lost_edit();

        // Apply the latest grid zoom selected in the status-bar menu
        // (`trame-status-bar`). `set_zoom` is a no-op when unchanged; on a change it
        // queues the viewport re-request flushed just below. The signal is
        // shared with Toile, whose range is wider. The grid writes its own
        // clamp back, so the chip reads the zoom the grid shows.
        self.drain_view_command();
        // The look the two toggles of the status bar ask for (`CHROME-276`).
        #[cfg(target_arch = "wasm32")]
        {
            let look = self.look_sig.get_untracked();
            self.set_look(look);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let asked = self.zoom_sig.get_untracked();
            self.set_zoom(asked);
            let shown = self.state.zoom;
            if shown != asked {
                self.zoom_sig.set(shown);
            }
        }

        // Advance any touchpad momentum coast before the viewport flush, so the
        // ScrollViewport it produces ships this same frame.
        self.step_momentum();
        self.step_edge_scroll();

        // The first fetch of the document joins the coalescing queue, so it
        // takes the same re-offer as every other one. Sent and forgotten, a full
        // queue on the opening frame would leave the grid empty for good.
        if !self.initial_viewport_sent {
            self.initial_viewport_sent = true;
            // The Logic thread keeps the lines this view shows from here on
            // (`TRAME-UI-282`).
            if self
                .send_command_lossless(TrameCommand::Shows {
                    layout: self.layout,
                })
                .is_err()
            {
                tracing::error!("Trame: the outbox is full, the shown lines were not reported");
            }
            self.told_language = ambre_commands::Locale::En;
            self.needs_full = true;
            self.pending_viewport
                .coalesce(self.state.scroll_viewport_cmd());
        }

        // The words of a pivot table are written on the Logic thread, in the
        // language the page shows now.
        let language = ambre_commands::shown_locale();
        if self.told_language != language
            && self
                .send_command_lossless(TrameCommand::SetLanguage { language })
                .is_ok()
        {
            self.told_language = language;
        }

        // Flush the coalesced viewport request: at most one ScrollViewport per
        // frame, regardless of how many arrow keys fired since the last frame
        // (`BUS-012`). A full queue drops it, and the request goes back in the
        // queue for the next frame (`BUS-024`).
        if let Some(pending) = self.pending_viewport.take()
            && !self.send_command_lossy(pending.command().clone())
        {
            self.pending_viewport.re_offer(pending);
        }

        // A selection-statistics request the queue refused is offered again
        // until it leaves, so the band fills with no new selection change
        // (`TRAME-UI-185`, `BUS-024`).
        if self.stats_owed && self.send_command_lossy(TrameCommand::RequestSelectionStats) {
            self.stats_owed = false;
        }

        self.take_dropped();
        self.want_pictures();
        // Pick up a theme switch (chrome toggled it): repaint everything with
        // the new palette.
        let theme = self.theme_ctl.get();
        if theme != self.theme {
            self.theme = theme;
            self.needs_full = true;
        }

        // Keep the floating selection toolbar glued to the active cell as the
        // viewport pans (published on change only).
        self.publish_anchor();

        self.sync_pipe_typing();

        // Caret blink: while editing, flip the phase every half-period and dirty
        // the overlay so it redraws. Costs one overlay redraw per ~530 ms; idle
        // (non-editing) frames never touch it.
        if self.editor.is_some() {
            let now = self.clock.now();
            if now - self.last_blink >= BLINK_PERIOD {
                self.caret_on = !self.caret_on;
                self.last_blink = now;
                self.edit_dirty = true;
            }
        }

        // A name that stood its time leaves the frame alone (`TRAME-UI-414`).
        // While a clipboard marquee is active, dirty the overlay each frame so
        // the dashes crawl (`trame-clipboard`). Cleared on Escape / next copy.
        if self.state.colleagues.names_ended(self.clock.now())
            || self.state.clipboard_anchor.is_some()
        {
            self.edit_dirty = true;
        }

        // Sync the HTML formula bar with the grid (`trame-cell-editing`).
        self.exchange_formula_bar();
        #[cfg(target_arch = "wasm32")]
        {
            if self.formula_ref.get_untracked() != self.formula.reference {
                self.formula_ref.set(self.formula.reference.clone());
            }
            let selection = self.selection_ref();
            if self.selection_ref.get_untracked() != selection {
                self.selection_ref.set(selection);
            }
            self.publish_place();
            let bar = self.range_bar_anchor();
            if self.range_bar.get_untracked() != bar {
                self.range_bar.set(bar);
            }
            if self.state.floating.take_news() == crate::ui::floating::PanelNews::Waiting {
                let object = self.object_shown();
                if self.object_panel.with_untracked(|shown| *shown != object) {
                    self.object_panel.set(object);
                }
            }
        }
    }

    pub fn plan_repaint(
        &mut self,
        _now: Instant<PageLoad>,
        hud_tick: ambre_canvas::HudTick,
    ) -> RepaintPlan {
        // Formatting lives per-cell in the persistent cell layer, so a cursor
        // move needs no special repaint -- the cells keep their runs as they
        // shift. Only a CellFormat event (handled in `update`) dirties content.
        let any_dirty = self.needs_full
            || self.viewport_changed
            || self.data_dirty
            || self.edit_dirty
            || hud_tick == ambre_canvas::HudTick::Due;

        let (content, content_strip): (ContentRepaint, Option<Rect>) = if self.needs_full {
            (ContentRepaint::Full, None)
        } else if self.viewport_changed {
            let dr = (self.state.top_row - self.prev_top_row).get();
            let dc = (self.state.left_col - self.prev_left_col).get();
            if dr == 0 && dc == 0 {
                // Cursor moved within the viewport without scrolling. If data
                // also arrived the visible content need a refresh; otherwise the
                // content offscreen is still valid (the border is in the overlay).
                if self.data_dirty {
                    (ContentRepaint::Full, None)
                } else {
                    (ContentRepaint::Reuse, None)
                }
            } else if dr != 0 && dc != 0 {
                // Diagonal scroll would need an L-shaped strip; go full.
                (ContentRepaint::Full, None)
            } else if !self.state.col_widths.is_empty()
                || !self.state.row_heights.is_empty()
                || !self.state.frozen.is_none()
            {
                // A frozen band stays where it is while the rest shifts, so a
                // blit of the whole layer would move it too (`TRAME-UI-192`).
                // The blit-scroll shift below assumes uniform metrics: moving `dr`
                // rows shifts the content by `dr * ROW_HEIGHT`. With any resized
                // axis (`trame-resize`) that pixel distance is wrong, so repaint fully
                // rather than tear. Resized axes are rare; the cost is bounded.
                (ContentRepaint::Full, None)
            } else {
                // One whole-cell step is the base metric scaled by the grid zoom.
                let dy_px = (-(dr as f64) * f64::from(ROW_HEIGHT.get()) * self.state.zoom.get())
                    .round() as i32;
                let dx_px = (-(dc as f64) * f64::from(COL_WIDTH.get()) * self.state.zoom.get())
                    .round() as i32;
                let w = self.state.canvas_width.get();
                // Bottom edge of the cell area (now the full canvas: the sheet-tab
                // strip moved to DOM chrome, so it no longer reserves a band here).
                let h = self.state.grid_bottom().get();
                // Top of the scrollable cell area: below the formula bar band
                // (`trame-cell-editing`) and the column-header strip.
                let hh = self.state.header_h().get();
                // If the scroll exceeds the viewport, nothing useful to shift.
                let abs_dx = dx_px.unsigned_abs();
                let abs_dy = dy_px.unsigned_abs();
                if abs_dx as f64 >= w || abs_dy as f64 >= h {
                    (ContentRepaint::Full, None)
                } else {
                    // Strip = the area of the destination offscreen exposed by
                    // the shift, restricted to the cell area.
                    let hw = self.state.header_w().get();
                    let strip = if dy_px > 0 {
                        Rect::new(hw, hh, w, hh + dy_px as f64)
                    } else if dy_px < 0 {
                        Rect::new(hw, h + dy_px as f64, w, h)
                    } else if dx_px > 0 {
                        Rect::new(hw, hh, hw + dx_px as f64, h)
                    } else {
                        Rect::new(w + dx_px as f64, hh, w, h)
                    };
                    (
                        ContentRepaint::Scroll {
                            dx: ambre_core::Px::<ambre_core::View>::new(dx_px as f32),
                            dy: ambre_core::Px::<ambre_core::View>::new(dy_px as f32),
                        },
                        Some(strip),
                    )
                }
            }
        } else if self.data_dirty {
            // Data arrived without scroll/cursor movement: repaint so the freshly
            // cached text shows up.
            (ContentRepaint::Full, None)
        } else {
            (ContentRepaint::Reuse, None)
        };

        let overlay = if any_dirty {
            LayerRepaint::Redraw
        } else {
            LayerRepaint::Reuse
        };

        // Consume the per-frame flags.
        self.needs_full = false;
        self.viewport_changed = false;
        self.data_dirty = false;
        self.edit_dirty = false;
        self.prev_top_row = self.state.top_row;
        self.prev_left_col = self.state.left_col;

        // When the content layer is reused the renderer won't run; zero its HUD
        // sub-phase timings so they read 0 instead of stale values.
        if matches!(content, ContentRepaint::Reuse) {
            self.draw_stats.background = TimeSpan::<FracMs>::ZERO;
            self.draw_stats.cells = TimeSpan::<FracMs>::ZERO;
            self.draw_stats.cells_drawn = ambre_core::Count::<ambre_canvas::CellsDrawn>::ZERO;
        }

        RepaintPlan {
            content,
            content_strip,
            overlay,
            backdrop: self.theme.palette().content_bg,
        }
    }

    pub fn paint_content<S: DrawSurface>(
        &mut self,
        surface: &mut S,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
        strip: Option<Rect>,
    ) {
        // Resolve a pending column auto-fit now that the font context is in hand
        // (`trame-resize`): measure the column's cells and emit a resize.
        if let Some((col, cells)) = self.pending_column_fit.take() {
            let width = super::interact::fit_column_width(&cells, font_cx, text_cache);
            self.send_resize_col(col, width);
        }
        renderer::draw_cells(
            surface,
            &self.state,
            self.theme.palette(),
            TextPen {
                font_cx,
                cache: text_cache,
                pass: self.text_pass,
            },
            strip,
            &*self.clock,
            &mut self.draw_stats,
        );
        self.state.lay_floating(font_cx, text_cache);
        renderer::draw_floating(surface, &self.state, self.theme, strip);
    }

    pub fn paint_overlay<S: DrawSurface>(
        &mut self,
        surface: &mut S,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
        stats: &FrameStats,
    ) {
        // The buffer is final once its queued edits ran, before anything over
        // the grid is drawn: the frames of the references follow it.
        self.editor_field = self.editor.as_mut().and_then(|editor| {
            renderer::lay_edit(&self.state, self.theme.palette(), editor, font_cx)
        });
        self.read_references(font_cx);

        renderer::draw_overlay(
            surface,
            &self.state,
            self.theme.palette(),
            TextPen {
                font_cx,
                cache: text_cache,
                pass: self.text_pass,
            },
            &*self.clock,
            &mut self.draw_stats,
        );

        if self.editor.is_none() {
            renderer::draw_fill_handle(surface, &self.state, self.theme.palette());
        }
        renderer::draw_references(
            surface,
            &self.state,
            self.theme.palette(),
            self.theme.chrome_palette(),
        );
        self.state
            .draw_mark_tip(surface, &renderer::chart_inks(self.theme), font_cx);

        // Publish the per-frame perf snapshot to the DOM status bar (the HUD no
        // longer paints on the wgpu overlay). Merge the driver timings (`stats`)
        // with the view's sub-phase breakdown and the glyph-cache misses.
        self.perf_pub.publish(PerfSnapshot {
            fps: stats.fps,
            frame: stats.frame,
            drain: stats.drain,
            draw: stats.draw,
            gpu: stats.gpu,
            background: self.draw_stats.background,
            cells: self.draw_stats.cells,
            headers: self.draw_stats.headers,
            cells_drawn: self.draw_stats.cells_drawn,
            input_latency: self.draw_stats.input_latency,
            glyph_misses: text_cache.frame_misses,
        });

        // The in-cell edit field sits above everything (after the active border).
        // `lay_edit` ran the queued intents above (a FontContext is live here).
        // That is why a deferred commit is resolved below, not in the key
        // handler.
        self.caret_drawn = None;
        if let Some(editor) = &mut self.editor {
            let caret = self.editor_field.and_then(|field| {
                renderer::draw_edit(
                    surface,
                    &self.state,
                    self.theme.palette(),
                    editor,
                    field,
                    ambre_canvas::Caret::shown_if(self.caret_on),
                )
            });
            // The pipe leaves the cell's corner for the caret inside it, so
            // the IME popup follows the text being typed (`CHROME-007`).
            if let Some(caret) = caret {
                let height =
                    ambre_core::Px::<ambre_core::View>::new(caret.height().max(1.0) as f32);
                self.text_input
                    .set_caret(view_point(caret.origin()), height);
            }
            self.caret_drawn = caret;

            // The caret was just drawn: close the input->caret latency probe.
            // Measured at CPU-paint completion (one GPU submit, ~0.5-1 ms, still
            // ahead). The `performance.measure` lands in the browser Performance
            // panel; the duration also feeds the HUD (`inlat`). A 10 KB paste
            // travels the same Text path, so it is covered too.
            if let Some(t0) = self.pending_input_mark.take() {
                self.draw_stats.input_latency = self.clock.now() - t0;
                performance_measure(PerfMeasure::InputToCaret);
            }
        }

        self.settle_stale_seed();

        // Resolve a deferred cell-edit commit now that the flush applied every
        // queued edit (grid Enter / Tab / Up / Down / click-outside / Ctrl+Enter).
        if let Some(pc) = self.pending_commit.take() {
            match pc {
                PendingCommit::Fill => self.commit_edit_filled(),
                PendingCommit::Stay => self.commit_edit(),
                PendingCommit::Enter | PendingCommit::Tab | PendingCommit::Nav(..) => {
                    self.commit_edit();
                    // An editor whose cell is gone stays where it is.
                    if !self.is_editing() {
                        match pc {
                            PendingCommit::Enter => self.step_enter(),
                            PendingCommit::Tab => self.step_tab(StepDirection::Forward),
                            PendingCommit::Nav(dr, dc) => {
                                self.nav_move(dr, dc, ambre_commands::SelectionMode::Move);
                            }
                            PendingCommit::Fill | PendingCommit::Stay => {}
                        }
                    }
                }
            }
        }
        // What was typed behind the commit now reaches the cell the commit
        // moved to. A committing chord among it defers the rest again.
        if self.pending_commit.is_none() {
            for ev in std::mem::take(&mut self.deferred_input) {
                let _ = self.handle_input(&ev);
            }
        }
    }

    /// The canvas now lays out at `size` logical pixels (`CANVAS-044`).
    pub fn resize(&mut self, size: ambre_core::Size<ambre_core::Px<ambre_core::CanvasCss>>) {
        self.state
            .resize(size.width.surface_length(), size.height.surface_length());
        // The host also calls here once a face arrives (`CHART-061`).
        self.state.floating.forget_drawings();
        self.needs_full = true;
    }

    /// Set the grid zoom factor (`1.0` = 100%); scales cells, header strips and
    /// the cell font together (`trame-status-bar`). A no-op when unchanged. On a
    /// real change the visible range shifts, so we request the new viewport and
    /// force a full repaint. Pure local view state -- never synced.
    pub fn set_zoom(&mut self, zoom: ambre_core::Scale<ambre_core::Doc, ambre_core::View>) -> bool {
        if !self.state.set_zoom(zoom) {
            return false;
        }
        self.needs_full = true;
        self.viewport_changed = true;
        self.pending_viewport
            .coalesce(self.state.scroll_viewport_cmd());
        true
    }

    /// Show or hide the separators and the header strips (`CHROME-276`). A
    /// no-op when unchanged. A change of the strips moves every cell, so the
    /// view repaints whole and asks for the viewport again. View state alone:
    /// no command reaches the Logic thread for it.
    pub fn set_look(&mut self, look: crate::ui::grid::GridLook) -> bool {
        if !self.state.set_look(look) {
            return false;
        }
        self.needs_full = true;
        self.viewport_changed = true;
        self.pending_viewport
            .coalesce(self.state.scroll_viewport_cmd());
        true
    }

    /// Step the zoom along the one ladder, or back to one (`ZOOM-004`,
    /// `ZOOM-005`). The chip's signal takes the new factor too, so the next
    /// frame does not pull the grid back to the factor the chip held.
    pub fn step_zoom(&mut self, step: ambre_core::ZoomStep) -> bool {
        let next = self.state.zoom_engine().step(step).factor();
        #[cfg(target_arch = "wasm32")]
        self.zoom_sig.set(next);
        self.set_zoom(next)
    }

    /// Zoom about a point of the canvas, through the one engine
    /// (`ZOOM-003`). The chip's signal takes the new factor, as for a step.
    pub fn zoom_about(
        &mut self,
        asked: ambre_core::Scale<ambre_core::Doc, ambre_core::View>,
        at: ambre_core::Point<ambre_core::Px<ambre_core::View>>,
    ) -> bool {
        if !self.state.zoom_about(asked, at) {
            return false;
        }
        #[cfg(target_arch = "wasm32")]
        self.zoom_sig.set(self.state.zoom);
        self.needs_full = true;
        self.viewport_changed = true;
        self.pending_viewport
            .coalesce(self.state.scroll_viewport_cmd());
        true
    }

    /// Perform a command the grid view owns. A zoom to the selection frames
    /// it (`ZOOM-007`). The function of the creation bar opens the editor of
    /// the active cell on the sign of a formula (`CHROME-255`). A jump goes to
    /// the edge of its block (`TRAME-UI-397`). Open link follows the link of the active cell. Any other id does nothing.
    pub fn run_view_command(&mut self, id: ambre_core::StaticKey<ambre_core::Commands>) {
        if self.run_chart_command(id).is_yes() {
            return;
        }
        if let Some((toward, mode)) = crate::ui::block_jumps::of_command(id) {
            self.ask_content_end(crate::message::EndOf::Block(toward), mode);
        } else if id == crate::ui::commands::ZOOM_TO_SELECTION {
            self.zoom_to_selection();
        } else if id == crate::ui::commands::INSERT_FUNCTION {
            self.insert_function();
        } else if id == crate::ui::commands::OPEN_LINK
            && let Some(url) = self.link_of(self.state.selection.anchor)
        {
            // The menu entry follows the link a press with the modifier
            // follows, which a touch screen cannot press (`TRAME-UI-228`).
            self.follow_link(url);
        }
    }

    /// Run the view command the chrome asked for, once (`TRAME-UI-253`).
    ///
    /// A commit that waits for its frame goes first: a command that opens an
    /// editor would take the place of the one being committed.
    #[cfg(target_arch = "wasm32")]
    fn drain_view_command(&mut self) {
        if self.pending_commit.is_some() {
            return;
        }
        if let Some(id) = self.view_cmd.get_untracked() {
            // The command acts on what the bar holds now. A commit the bar
            // asked for goes first too.
            self.read_formula_bar();
            if self.formula.action.is_some() {
                return;
            }
            self.view_cmd.set(None);
            self.run_view_command(id);
        }
    }

    /// The host build mounts no chrome, so nothing asks.
    #[cfg(not(target_arch = "wasm32"))]
    fn drain_view_command(&mut self) {}

    /// Zoom so the selection shows whole (`ZOOM-007`), clear of the floating
    /// surfaces of the shell as the chrome last measured them (`ZOOM-011`).
    /// The selection stays (`ZOOM-010`), and the chip's signal takes the new
    /// factor. The host build mounts no chrome, so nothing covers its canvas.
    pub fn zoom_to_selection(&mut self) -> bool {
        #[cfg(target_arch = "wasm32")]
        let clear = ambre_chrome::cover::canvas_clearance(&self.cover.get_untracked());
        #[cfg(not(target_arch = "wasm32"))]
        let clear = ambre_client_core::cover::Clearance::default();
        if !self.state.zoom_to_selection(clear) {
            return false;
        }
        #[cfg(target_arch = "wasm32")]
        self.zoom_sig.set(self.state.zoom);
        self.needs_full = true;
        self.viewport_changed = true;
        self.pending_viewport
            .coalesce(self.state.scroll_viewport_cmd());
        true
    }

    /// Zoom so the used range shows whole from the first cell (`CHROME-278`),
    /// clear of the floating surfaces of the shell (`ZOOM-011`). The
    /// selection stays (`ZOOM-010`), and the chip's signal takes the new
    /// factor.
    pub fn fit_to_window(&mut self, used: crate::CellRect) {
        #[cfg(target_arch = "wasm32")]
        let clear = ambre_chrome::cover::canvas_clearance(&self.cover.get_untracked());
        #[cfg(not(target_arch = "wasm32"))]
        let clear = ambre_client_core::cover::Clearance::default();
        if !self.state.fit_to_window(used, clear) {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        self.zoom_sig.set(self.state.zoom);
        self.needs_full = true;
        self.viewport_changed = true;
        self.pending_viewport
            .coalesce(self.state.scroll_viewport_cmd());
    }

    /// The current grid zoom factor (`1.0` = 100%), for the status-bar readout.
    pub fn zoom(&self) -> ambre_core::Scale<ambre_core::Doc, ambre_core::View> {
        self.state.zoom
    }

    pub fn handle_input(&mut self, ev: &InputEvent) -> ambre_draw::Consumed {
        // A wheel carries no position, so a zoom about the pointer reads the
        // last one the canvas saw (`ZOOM-003`).
        if let InputEvent::PointerMove { at } | InputEvent::PointerDown { at, .. } = ev {
            self.pointer = Some(*at);
        }
        self.follow_mark(ev);
        // The outbox holds a command the Logic thread has not taken, so the grid
        // stops accepting input until the queue drains (`BUS-016`). Consuming
        // the event is what makes the refusal visible: a key that fell through
        // to the browser would scroll the page under a frozen grid.
        if self.is_busy() {
            return ambre_draw::Consumed::Yes;
        }
        // The bar asks for a commit the same way. An input that came first
        // would move the cell under it (`TRAME-UI-278`).
        self.serve_formula_bar();
        // The chrome asks for a view command at once, and the grid reads it at
        // its next frame. An input that comes first must still follow it, so
        // the grid reads it now (`TRAME-UI-253`).
        self.drain_view_command();
        // A zoom chord steps the zoom in any mode, an open editor included
        // (`ZOOM-004`, `ZOOM-005`). It writes no command but the cull of the
        // new view (`ZOOM-001`, `ZOOM-008`).
        if let InputEvent::Key { key, mods } = ev
            && let Some(step) = ambre_commands::shared::zoom_step(*key, *mods)
        {
            self.step_zoom(step);
            return ambre_draw::Consumed::Yes;
        }
        // Wheel / two-finger touchpad scroll pans the viewport in any mode and
        // never disturbs the cursor or an open editor.
        if let InputEvent::Wheel { delta, mods } = ev {
            return self.handle_wheel(*delta, *mods);
        }
        // A commit waits for the paint flush. A text or an editing key typed
        // before it belongs to the next cell, never to the buffer being
        // committed (`TRAME-UI-183`).
        if self.pending_commit.is_some() && waits_for_commit(ev) {
            self.deferred_input.push(ev.clone());
            return ambre_draw::Consumed::Yes;
        }
        // A press on the grid acts on the formula as it reads once each typed
        // key is in it (`TRAME-UI-367`).
        if self.pending_commit.is_none() && self.waits_for_text(ev) {
            self.deferred_input.push(ev.clone());
            self.edit_dirty = true;
            return ambre_draw::Consumed::Yes;
        }
        // An open edit session owns text, IME and the editing keys.
        if self.editor.is_some() {
            if let Some(consumed) = self.handle_offers(ev).or_else(|| self.handle_pick(ev)) {
                return consumed;
            }
            return self.handle_input_editing(ev);
        }
        if let Some(consumed) = self.handle_floating(ev) {
            return consumed;
        }
        self.handle_input_nav(ev)
    }
}

/// Whether `ev` waits behind a pending commit. Three keys pass. A printable
/// key leaves its text to the `Text` event. A chord with the primary modifier
/// goes to the chrome keymap, unless the grid or the editor owns it. The
/// browser serves `Shift+Delete` as a cut.
pub(super) fn waits_for_commit(ev: &InputEvent) -> bool {
    use ambre_commands::{Key, ModifierKeys};
    match ev {
        InputEvent::Text { .. }
        | InputEvent::CompositionUpdate { .. }
        | InputEvent::CompositionEnd { .. } => true,
        InputEvent::Key { key, mods } => {
            let cut = *key == Key::Delete && mods.contains(ModifierKeys::SHIFT);
            let passes = if mods.contains(ModifierKeys::PRIMARY) {
                !takes_primary(*key)
            } else {
                matches!(key, Key::Char(_) | Key::Space)
            };
            !(passes || cut)
        }
        _ => false,
    }
}

/// Whether the grid or the editor answers `key` with the primary modifier.
fn takes_primary(key: ambre_commands::Key) -> bool {
    use ambre_commands::{FunctionKey, Key, KeyChar};
    matches!(
        key,
        Key::ArrowUp
            | Key::ArrowDown
            | Key::ArrowLeft
            | Key::ArrowRight
            | Key::PageUp
            | Key::PageDown
            | Key::Home
            | Key::End
            | Key::Enter
            | Key::Backspace
            | Key::Delete
            | Key::F(FunctionKey::F2)
            | Key::Char(KeyChar::A)
    )
}
