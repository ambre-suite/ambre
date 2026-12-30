//! The wheel, touch and tool input of the board, outside the pointer
//! gesture and the keyboard.

use super::*;

impl ToileView {
    // -- Input handling --------------------------------------------------------

    pub(super) fn handle_wheel(
        &mut self,
        delta: WheelDelta,
        mods: Flags<ModifierKeys>,
    ) -> Consumed {
        let ctrl_key = mods.contains(ModifierKeys::PRIMARY);
        // A line or page delta moves the board by the pixels it is worth, as
        // in every other view (`KINETIC-015`).
        let line = Vector::new(WHEEL_LINE, WHEEL_LINE);
        let page = Vector::new(
            Px::<Css>::new(self.cam.size.width as f32),
            Px::<Css>::new(self.cam.size.height as f32),
        );
        let px = delta.to_px(line, page);
        // The pointer mode decides zoom against pan (`toile-viewport`). Ctrl
        // always zooms, and so does a trackpad pinch, which the browser reports
        // as a ctrl-wheel.
        let zoom = match self.pointer_mode {
            PointerMode::Mouse => true,
            PointerMode::Trackpad => ctrl_key,
            PointerMode::Auto => {
                self.classify_wheel(delta, px);
                ctrl_key || self.detected_mouse
            }
        };
        if zoom {
            // A zoom never coasts, and stops a coast under way.
            self.kinetic.stop();
            // Zoom about the cursor, through the one engine (`ZOOM-003`,
            // `ZOOM-004`). A trackpad pinch and a mouse notch both land here;
            // only `dy` drives the factor, at the rate every editor shares.
            let asked = self.cam.zoom_engine().wheeled(px.dy);
            self.cam.zoom_to_about(self.last_pointer, asked);
        } else {
            // Two-finger scroll pans the 2D plane in both axes. The model
            // applies the step one for one, and lets a glide coast once it
            // pauses; a notch never coasts (`KINETIC-002`, `KINETIC-009`).
            let now = self.clock();
            super::kinetic::pan_by_wheel(&mut self.cam, &mut self.kinetic, px, delta.mode(), now);
        }
        self.queue_viewport();
        Consumed::Yes
    }

    /// Classify the device behind a wheel event while in `Auto` mode, and
    /// update the latched guess (`detected_mouse`). Three signals, strongest
    /// first. A line or page step is a classic wheel, so a mouse. A non-zero `dx` is a two-axis trackpad glide. A large `|dy|` with
    /// no `dx` is a discrete mouse notch. An ambiguous fine glide leaves the
    /// latch unchanged (`toile-viewport`).
    fn classify_wheel(&mut self, delta: WheelDelta, px: Vector<Px<Css>>) {
        if let Some(device) = wheel_device(delta, px) {
            self.detected_mouse = device == WheelDevice::Mouse;
        }
    }

