//! The inherent driver methods `AppView` dispatches in `ambre-app`: the
//! frame update, the repaint plan, the paint passes, the resize and the input.

use super::*;

impl ToileView {
    /// The shell sent the open of the board (`TOILE-UI-445`). The first frame
    /// can ask for its window before that open. The Logic thread drops a
    /// request for a board it does not hold. So the next frame asks again,
    /// and the board is not culled against a default camera.
    pub fn document_opened(&mut self) {
        self.initial_viewport_sent = false;
    }

    /// Take the answers of the Logic thread, and publish what the reasons of a
    /// command read. It is all that runs behind a modal
    /// (`CANVAS-119`). So no gesture moves on, no caret blinks and no editor
    /// opens before the modal closes.
    pub fn hear(&mut self) {
        self.take_answers();
        self.reread_selection();
        self.publish_panel_models();
    }

    /// Drain the inbound queue into the view.
    fn take_answers(&mut self) {
        // Offer the held edits to the queue first: the Logic thread drained
        // while the frame was out. The board stays busy for as long as one
        // command waits (`BUS-011`, `BUS-016`).
        self.flush_outbox();
        loop {
            match self.from_logic.try_recv() {
                Ok(UiEvent::Viewport { event, .. }) => self.dispatch(event),
                Ok(UiEvent::FatalError { cause }) => {
                    self.signal_fatal(ambre_commands::failure::fatal(cause))
                }
                // Other UiEvent variants (session, CRUD, connection) are not yet
                // consumed by the Toile view; ignore them for now.
                Ok(_) => {}
                Err(ambre_bus::conduit::TryRecvError::Empty) => break,
                Err(ambre_bus::conduit::TryRecvError::Disconnected) => {
                    self.signal_fatal(ambre_commands::tr!("Logic thread disconnected"));
                    break;
                }
            }
        }
    }

    /// Ask the data of the same selection again after a board change. The menu
    /// and the panels then read the lock, the box and the frame it has now
    /// (`TOILE-UI-384`). The band shows the box too, off its own reply
    /// (`TOILE-UI-106`).
    fn reread_selection(&mut self) {
        if !std::mem::take(&mut self.selection_stale) || self.selection.is_empty() {
            return;
        }
        self.send_edit(ToileCommand::RequestSelectionStats {
            ids: self.selection.clone(),
            kind: StatsRequestKind::Band,
        });
        self.send_edit(ToileCommand::RequestSelectionData {
            ids: self.selection.clone(),
        });
    }

    pub fn update(&mut self) {
        self.take_answers();

        // The input a landed creation held goes to the board now, which
        // holds the new element (`TOILE-UI-465`).
        self.replay_input();

        // Apply any context-menu command the shell forwarded this frame
        // (`toile-menus`).
        self.drain_menu_cmd();

        // Apply the writes of the panel and of the selection bar
        // (`toile-styles`).
        self.drain_panel_edits();
        self.trade_board();

        // Apply the comment panel's / composer's intent this frame
        // (`toile-comments`).
        self.drain_comment_intent();
        self.drain_dropped_file();
        self.drain_placed_embed();
        self.drain_set_link();
        self.drain_deck_intent();
        self.drain_show_intent();
        self.publish_show_bar();

        // Apply the tool the DOM palette / keyboard selected this frame
        // (`toile-tools`).
        self.apply_active_tool();

        // Publish the live zoom % to the DOM zoom control / status bar
        // (`toile-menus`).
        self.publish_zoom();

        // Republish the floating selection toolbar, transform-synced
        // (`toile-styles`).
        self.publish_float_bar();

        // A freshly-created Sticky / Text element: open its editor once its
        // geometry has landed, keeping the deferred open until it does
        // (`TOILE-UI-195`). A culled-but-created element is not dropped.
        if let Some(id) = self.edit_pending_open.clone()
            && self.find_element(&id).is_some()
        {
            self.edit_pending_open = None;
            self.open_editor(id);
            // What follows an `Escape` typed early is for the board
            // (`TOILE-UI-533`).
            for ev in std::mem::take(&mut self.edit_typed) {
                if self.behind_close(&ev).is_none() {
                    let _ = self.edit_input(&ev);
                }
            }
        }

        // First frame: request the initial culled viewport for the boot camera.
        if !self.initial_viewport_sent {
            self.initial_viewport_sent = true;
            self.needs_full = true;
            self.pending_viewport = Some(self.cam.to_bus_viewport());
        }

        // Flush the coalesced viewport request (at most one per frame). A full
        // queue takes none, and the request goes back into the slot. The next
        // frame offers it again: dropped outright, it leaves the board painting
        // the previous culled set until the camera moves (`TOILE-UI-275`,
        // `BUS-024`).
        if let Some(vp) = self.pending_viewport.take()
            && !self.send_lossy(ToileCommand::SetViewport(vp))
        {
            self.pending_viewport = Some(vp);
        }
        if std::mem::take(&mut self.media_retry) {
            self.request_missing_media();
        }

        // Pick up a theme switch from the chrome toggle.
        let theme = self.theme_ctl.get();
        if theme != self.theme {
            self.theme = theme;
            self.needs_full = true;
            self.picture_theme();
        }
    }

