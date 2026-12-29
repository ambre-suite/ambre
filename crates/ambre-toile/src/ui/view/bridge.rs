//! The bridges to the chrome: the context menu, the style surfaces, the
//! floating toolbar, the active tool and the zoom.

use super::*;
use crate::message::LockState;

impl ToileView {
    // -- Context menu bridge (`toile-menus`) -------------------------

    /// React to a right-click at `screen`, or to a finger held there. Resolve
    /// the topmost hit to its group-selection target (`toile-menus`) and,
    /// unless it is already part of the current selection, select just it.
    ///
    /// Where nothing unlocked lies, a locked element is selected alone, so its
    /// menu unlocks it (`TOILE-UI-535`). With nothing at all, the selection
    /// clears (empty-canvas menu). Then publish the selection scope for the DOM
    /// menu, which opens at `keyed` when a finger asked for it. Emits no
    /// command and starts no gesture.
    pub(super) fn handle_right_click(
        &mut self,
        screen: Point,
        keyed: Option<ambre_core::Point<Px<View>>>,
    ) {
        self.select_all_pending = false;
        let world = self.cam.screen_to_world() * screen;
        // A frame's title sits outside its box, as for a click (`TOILE-254`).
        let under = |lock| {
            super::hit::frame_title_at(&self.display, screen, &self.cam, lock)
                .or_else(|| super::hit::topmost_of(&self.display.nodes, world, self.pick(), lock))
        };
        let unlocked = under(LockState::Unlocked)
            .map(|hit| resolve_group_target(hit, &self.display, self.group_scope.as_ref()));
        // An unlocked element takes the click, then an arrow. A locked element
        // is a background, so it comes last (`TOILE-UI-560`).
        let arrow = match unlocked {
            Some(_) => None,
            None => super::label::connector_at(&self.display.nodes, world, self.pick()),
        };
        let target = match (unlocked, &arrow) {
            (Some(hit), _) => Some(hit),
            (None, Some(_)) => None,
            (None, None) => {
                under(LockState::Locked).map(|hit| super::tool::locked_target(hit, &self.display))
            }
        };
        let held = target.as_ref().is_some_and(|t| self.selection.contains(t))
            || arrow.as_ref().is_some_and(|a| self.arrows.contains(a));
        if !held {
            self.selection = target.into_iter().collect();
            self.arrows = arrow.into_iter().collect();
        }
        self.overlay_dirty = true;
        self.publish_ctx_scope(keyed);
    }

    /// Publish the current selection scope to the DOM context menu
    /// (`toile-menus`). Wasm-only (leptos signal); a host no-op keeps
    /// the input path `cfg`-agnostic.
    #[cfg(target_arch = "wasm32")]
    fn publish_ctx_scope(&self, keyed: Option<ambre_core::Point<Px<View>>>) {
        let mut scope = self.menu_scope();
        scope.keyed = keyed;
        self.ctx_scope.set(scope);
        // The style inspector shares the same publish point
        // (`toile-menus`): both are pure functions of the
        // selection x its whole data from Logic.
        self.style_model.set(self.panel_model());
    }
    /// The host build records the point a key placed the menu at, so a test
    /// reads where the shell would open it.
    #[cfg(not(target_arch = "wasm32"))]
    fn publish_ctx_scope(&self, keyed: Option<ambre_core::Point<Px<View>>>) {
        #[cfg(test)]
        if keyed.is_some() {
            MENU_AT.with(|m| m.set(keyed));
        }
        #[cfg(not(test))]
        let _ = keyed;
    }