    pub(super) fn apply_outcome(&mut self, out: ToolOutcome) {
        match out {
            ToolOutcome::None => {}
            ToolOutcome::SelectionChanged(ids) => {
                self.selection = ids;
                // The selection is drawn on the overlay alone (`TOILE-UI-271`).
                self.overlay_dirty = true;
            }
            ToolOutcome::Command(mut cmd) => {
                // Every creation carries a token, so its reply names it: the
                // draft holds until that reply's frame (`TOILE-UI-464`).
                let landing = self.stamp_creation(&mut cmd, self.preview.clone());
                // A Sticky / Text placement opens the inline editor on the new
                // element once its id comes back via `ElementCreated`
                // (`toile-text-editing`). The token ties the reply to this
                // command, so no other create can claim it (`TOILE-UI-194`).
                if let ToileCommand::CreateElement {
                    kind: ElementKind::Sticky | ElementKind::Text,
                    correlate: Some(token),
                    ..
                } = &cmd
                {
                    self.edit_open_on_create = Some(*token);
                    self.edit_typed.clear();
                    // A placement is a one-shot action. Revert to Select. The
                    // just-created note then carries the selection and is ready
                    // to edit, rather than the next click dropping another note
                    // (`toile-tools` / feedback). The editor opens on the new
                    // id when `ElementCreated` lands.
                    self.set_tool(Tool::Select);
                }
                // A frame, a shape or a chart comes one at a time. The new one
                // is what the user works on next (`TOILE-UI-549`,
                // `TOILE-UI-555`, `TOILE-UI-613`).
                if let ToileCommand::CreateElement {
                    kind: ElementKind::Chart,
                    correlate,
                    ..
                }
                | ToileCommand::DrawFrame { correlate, .. }
                | ToileCommand::DrawShape { correlate, .. } = &cmd
                {
                    self.select_on_create = *correlate;
                    self.set_tool(Tool::Select);
                }
                // The arrow just drawn is selected too, once the board names it.
                if matches!(cmd, ToileCommand::CreateConnector { .. }) {
                    self.select_new_arrow = true;
                    self.set_tool(Tool::Select);
                }
                // A transform commit (release of a move, resize or rotate)
                // keeps its optimistic preview until the recomputed frame
                // lands. The object then holds its released geometry instead
                // of snapping back for a frame.
                if matches!(
                    &cmd,
                    ToileCommand::MoveElements { .. }
                        | ToileCommand::ResizeElement { .. }
                        | ToileCommand::RotateElement { .. }
                ) {
                    self.gesture_commit_pending = true;
                }
                if !self.send_edit(cmd) {
                    // Nothing lands, so nothing takes the preview off
                    // (`BUS-018`).
                    self.gesture_commit_pending = false;
                    self.edit_open_on_create = None;
                    self.select_on_create = None;
                    self.select_new_arrow = false;
                } else if let Some((token, draft)) = landing {
                    self.await_landing(token, draft);
                }
            }
            // The comment tool dropped a thread (`TOILE-UI-042`): open the
            // composer where the click landed, so the user types there
            // (`TOILE-UI-307`). The post writes the thread, and nothing before
            // it: a thread starts with its first message.
            ToolOutcome::Comment(anchor) => {
                let at = self.css_point(self.last_pointer);
                self.open_composer(CommentDraft { anchor, at });
                // A drop is a one-shot action, like a sticky placement.
                self.set_tool(Tool::Select);
            }
        }
        // The machine's live state yields the overlay preview on each event.
        self.preview = self
            .machine
            .preview()
            .or_else(|| self.machine.wire_shown(&self.display))
            .or_else(|| self.machine.receiving_frames(&self.display));
        self.rebuild_gesture_overrides();
    }

    /// Rebuild the live gesture overrides from the machine's in-flight
    /// transform (`toile-tools`). Each resized, rotated or moved element paints
    /// at its preview bounds and rotation, and keeps its committed opacity and
    /// fill. Empty when no gesture is in flight, after a release or a cancel,
    /// which clears the preview.
    ///
    /// The content pass paints the overrides, so a rebuild that held or left
    /// one repaints the content (`TOILE-UI-271`).
    fn rebuild_gesture_overrides(&mut self) {
        let live = self.machine.gesture_overrides(&self.display);
        // No live gesture: clear -- unless a commit is pending, where the
        // overrides are the optimistic post-release preview held until the new
        // frame lands.
        if live.is_empty() {
            if !self.gesture_commit_pending && !self.gesture_overrides.is_empty() {
                self.gesture_overrides.clear();
                self.needs_full = true;
            }
            return;
        }
        self.needs_full = true;
        // A fresh gesture supersedes any optimistic post-commit hold.
        self.gesture_commit_pending = false;
        self.gesture_overrides.clear();
        // A dragged frame carries all it holds, so one walk of the display
        // reads each style: `live` is in the order of the display.
        let mut live = live.into_iter().peekable();
        for node in &self.display.nodes {
            let DisplayNode::Element(e) = node else {
                continue;
            };
            let Some((id, bounds, rotation)) = live.next_if(|(id, ..)| *id == e.id) else {
                continue;
            };
            self.gesture_overrides.insert(
                id.clone(),
                AnimatedElement {
                    id,
                    bounds,
                    rotation,
                    opacity: e.style.opacity,
                    fill: e.style.fill,
                },
            );
        }
    }
}