    /// # Panics
    ///
    /// When the in-flight presentation transition vanishes between the guard
    /// that finds it and the step that advances it. Both run on this thread,
    /// with nothing in between.
    pub fn plan_repaint(
        &mut self,
        now: Instant<PageLoad>,
        hud_tick: ambre_canvas::HudTick,
    ) -> RepaintPlan {
        // Stash the frame clock for paint-time use (inline-edit caret blink,
        // `toile-text-editing`).
        self.frame_now = now;
        self.landing_deadline(now);
        self.draw_pictures(now);
        self.replay_input();
        self.sync_pipe_typing();
        // Open / close the nested documents behind the visible `doc_embed`s
        // (`toile-embeds`). Driven here rather than in `update` because
        // this is the one per-frame hook carrying the frame clock the close
        // debounce needs.
        self.drive_embed_lifecycle(now);

        // Advance an in-flight presentation transition
        // (`toile-presentation`): glide the camera and
        // rebuild the Smart Animate overrides from the frame clock, until it
        // completes. Each active frame is a full repaint (the camera and content
        // both change) and re-culls so elements entering the fitted frame are
        // painted. The cull asks for both ends of the glide at once. An element
        // only the previous slide holds therefore stays in the set, and fades
        // out whole (`TOILE-UI-085`).
        if let Some(transition) = self.transition.as_mut() {
            let covering = transition.covering_viewport(&self.cam);
            let frame = transition.advance(now);
            self.cam = frame.cam;
            self.anim_overrides = frame
                .overrides
                .into_iter()
                .map(|a| (a.id.clone(), a))
                .collect();
            self.needs_full = true;
            if frame.phase == super::present::TransitionPhase::Done {
                self.transition = None;
                self.anim_overrides.clear();
                self.queue_viewport();
            } else {
                self.pending_viewport = Some(covering);
                self.viewport_changed = true;
            }
        }

        // A flick or a glide keeps the board moving (`KINETIC-004`), and a
        // gesture held at an edge pans it (`TOILE-UI-380`).
        if super::kinetic::coast(&mut self.cam, &mut self.kinetic, now) {
            self.queue_viewport();
        }
        self.step_edge_pan(now);
        // A finger held still off the elements it grabs opens the context menu
        // where it went down (`TOILE-UI-536`, `KINETIC-014`).
        if let Some(at) = self.kinetic.held(now) {
            self.handle_right_click(super::driver::on_screen(at), Some(at));
        }

        // Keep the status-bar aggregates (`toile-status-bar`) in step with the
        // selection. On a change, ask Logic for the fresh count/bounds. The reply
        // is mirrored into the band's signal by the shell; this view ignores it
        // unless a Fit / find-focus is pending. Cheap -- fires only when the
        // selection differs.
        let arrows_changed = self.arrows != self.announced_arrows;
        if arrows_changed {
            self.announced_arrows.clone_from(&self.arrows);
        }
        if self.selection != self.last_stats_sel {
            self.last_stats_sel = self.selection.clone();
            self.watch_notes();
            let selected = std::mem::take(&mut self.selection);
            self.paste_step(crate::ui::paste::PasteStep::Selection(&selected));
            self.selection = selected;
            if self.selection.is_empty() {
                // Empty selection: clear the band, then ask for the count of
                // the board, which the band shows instead (`TOILE-UI-107`,
                // `TOILE-UI-109`). An empty-ids request means "whole board".
                self.clear_sel_stats();
                self.ask_board_count();
                self.board_count_stale = false;
                self.selection_data.clear();
                self.selection_framed.clear();
                self.selection_own = Default::default();
                self.selection_texts.clear();
                self.announce_selection();
                self.reread_frames();
            } else {
                self.send_edit(ToileCommand::RequestSelectionStats {
                    ids: self.selection.clone(),
                    kind: StatsRequestKind::Band,
                });
                // Fetch the whole selection's display data, off-screen included
                // (`TOILE-UI-070`, `TOILE-UI-134`). The menu scope, the style
                // surfaces and the inline editor read this, not the culled set.
                self.send_edit(ToileCommand::RequestSelectionData {
                    ids: self.selection.clone(),
                });
                self.announce_next_data = true;
            }
            self.selection_stale = false;
        } else if arrows_changed && self.selection.is_empty() {
            self.announce_selection();
        } else if std::mem::take(&mut self.board_count_stale) && self.selection.is_empty() {
            // The board changed while nothing is selected: its count may have
            // moved (`TOILE-UI-435`).
            self.ask_board_count();
        } else {
            self.reread_selection();
        }

        // However many threads changed, the list is read once a frame
        // (`TOILE-UI-310`).
        if std::mem::take(&mut self.comment_list) == super::state::CommentList::Stale {
            self.send_edit(ToileCommand::ReadComments { thread: None });
        }

        // Broadcast this peer's gesture (`TOILE-UI-073`). Once per frame, so a
        // pointer stream that outruns the display costs one sample. Also on a
        // heartbeat while nothing changes, which is what keeps this client in
        // the others' live set and advances the Logic thread's only clock.
        self.broadcast_presence(now);

        let any_dirty = self.needs_full
            || self.overlay_dirty
            || self.viewport_changed
            || self.data_dirty
            || self.machine.is_active()
            || self.edit_dirty
            || self.editor.is_some()
            || hud_tick == ambre_canvas::HudTick::Due;

        // Phase 0 has no blit-scroll optimization: any content change is a full
        // repaint. The board is transformed on the GPU for pan/zoom, so this is
        // cheap for the common idle/gesture case where nothing repaints at all.
        let content = if self.needs_full || self.data_dirty || self.viewport_changed {
            ContentRepaint::Full
        } else {
            ContentRepaint::Reuse
        };
        let overlay = if any_dirty {
            LayerRepaint::Redraw
        } else {
            LayerRepaint::Reuse
        };

        self.needs_full = false;
        self.overlay_dirty = false;
        self.viewport_changed = false;
        self.data_dirty = false;
        self.edit_dirty = false;

        RepaintPlan {
            content,
            content_strip: None,
            overlay,
            backdrop: self.theme.palette().ground,
        }
    }