    /// What the context menu, the panel and the bar read of the selection. A
    /// selection of arrows alone names its lines.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn menu_scope(&self) -> super::menu::CtxScope {
        let mut scope = super::menu::ctx_scope_for(
            &self.selection,
            self.group_scope.as_ref(),
            &self.selection_data,
            &self.selection_framed,
            &self.display,
        );
        scope.marks = self.marks();
        if self.selection.is_empty() {
            scope.wire = super::arrow::WireLook::of(&self.arrows, &self.display);
        }
        if scope.wire.is_some() {
            scope.site = super::menu::ClickSite::Selection;
        }
        scope.arrows = ambre_core::Count::of(self.arrows.len());
        let opens = super::arrow::lone(&self.selection, &self.arrows).is_some()
            || self.single_editable_selection().is_some();
        scope.text = <super::menu::Openable as ambre_core::Flag>::from_bool(opens);
        scope
    }

    /// The link and the reactions of the selected elements (`TOILE-UI-563`).
    #[cfg(any(test, target_arch = "wasm32"))]
    fn marks(&self) -> crate::ui::marks::Marks {
        crate::ui::marks::Marks::of(&self.selection, &self.selection_data, &self.selection_own)
    }

    /// Open the context menu from a key, over the selection as it stands
    /// (`TOILE-UI-422`). A key names no point, so the selection keeps every
    /// element, and the scope carries the point the view chose.
    pub(super) fn open_menu_from_keys(&mut self) {
        self.publish_ctx_scope(Some(self.keyboard_menu_anchor()));
    }

    /// Where a key opens the context menu, on the canvas
    /// (`TOILE-UI-423`). It is beside the selection's box, as the mockup
    /// places it (`CHROME-357`). It lies past the right edge by the gap of
    /// the mockup, at the top, held inside the canvas. With nothing selected,
    /// it is the centre of the canvas.
    ///
    /// The box reads the selection's data first, off-screen elements
    /// included, and the culled set while that data is still on its way.
    fn keyboard_menu_anchor(&self) -> ambre_core::Point<Px<View>> {
        let canvas = Rect::from_origin_size(Point::ZERO, self.cam.size);
        let world = self
            .selection_data
            .iter()
            .filter(|e| self.selection.contains(&e.id))
            .map(|e| e.bounds)
            .reduce(|a, b| a.union(b))
            .or_else(|| super::tool::selection_bounds(&self.selection, &self.display));
        let at = world.map_or(canvas.center(), |w| {
            let screen = world_rect_to_screen(w, &self.cam);
            let gap = f64::from(ambre_commands::shared::MENU_GAP.get());
            Point::new(
                (screen.x1 + gap).clamp(canvas.x0, canvas.x1),
                screen.y0.clamp(canvas.y0, canvas.y1),
            )
        });
        // A canvas pixel is an `f32` on the page.
        ambre_core::Point::new(Px::<View>::new(at.x as f32), Px::<View>::new(at.y as f32))
    }

    /// Tell the keyboard pipe whether a key on it is typed text
    /// (`TOILE-UI-393`). It is while an editor is open, or while a document
    /// embedded in the board holds the focus. It is already while a new text
    /// waits for its editor (`TOILE-UI-528`), and while the element selected
    /// takes the character (`TOILE-UI-060`). Otherwise a bare key arms a tool.
    /// An embedded board leaves the pipe to the document around it.
    pub(super) fn sync_pipe_typing(&self) {
        if self.embedded {
            return;
        }
        let typing = ambre_canvas::Typing::text_if(
            (self.editor.is_some() && !self.edit_closing)
                || self.awaits_editor()
                || self.types_into().is_some()
                || self.embed_focus.current().is_some(),
        );
        if typing != self.text_input.typing() {
            self.text_input.set_typing(typing);
        }
    }

    /// Whether a key on the keyboard pipe is typed text (`TOILE-UI-393`).
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn pipe_typing(&self) -> bool {
        self.text_input.typing() == ambre_canvas::Typing::Text
    }

    /// Announce the selection through the shared live region (`CHROME-023`).
    /// A lone element waits for its data, which carries its kind and text.
    pub(super) fn announce_selection(&self) {
        let text = if self.selection.is_empty() && !self.arrows.is_empty() {
            super::a11y::arrows_announcement(&self.arrows, &self.display)
        } else {
            super::a11y::selection_announcement(&self.selection, &self.selection_data)
        };
        if let Some(text) = text {
            self.text_input.announce(&text);
        }
    }

    /// Ask Logic for the count of the whole board, which the band shows
    /// while nothing is selected (`TOILE-UI-107`).
    pub(super) fn ask_board_count(&mut self) {
        self.send_edit(ToileCommand::RequestSelectionStats {
            ids: Vec::new(),
            kind: StatsRequestKind::BoardCount,
        });
    }

    /// Clear the status-bar aggregates (`toile-status-bar`) on an empty
    /// selection. Wasm-only (leptos signal); a host no-op keeps `plan_repaint`
    /// cfg-agnostic.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn clear_sel_stats(&self) {
        self.sel_stats.set(None);
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn clear_sel_stats(&self) {}

    /// Drain a context-menu command the shell forwarded and apply it against the
    /// live selection (`toile-status-bar`). Wasm-only; a host no-op keeps
    /// `update` cfg-agnostic.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn drain_menu_cmd(&mut self) {
        let Some(id) = self.menu_cmd.get_untracked() else {
            return;
        };
        self.menu_cmd.set(None);
        self.apply_menu_command(id);
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn drain_menu_cmd(&mut self) {}

    /// Drain the writes of the panel and of the selection bar, in the order
    /// the user made them. The DOM cannot name the selection, so the view
    /// attaches it here. Wasm-only; a host no-op keeps `update` cfg-agnostic.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn drain_panel_edits(&mut self) {
        let edits = self.panel_edits.try_update_untracked(std::mem::take);
        for edit in edits.unwrap_or_default() {
            self.apply_panel_edit(edit);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn drain_panel_edits(&mut self) {}

    /// Send a write of the board section as its one command. Then publish
    /// the look of the board on change, for the panel and the status bar.
    /// Wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn trade_board(&mut self) {
        let held = self.board.get_untracked();
        self.adopt_board(held);
        let look = self.board_look();
        if held != look {
            self.board.set(look);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn trade_board(&mut self) {}

    /// Take what the shell left in the look of the board. First the snap
    /// the account keeps (`TOILE-UI-434`), then a write of the board
    /// section, sent as its one command.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn adopt_board(&mut self, held: super::grid::BoardLook) {
        if let Some(snap) = held.kept {
            self.set_snap(snap);
        }
        if let Some(edit) = held.asked {
            self.send_edit(ToileCommand::EditBoard(edit));
        }
    }

    /// Set the snap of this user, for the view and its gestures.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn set_snap(&mut self, snap: super::grid::SnapToGrid) {
        self.snap = snap;
        self.machine.set_snap(snap);
    }

    /// The look of the board, as the last frame carries it, and the grid
    /// and the snap of this user.
    pub fn board_look(&self) -> super::grid::BoardLook {
        super::grid::BoardLook {
            unit: self.display.grid_unit,
            grid: self.grid,
            snap: self.snap,
            ground: self.display.ground,
            asked: None,
            kept: None,
            pointer: self.pointer_mode,
        }
    }

    /// The step a gesture lands on now, `None` when it lands free.
    pub(super) fn snap_step(&self) -> Option<Px<Board>> {
        super::grid::snap_step(self.grid, self.snap, self.cam.zoom, self.display.grid_unit)
    }

    /// Send one write of the panel as its one command, so one write is one
    /// undo step. The command names the field alone: the Logic thread lays it
    /// over the state it holds (`CHROME-688`). A look goes to the elements or
    /// the arrows the write names, and never to the selection of now
    /// (`TOILE-UI-540`). A locked element is named too: the refusal belongs to
    /// the write (`TOILE-UI-182`). The selection stays as it was
    /// (`TOILE-UI-176`, `TOILE-UI-181`).
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn apply_panel_edit(&mut self, edit: crate::ui::panel::PanelEdit) {
        use crate::ui::panel::PanelEdit;
        use crate::ui::style::Styled;
        let command = match edit {
            PanelEdit::Text(on, edit) => return self.apply_text_edit(on, edit),
            PanelEdit::Switch(Styled::Letters(id), change) => {
                if self.dresses(&id) {
                    self.switch_edit(change);
                }
                return;
            }
            PanelEdit::Switch(Styled::Elements(ids), edit) => {
                ToileCommand::SwitchText { ids, edit }
            }
            PanelEdit::Switch(Styled::Arrows(_), _) => return,
            PanelEdit::Place(id, field) => ToileCommand::PlaceElement { id, field },
            PanelEdit::Layout(id, edit) => ToileCommand::EditLayout { frame: id, edit },
            PanelEdit::Chart(id, write) => ToileCommand::EditChart { id, write },
            PanelEdit::Look(Styled::Elements(ids), edits) => {
                ToileCommand::RestyleElements { ids, edits }
            }
            PanelEdit::Look(Styled::Letters(id), edits) => ToileCommand::RestyleElements {
                ids: vec![id],
                edits,
            },
            PanelEdit::Look(Styled::Arrows(ids), edits) => {
                ToileCommand::RestyleConnectors { ids, edits }
            }
        };
        self.send_edit(command);
        self.needs_full = true;
    }

    /// Republish the floating selection toolbar's placement + flags
    /// (`toile-styles`). Transform-synced: recomputed every frame
    /// from the live selection x camera so the bar tracks pan/zoom. Hidden
    /// (`None`) on an empty selection, an active gesture (move/resize/rotate), a
    /// pan, or an open editor of a caption or a title. Written only on change to avoid needless
    /// reactive churn while idle. Wasm-only; a host no-op keeps `update`
    /// cfg-agnostic.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn publish_float_bar(&self) {
        let next = self.float_bar_at(canvas_client_offset());
        // A drag hides the bar at once, whatever the data (`TOILE-UI-170`).
        let waits =
            self.selection_held() == super::state::SelectionHeld::Part && !self.machine.is_active();
        if !waits && self.float_bar.get_untracked() != next {
            self.float_bar.set(next);
        }
        self.publish_panel_models();
    }

    /// Republish what the context panel reads: the common style and the
    /// scope of the selection (`ambre-spec-shell.md` section 2). Each is a
    /// pure function of the selection and its data, written only on change,
    /// so a steady selection wakes nothing. A point a key placed the menu at
    /// stays as it was.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn publish_panel_models(&self) {
        if self.selection_held() == super::state::SelectionHeld::Part {
            return;
        }
        let model = self.panel_model();
        if self.style_model.get_untracked() != model {
            self.style_model.set(model);
        }
        let mut scope = self.menu_scope();
        scope.keyed = self.ctx_scope.get_untracked().keyed;
        if self.ctx_scope.get_untracked() != scope {
            self.ctx_scope.set(scope);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn publish_float_bar(&self) {}
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn publish_panel_models(&self) {}

    /// How much of the selection the view has the data of. Over a part, the panel
    /// and the bar then keep what they show, and the elements they show it
    /// with (`TOILE-UI-602`). With the data of a part alone, the bar would
    /// stand over that part (`TOILE-UI-603`). An edit names its own shape
    /// (`TOILE-UI-540`).
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn selection_held(&self) -> super::state::SelectionHeld {
        let held = |id| self.selection_data.iter().any(|e| &e.id == id);
        <super::state::SelectionHeld as ambre_core::Flag>::from_bool(
            self.selection.iter().all(held),
        )
    }

    /// What the panel and the bar show: the text under edit, the selected
    /// elements, else the selected arrows. With both, the panel speaks of the
    /// elements (`TOILE-UI-525`): a note has no border, and its panel
    /// says nothing of the line of an arrow.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn panel_model(&self) -> Option<super::style::StyleModel> {
        self.edited_model().or_else(|| {
            if self.selection.is_empty() {
                super::style::arrow_style_scope(&self.arrows, &self.display)
            } else {
                let mut model =
                    super::style::style_scope_for(&self.selection, &self.selection_data)?;
                model.hold_texts(&self.selection_texts);
                model.marks = self.marks();
                Some(model)
            }
        })
    }

    /// The strips a fit keeps clear of, from what each floating surface of
    /// the shell last measured of itself (`ZOOM-011`). The host build mounts
    /// no chrome, so nothing covers its canvas.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn fit_clearance(&self) -> kurbo::Insets {
        let clear = ambre_chrome::cover::canvas_clearance(&self.cover.get_untracked());
        kurbo::Insets {
            x0: f64::from(clear.left.get()),
            y0: f64::from(clear.top.get()),
            x1: f64::from(clear.right.get()),
            y1: f64::from(clear.bottom.get()),
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn fit_clearance(&self) -> kurbo::Insets {
        kurbo::Insets::ZERO
    }

    /// The floating bar this frame shows, with the canvas at `offset` in the
    /// page. None while a move, a resize or a rotate is in flight, so the bar
    /// does not follow the preview (`TOILE-UI-170`). None over a caption and a
    /// title under edit, which carry no look.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn float_bar_at(
        &self,
        canvas_origin: ambre_core::Point<ambre_core::Px<ambre_core::Css>>,
    ) -> Option<super::floatbar::FloatBar> {
        if self.machine.is_active()
            || self.arrow_drag.is_some()
            || self.panning.is_some()
            || self
                .editor
                .as_ref()
                .is_some_and(|editor| editor.dressed().is_none())
        {
            return None;
        }
        if self.selection.is_empty() {
            return super::floatbar::over_arrows(
                &self.arrows,
                &self.display,
                &self.cam,
                canvas_origin,
            );
        }
        super::floatbar::build_floatbar(
            &self.selection,
            &self.selection_data,
            &self.cam,
            canvas_origin,
        )
        .map(|bar| super::floatbar::FloatBar {
            lead: self.just_pasted.lead(&self.selection, &self.selection_data),
            ..bar
        })
    }
}