impl ToileView {
    /// The time on the frame clock's timeline, for an input that carries
    /// none.
    fn clock(&self) -> Instant<PageLoad> {
        #[cfg(target_arch = "wasm32")]
        if let Some(perf) = web_sys::window().and_then(|w| w.performance()) {
            return Instant::<PageLoad>::new(perf.now());
        }
        self.frame_now
    }

    /// The pick floor in world units at the current zoom (`TOILE-UI-225`).
    pub(super) fn pick(&self) -> Px<Board> {
        super::hit::pick_floor(&self.cam)
    }

    /// The topmost element under a world point.
    pub(super) fn element_at(&self, world: Point) -> Option<Id<Element>> {
        hit_topmost(&self.display.nodes, world, self.pick())
    }

    /// A finger went down. It stops any motion left. On the empty board with
    /// the select tool, or with the hand, it pans (`TOILE-UI-378`);
    /// otherwise it acts as the mouse.
    pub fn touch_down(
        &mut self,
        at: ambre_core::Point<ambre_core::Px<ambre_core::View>>,
        now: Instant<PageLoad>,
    ) -> Consumed {
        self.kinetic.stop();
        // A finger on the show pans nothing: it is a swipe or a tap, read
        // when it lifts (`TOILE-UI-481`, `TOILE-UI-483`).
        if self.present.is_presenting() {
            self.show_geo.touch = Some(on_screen(at));
            return Consumed::Yes;
        }
        let screen = on_screen(at);
        let world = self.cam.screen_to_world() * screen;
        let under = super::kinetic::Under::grabbable_if(
            self.element_at(world).is_some()
                || self
                    .machine
                    .hover_handle(&self.selection, &self.display, &self.cam, screen)
                    .is_some(),
        );
        let role = super::kinetic::finger_role(self.machine.tool(), under);
        self.finger = Some(role);
        if role == FingerRole::Pans {
            self.last_pointer = screen;
            self.kinetic.press(at, now);
            return Consumed::Yes;
        }
        // A finger trembles more than a mouse, as in every other view
        // (`KINETIC-003`, `TOILE-UI-547`).
        self.machine.set_reach(ambre_draw::kinetic::TAP_SLOP);
        let consumed = self.handle_input(&InputEvent::PointerDown {
            at,
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        });
        self.machine.set_reach(super::embed::CLICK_SLOP);
        consumed
    }

    /// A finger moved: a panning finger drags the board past the tap slop,
    /// any other acts as the mouse.
    pub fn touch_move(
        &mut self,
        at: ambre_core::Point<ambre_core::Px<ambre_core::View>>,
        now: Instant<PageLoad>,
    ) -> Consumed {
        if self.present.is_presenting() {
            return Consumed::Yes;
        }
        match self.finger {
            Some(FingerRole::Pans) => {
                self.last_pointer = on_screen(at);
                if let Some(step) = self.kinetic.sample(at, now) {
                    super::kinetic::move_view(&mut self.cam, step);
                    self.queue_viewport();
                }
                Consumed::Yes
            }
            Some(FingerRole::ActsAsMouse) => self.handle_input(&InputEvent::PointerMove { at }),
            None => Consumed::No,
        }
    }