    pub fn paint_content<S: ambre_draw::DrawSurface>(
        &mut self,
        surface: &mut S,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
        _strip: Option<Rect>,
    ) {
        // A manual gesture preview and a slide transition are mutually
        // exclusive (`toile-tools`); prefer the gesture override while one is
        // in flight.
        let anim = if self.gesture_overrides.is_empty() {
            &self.anim_overrides
        } else {
            &self.gesture_overrides
        };
        self.charts
            .refresh(&self.display, anim, font_cx, text_cache);
        let scene = Scene {
            grid: self.grid,
            viewport: &self.display,
            palette: self.theme.palette(),
            images: &self.images,
            charts: &self.charts,
            anim,
        };
        let walk = BoardWalk {
            font_cx,
            text_cache,
        };
        if self.present.is_presenting()
            && let Some(cursor) = self.show.grid()
        {
            let BoardWalk {
                font_cx,
                text_cache,
            } = walk;
            let size = self.cam.size;
            paint_grid(
                surface,
                size,
                &self.show_geo.deck,
                self.show_at.index(),
                cursor,
                |s, cam| {
                    let scene = Scene {
                        grid: self.grid,
                        viewport: &self.display,
                        palette: self.theme.palette(),
                        images: &self.images,
                        charts: &self.charts,
                        anim: &self.anim_overrides,
                    };
                    let walk = BoardWalk {
                        font_cx: &mut *font_cx,
                        text_cache: &mut *text_cache,
                    };
                    render::paint_content(s, cam, scene, walk, None, PresentMode::Presenting);
                },
            );
            return;
        }
        if self.present.is_presenting() {
            let glide = if self.transition.is_some() {
                Glide::Moving
            } else {
                Glide::Still
            };
            let stage = Stage {
                window: stage_window(&self.cam, self.show_geo.from, self.show_geo.frame, glide),
                blank: self.show.blank(),
            };
            paint_stage(surface, &self.cam, scene, walk, stage);
            return;
        }
        let editing = self.editor.as_ref().map(|e| e.target());
        render::paint_content(surface, &self.cam, scene, walk, editing, self.present);
    }