impl ToileView {
    /// Send one change of the look of a text (`TOILE-UI-514`). Under edit it
    /// goes to the letters or the paragraphs selected, else to each whole text
    /// `on` names. The place in height is a field of the element, so it is one
    /// command under edit too. Letters whose editor closed since take
    /// nothing, and neither does the whole text around them.
    #[cfg(any(test, target_arch = "wasm32"))]
    fn apply_text_edit(&mut self, on: super::style::Styled, edit: crate::message::TextEdit) {
        use super::style::Styled;
        let ids = match on {
            Styled::Letters(id) if matches!(edit, crate::message::TextEdit::Place(_)) => vec![id],
            Styled::Letters(id) => {
                if self.dresses(&id) {
                    self.format_edit(edit);
                }
                return;
            }
            Styled::Elements(ids) => ids,
            Styled::Arrows(_) => return,
        };
        self.send_edit(ToileCommand::FormatText { ids, edit });
        self.needs_full = true;
    }

    /// Whether the open editor holds the letters of `id`, with their looks.
    #[cfg(any(test, target_arch = "wasm32"))]
    fn dresses(&self, id: &Id<Element>) -> bool {
        let open = self.editor.as_ref().filter(|ed| ed.dressed().is_some());
        open.and_then(|ed| ed.target().element()) == Some(id)
    }