    /// A finger lifted. A pan released with speed keeps the board moving; a
    /// finger that never left the tap slop is a click where it went down.
    pub fn touch_up(
        &mut self,
        at: ambre_core::Point<ambre_core::Px<ambre_core::View>>,
        now: Instant<PageLoad>,
    ) -> Consumed {
        if self.present.is_presenting() {
            return self.show_touch_up(at);
        }
        match self.finger.take() {
            Some(FingerRole::Pans) => {
                // The panning finger is the board's, so the click a tap
                // replays answers nothing of its own.
                if let Release::Tap { at } = self.kinetic.release(now) {
                    let _ = self.handle_input(&InputEvent::PointerDown {
                        at,
                        button: PointerButton::Primary,
                        mods: ModifierKeys::NONE,
                    });
                    let _ = self.handle_input(&InputEvent::PointerUp {
                        at,
                        button: PointerButton::Primary,
                        mods: ModifierKeys::NONE,
                    });
                }
                Consumed::Yes
            }
            Some(FingerRole::ActsAsMouse) => self.handle_input(&InputEvent::PointerUp {
                at,
                button: PointerButton::Primary,
                mods: ModifierKeys::NONE,
            }),
            None => Consumed::No,
        }
    }

    /// The browser cancelled the finger (`KINETIC-010`). A pan ends with no
    /// click and no flick. A finger acting as the mouse ends its gesture where
    /// it last was, as a release would (`KINETIC-011`).
    pub fn touch_cancel(&mut self) -> Consumed {
        match self.finger.take() {
            Some(FingerRole::Pans) => {
                self.kinetic.cancel();
                Consumed::Yes
            }
            Some(FingerRole::ActsAsMouse) => self.handle_input(&InputEvent::PointerUp {
                at: view_point(self.last_pointer),
                button: PointerButton::Primary,
                mods: ModifierKeys::NONE,
            }),
            None => Consumed::No,
        }
    }

    /// Pan the board under a gesture held at an edge, once a frame, and let
    /// the gesture follow (`TOILE-UI-380`). The first tick only starts the
    /// clock.
    pub(super) fn step_edge_pan(&mut self, now: Instant<PageLoad>) {
        let held = self.machine.is_active() || self.arrow_drag.is_some();
        let speed = held.then(|| super::kinetic::edge_pan_speed(&self.cam, self.last_pointer));
        let Some(step) = self.edge.tick(speed, now) else {
            return;
        };
        super::kinetic::move_view(&mut self.cam, step);
        self.queue_viewport();
        // The pan replays the held gesture, and no input event waits on it.
        let _ = self.handle_pointer_move(self.last_pointer);
    }

    /// Follow the link under a primary press, if any (`toile-links`). The badge
    /// always follows. The element follows only when it asks to: a modifier, or
    /// presentation mode, where editing is off.
    pub(super) fn follow_link_under(&mut self, screen: Point, mods: Flags<ModifierKeys>) -> bool {
        let world = self.cam.screen_to_world() * screen;
        let target = self.badge_at(screen).or_else(|| {
            link::wants_follow(mods, self.present)
                .then(|| link::link_at(&self.display, world, self.pick()).map(|(_, l)| l))
                .flatten()
        });
        let Some(link) = target else {
            return false;
        };
        self.follow_link(LinkAction::of(&link));
        true
    }

    /// Drop what editing left on screen as a presentation begins
    /// (`TOILE-UI-083`). An open editor commits on the next paint, an embed
    /// gives focus back, and a gesture in flight ends with no write.
    pub(super) fn leave_editing(&mut self) {
        self.request_close_editor();
        self.blur_embed();
        self.machine.cancel();
        self.preview = None;
        self.gesture_overrides.clear();
        self.panning = None;
        self.selection.clear();
        self.arrows.clear();
        self.arrow_drag = None;
    }