    pub fn paint_overlay<S: ambre_draw::DrawSurface>(
        &mut self,
        surface: &mut S,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
        stats: &FrameStats,
    ) {
        render::paint_overlay(
            surface,
            &self.display,
            &self.cam,
            self.theme.palette(),
            Marks {
                selection: &self.selection,
                preview: self
                    .preview
                    .as_ref()
                    .or_else(|| self.landing.as_ref().and_then(|l| l.draft())),
                find_hits: &self.find_hits,
                find_focus: self.find_focus.as_ref(),
                gesture: &self.gesture_overrides,
                arrows: &self.arrows,
            },
            self.present,
        );

        // The size of the frame under the pointer (`TOILE-UI-549`).
        if let Some(Preview::Frame(rect)) = self.preview.as_ref() {
            crate::ui::slide_badge::paint_frame_size(
                surface,
                *rect,
                &self.cam,
                self.theme.palette(),
                BoardWalk {
                    font_cx: &mut *font_cx,
                    text_cache: &mut *text_cache,
                },
            );
        }

        // Remote presence overlay (`toile-presence`): cursors, selection
        // ghosts, live strokes and laser trails, above content, in each peer's
        // cross-app colour. A presentation shows the slide alone, so the peers'
        // pointers stay off it (`TOILE-UI-083`).
        if !self.present.is_presenting() && !self.presence.is_empty() {
            self.presence.paint(
                surface,
                &self.display,
                &self.cam,
                font_cx,
                text_cache,
                self.frame_now,
            );
        }

        // The show draws the lasers alone: this presenter's, and the one a
        // followed presenter shares (`TOILE-UI-482`, `TOILE-UI-485`).
        if self.present.is_presenting() {
            if let Some(at) = self.show_laser() {
                paint_laser_dot(surface, self.cam.world_to_screen() * at);
            }
            self.presence
                .paint_lasers(surface, &self.cam, self.frame_now);
        }

        // Reaction badges (`toile-reactions`): a chip row under each
        // element carrying a count. Always visible (edit + present), above content
        // and presence.
        reactions::paint_reactions(
            surface,
            &self.display,
            &self.cam,
            font_cx,
            text_cache,
            self.theme.palette(),
        );

        self.paint_mark(surface, font_cx);

        // Comment pins (`toile-comments`): painted last of the board overlays,
        // so no content and no other overlay hides one (`TOILE-UI-306`). They
        // paint in screen space, so a pin keeps one size through the zoom
        // (`TOILE-UI-022`).
        comments::paint_pins(
            surface,
            &self.display,
            &self.cam.world_to_screen(),
            font_cx,
            text_cache,
            self.theme.palette(),
        );

        // Inline text editor: flush queued intents, draw caret/selection/glyphs,
        // and perform a deferred commit + close (`toile-text-editing`). Drawn
        // above content.
        self.drive_editor(
            surface,
            BoardWalk {
                font_cx,
                text_cache,
            },
        );

        self.perf_pub.publish(PerfSnapshot {
            fps: stats.fps,
            frame: stats.frame,
            drain: stats.drain,
            draw: stats.draw,
            gpu: stats.gpu,
            ..Default::default()
        });
    }

    /// The canvas now lays out at `size` logical pixels (`CANVAS-044`).
    pub fn resize(&mut self, size: ambre_core::Size<ambre_core::Px<ambre_core::CanvasCss>>) {
        self.cam.set_size(ambre_draw::Size::new(
            f64::from(size.width.get()),
            f64::from(size.height.get()),
        ));
        self.needs_full = true;
        // The host also calls here once a face arrives (`CHART-061`).
        self.charts.clear();
        self.queue_viewport();
    }