    /// A canvas screen point in the viewport a `position: fixed` DOM overlay is
    /// placed in, the same mapping as the floating selection toolbar. Both are
    /// CSS pixels (`CANVAS-032`), so only the canvas offset applies.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn css_point(&self, screen: Point) -> Point {
        let origin = canvas_client_offset();
        Point::new(
            f64::from(origin.x.get()) + screen.x,
            f64::from(origin.y.get()) + screen.y,
        )
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn css_point(&self, screen: Point) -> Point {
        screen
    }

    /// Apply the tool the DOM palette / keyboard selected (`toile-tools`). If the
    /// shared signal differs from the machine's current tool, switch (which
    /// cancels any in-flight gesture and marks a full repaint). Wasm-only; a host
    /// no-op keeps `update` cfg-agnostic.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn apply_active_tool(&mut self) {
        let tool = self.active_tool.get_untracked();
        if tool != self.machine.tool() {
            self.set_tool(tool);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn apply_active_tool(&mut self) {}

    /// Trade the zoom with the shared `zoom` signal (`toile-tools`). A value
    /// the view did not publish is a preset the chip picked: the camera zooms
    /// to it about the screen center. Then the camera's zoom is published, on
    /// change only, so the readout tracks pan and zoom. Wasm-only; a host
    /// no-op keeps `update` cfg-agnostic.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn publish_zoom(&mut self) {
        let asked = self.zoom.get_untracked().get();
        if (asked - self.zoom_published.get()).abs() > f64::EPSILON {
            self.cam.zoom_by_center(asked / self.cam.zoom.get());
            self.needs_full = true;
            self.queue_viewport();
        }
        let shown = self.cam.zoom_engine().factor();
        self.zoom_published = shown;
        if self.zoom.get_untracked() != shown {
            self.zoom.set(shown);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn publish_zoom(&mut self) {}
}