    /// The input a presentation still takes (`TOILE-UI-083`). The wheel moves
    /// the camera, a primary press follows a link, and a release or a move
    /// ends what began before. Every other input reaches no board handler.
    pub(super) fn present_input(&mut self, ev: &InputEvent) -> Consumed {
        match ev {
            // The show has no camera of its own: one stray scroll would leave
            // the slide (`TOILE-UI-481`).
            InputEvent::Wheel { .. } => Consumed::Yes,
            InputEvent::Key { key, mods } => self.show_key(*key, *mods),
            InputEvent::PointerDown { at, button, mods } => {
                let screen = on_screen(*at);
                self.last_pointer = screen;
                if *button == PointerButton::Primary {
                    return self.show_press(screen, *mods);
                }
                Consumed::Yes
            }
            InputEvent::PointerMove { at } => {
                // The laser follows the pointer, here and on each follower
                // (`TOILE-UI-482`, `TOILE-UI-485`).
                if self.show.laser() == Laser::On {
                    self.overlay_dirty = true;
                }
                self.handle_pointer_move(on_screen(*at))
            }
            InputEvent::PointerUp { at, .. } => self.handle_pointer_up(on_screen(*at)),
            InputEvent::KeyUp { key } => self.handle_key_up(*key),
            InputEvent::DoubleClick { .. } => Consumed::Yes,
            InputEvent::PointerLeave
            | InputEvent::Text { .. }
            | InputEvent::CompositionUpdate { .. }
            | InputEvent::CompositionEnd { .. } => Consumed::No,
        }
    }
}

impl ToileView {
    /// Switch the active tool (driven by the chrome tool palette, `toile-tools`,
    /// or by the view itself, for example Escape reverting to Select,
    /// `toile-tools`). Publishes the shared active-tool signal so the palette's
    /// pressed state follows a view-initiated switch. Without this,
    /// `apply_active_tool` would read the stale signal next frame and re-arm the
    /// old tool.
    pub fn set_tool(&mut self, tool: Tool) {
        self.machine.set_tool(tool);
        self.preview = None;
        self.gesture_overrides.clear();
        self.gesture_commit_pending = false;
        self.publish_active_tool();
        self.needs_full = true;
    }

    /// Mirror the machine's active tool back into the shared signal
    /// (`toile-tools`). Wasm-only (leptos signal); a host no-op
    /// keeps `set_tool` cfg-agnostic.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn publish_active_tool(&self) {
        if self.active_tool.get_untracked() != self.machine.tool() {
            self.active_tool.set(self.machine.tool());
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn publish_active_tool(&self) {}

    /// Publish the position-dependent canvas cursor (`toile-tools`). An in-flight
    /// resize / rotate / move shows its stable directional / grab cursor. At rest,
    /// a hover over a single selection's edge / corner shows the matching resize
    /// cursor. Otherwise `None` lets the chrome fall back to the tool's base
    /// cursor. Wasm-only (leptos signal); a host no-op keeps callers cfg-agnostic.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn publish_cursor(&self, screen: Point) {
        let cursor = self.cursor_at(screen);
        if self.cursor.get_untracked() != cursor {
            self.cursor.set(cursor);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn publish_cursor(&self, _screen: Point) {}

    /// The cursor for the pointer at `screen`. Pure over the machine + selection +
    /// camera. Only `publish_cursor` (wasm) consumes it; kept compiled on the host
    /// so the mapping type-checks there too.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(
            dead_code,
            reason = "only the wasm publish_cursor reads it, and the host build type-checks the mapping"
        )
    )]
    fn cursor_at(&self, screen: Point) -> Option<super::palette::CanvasCursor> {
        // A single selected element rotates its handles, so the directional resize
        // cursor rotates with them (`toile-tools`).
        let theta = self
            .selection
            .first()
            .map(|id| super::tool::element_rotation(&self.display, id))
            .unwrap_or(ambre_core::Radians::ZERO);
        let css = if let Some(g) = self.machine.gesture_cursor() {
            match g {
                GestureCursor::Handle(h) => super::palette::resize_cursor(h, theta),
                GestureCursor::Move => std::borrow::Cow::Borrowed("grabbing"),
            }
        } else {
            let h = self
                .machine
                .hover_handle(&self.selection, &self.display, &self.cam, screen)?;
            super::palette::resize_cursor(h, theta)
        };
        Some(super::palette::CanvasCursor::new(css))
    }
}