    pub fn handle_input(&mut self, ev: &InputEvent) -> Consumed {
        let consumed = self.take_input(ev);
        let consumed = self.follow_mark(ev, consumed);
        // An event that opened or closed an editor changes what the next key
        // is, and that key may come before the next frame (`TOILE-UI-528`).
        self.sync_pipe_typing();
        consumed
    }

    /// Hand `ev` to the part of the board that takes it.
    fn take_input(&mut self, ev: &InputEvent) -> Consumed {
        // Clear the child route first, so a stale value never survives an event
        // the board consumes early, such as an open inline editor below.
        // `FrameHost` reads `child_route()` after every `handle_input`.
        self.child_route = None;
        // The outbox holds an edit the Logic thread has not taken, so the board
        // stops accepting input until the queue drains (`BUS-016`). Consuming
        // the event is what makes the refusal visible: a gesture that fell
        // through to the browser would scroll the page under a frozen board.
        if self.is_busy() {
            return Consumed::Yes;
        }
        // A presentation shows the slide and nothing to edit (`TOILE-UI-083`).
        // It answers before the editor and the embed, which it closed on entry.
        // It answers before the wait on a creation too: a show key never waits
        // on a board edit.
        if self.present.is_presenting() {
            self.drain_menu_cmd();
            return self.present_input(ev);
        }
        // What is typed for a new note or text waits for its editor
        // (`TOILE-UI-528`).
        if let Some(consumed) = self.hold_typed(ev) {
            return consumed;
        }
        // A creation the board does not show yet holds the input behind it,
        // so a press reads a board that holds the new element (`TOILE-UI-465`).
        if self.defer_input(ev).is_yes() {
            return Consumed::Yes;
        }
        if let Some(consumed) = self.behind_close(ev) {
            return consumed;
        }
        if self.behind_select_all(ev).is_yes() {
            return Consumed::Yes;
        }
        // The chrome arms a tool and runs a palette command at once, and the
        // board reads both at its next frame. An input that comes first must
        // still see them, so the board reads them now (`TOILE-UI-394`,
        // `TOILE-UI-395`).
        self.apply_active_tool();
        self.drain_menu_cmd();
        // While an inline editor is open it gets first refusal on input
        // (`toile-tools`). `Some(consumed)` settles the event; `None` falls
        // through to the board handlers below (chords, wheel pan/zoom keep working
        // mid-edit).
        if self.editor.is_some()
            && let Some(consumed) = self.edit_input(ev)
        {
            return consumed;
        }
        // Nested-document capture (`toile-embeds`, "Input focus"): while an embed
        // holds focus, input aimed at it belongs to the child, not the board. We
        // record the route and consume the event without running any board
        // handler. `FrameHost` reads `child_route()` and forwards the remapped
        // event into the child's own view. The focusing click itself is NOT
        // captured (focus is still on the board at that point) and `Escape` never
        // is.
        if let Some(focused) = self.embed_focus.current().cloned()
            && self.route_to_child(ev, &focused)
        {
            if let InputEvent::PointerDown { at, .. }
            | InputEvent::PointerUp { at, .. }
            | InputEvent::PointerMove { at }
            | InputEvent::DoubleClick { at } = ev
            {
                self.last_pointer = on_screen(*at);
            }
            self.child_route = self.focused_child();
            return Consumed::Yes;
        }
        match ev {
            InputEvent::Wheel { delta, mods } => self.handle_wheel(*delta, *mods),
            InputEvent::PointerDown { at, button, mods } => {
                self.handle_pointer_down(on_screen(*at), *button, *mods)
            }
            InputEvent::PointerMove { at } => self.handle_pointer_move(on_screen(*at)),
            InputEvent::PointerUp { at, .. } => self.handle_pointer_up(on_screen(*at)),
            InputEvent::Key { key, mods } => self.handle_key(*key, *mods),
            InputEvent::KeyUp { key } => self.handle_key_up(*key),
            InputEvent::DoubleClick { at } => self.handle_double_click(on_screen(*at)),
            InputEvent::PointerLeave => Consumed::No,
            InputEvent::Text { .. }
            | InputEvent::CompositionUpdate { .. }
            | InputEvent::CompositionEnd { .. } => Consumed::No,
        }
    }
}