impl ToileView {
    /// A key on the show (`TOILE-UI-475` to `TOILE-UI-482`). A key the show
    /// takes never reaches the board; a key it leaves goes to the keymap.
    pub(super) fn show_key(&mut self, key: Key, mods: Flags<ModifierKeys>) -> Consumed {
        let had_grid = self.show.bar().grid;
        let row = crate::ui::stage::grid_row(self.cam.size, self.show_at.count());
        self.show.set_grid_row(row);
        let action = self.show.key(key, mods, self.show_at);
        let consumed = self.run_show_action(action);
        self.sync_grid_viewport(had_grid);
        consumed
    }

    /// Ask the Logic thread for every slide while the grid is open, since it
    /// paints them all, and for the screen again once it closes.
    fn sync_grid_viewport(&mut self, had_grid: crate::ui::PanelState) {
        let has_grid = self.show.bar().grid;
        if had_grid == has_grid {
            return;
        }
        let deck = self.show_geo.deck.iter().flatten().copied();
        match deck.reduce(|a, b| a.union(b)) {
            Some(all) if has_grid.is_open() => {
                self.pending_viewport = Some(self.cam.covering(all));
                self.viewport_changed = true;
            }
            _ => self.queue_viewport(),
        }
    }

    /// A primary press on the show. With the grid open it picks the slide
    /// under it (`TOILE-UI-478`); otherwise a link under it follows.
    fn show_press(&mut self, screen: Point, mods: Flags<ModifierKeys>) -> Consumed {
        if let Some(cursor) = self.show.grid() {
            let cells = grid_cells(self.cam.size, self.show_at.count(), cursor);
            let action = match grid_hit(&cells, screen) {
                Some(slide) => self.show.pick(slide, self.show_at.count()),
                None => ShowAction::Ignored,
            };
            let _ = self.run_show_action(action);
            self.sync_grid_viewport(crate::ui::PanelState::Open);
            return Consumed::Yes;
        }
        let _ = self.follow_link_under(screen, mods);
        Consumed::Yes
    }

    /// The laser's point on the board, while the show has it on.
    pub(super) fn show_laser(&self) -> Option<Point> {
        (self.present.is_presenting() && self.show.laser() == Laser::On)
            .then(|| self.cam.screen_to_world() * self.last_pointer)
    }

    /// Turn one [`ShowAction`] into the command it names. The slide moves
    /// through the Logic thread, which owns the deck and answers with the
    /// `SlideChanged` that glides the camera.
    pub(super) fn run_show_action(&mut self, action: ShowAction) -> Consumed {
        match action {
            ShowAction::Next => {
                self.send_edit(ToileCommand::NextSlide);
            }
            ShowAction::Prev => {
                self.send_edit(ToileCommand::PrevSlide);
            }
            ShowAction::Goto(slide) => {
                self.send_edit(ToileCommand::GotoSlide(slide));
            }
            ShowAction::Leave => {
                self.send_edit(ToileCommand::ExitPresent);
            }
            // The chrome opens the window, which it owns (`TOILE-UI-487`).
            ShowAction::PresenterView => self.open_presenter_view(),
            ShowAction::Changed => {}
            ShowAction::Ignored => return Consumed::No,
        }
        self.needs_full = true;
        Consumed::Yes
    }

    /// A finger lifted from the show. A swipe moves one slide. A tap acts as a
    /// click, so a link on the slide still follows (`TOILE-UI-483`).
    fn show_touch_up(
        &mut self,
        at: ambre_core::Point<ambre_core::Px<ambre_core::View>>,
    ) -> Consumed {
        let Some(down) = self.show_geo.touch.take() else {
            return Consumed::Yes;
        };
        match crate::ui::show::swipe(down, on_screen(at)) {
            Swipe::Next => self.run_show_action(ShowAction::Next),
            Swipe::Prev => self.run_show_action(ShowAction::Prev),
            Swipe::Tap => {
                let _ = self.follow_link_under(down, ModifierKeys::NONE);
                Consumed::Yes
            }
            Swipe::Nothing => Consumed::Yes,
        }
    }
}
