//! The commands of the context menu and the keyboard, applied to the board.

use super::*;

impl ToileView {
    /// Run the command a chord of the panel names, as a press of its row
    /// does (`CHROME-345`). One the selection refuses says why
    /// (`TOILE-UI-599`).
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn run_chord(&mut self, id: ambre_core::StaticKey<ambre_core::Commands>) {
        // Without the data of the selection, the Logic thread judges alone.
        let off = (self.selection_held() == super::state::SelectionHeld::Whole)
            .then(|| self.menu_scope().why_off(id));
        if let Some(reason) = off.flatten() {
            self.notices.publish(ambre_commands::shown(&reason));
            return;
        }
        self.apply_menu_command(id);
    }
    #[cfg(not(any(test, target_arch = "wasm32")))]
    pub(super) fn run_chord(&mut self, _id: ambre_core::StaticKey<ambre_core::Commands>) {}

    /// Turn a menu `StaticKey<Commands>` into board mutation(s). `Select all`
    /// is a UI-only intent serviced here, and the shell serves the clipboard
    /// (`TOILE-UI-544`). Every other id is resolved against the selection by
    /// `menu::resolve_menu_command` and emitted. The shell reaches it through
    /// `drain_menu_cmd` on wasm; the host tests call it directly.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn apply_menu_command(&mut self, id: StaticKey<Commands>) {
        use super::menu_bar as mb;

        // Top menu bar / zoom control ids (`toile-menus`). Undo / redo and the
        // presentation entry point resolve to a direct board command via the
        // host-tested `menu_bar_edit`. The zoom actions below are local-transform
        // intents that never reach Logic (only the resulting `SetViewport` cull
        // request does).
        if let Some(cmd) = mb::menu_bar_edit(id) {
            self.send_edit(cmd);
            return;
        }
        match id {
            // The View menu's comments entry (`toile-comments` section 4): open
            // the panel on the whole board. UI-only, like the zoom actions.
            mb::COMMENTS => {
                self.show_comments_panel();
                return;
            }
            // The Present menu's deck entry (`toile-presentation` section 4):
            // open the ordering panel. UI-only, like the comments entry.
            mb::DECK => {
                self.show_deck_panel();
                return;
            }
            // Start on the selected frame; the Logic thread finds its slide,
            // and the first slide stands in for a selection of no frame
            // (`TOILE-UI-468`).
            // The show with the presenter view: the window opens once the
            // show has begun (`TOILE-UI-487`).
            mb::PRESENT_VIEW => {
                self.open_presenter_view();
                self.send_edit(ToileCommand::EnterPresent);
                return;
            }
            mb::PRESENT_FROM => {
                let cmd = match self.selection.first() {
                    Some(id) => ToileCommand::EnterPresentAt(id.clone()),
                    None => ToileCommand::EnterPresent,
                };
                self.send_edit(cmd);
                return;
            }
            mb::NEW_SLIDE => {
                self.add_slide(crate::message::SlideFormat::Current);
                return;
            }
            mb::INSERT_CHART => {
                self.insert_chart();
                return;
            }
            mb::COPY_CHART_PICTURE | mb::SAVE_CHART_PICTURE => {
                self.take_picture(id);
                return;
            }
            mb::ZOOM_IN => {
                self.cam.step_zoom(ambre_core::ZoomStep::In);
                self.needs_full = true;
                self.queue_viewport();
                return;
            }
            mb::ZOOM_OUT => {
                self.cam.step_zoom(ambre_core::ZoomStep::Out);
                self.needs_full = true;
                self.queue_viewport();
                return;
            }
            mb::ZOOM_RESET => {
                self.cam.step_zoom(ambre_core::ZoomStep::Reset);
                self.needs_full = true;
                self.queue_viewport();
                return;
            }
            mb::ZOOM_FIT => {
                // Fit the whole board: ask Logic for the union of every element's
                // bounds (empty ids = whole-board extent) and frame it on reply.
                self.pending_fit = true;
                self.send_edit(ToileCommand::RequestSelectionStats {
                    ids: Vec::new(),
                    kind: StatsRequestKind::Fit,
                });
                return;
            }
            mb::ZOOM_TO_SELECTION => {
                if self.selection.is_empty() {
                    self.notices
                        .publish(ambre_commands::shown(&NOTHING_TO_ZOOM));
                } else {
                    self.pending_fit = true;
                    self.send_edit(ToileCommand::RequestSelectionStats {
                        ids: self.selection.clone(),
                        kind: StatsRequestKind::Fit,
                    });
                }
                return;
            }
            // Wheel navigation preference (`toile-viewport`): pure view-local
            // state, no viewport change and no Logic round-trip. A forced mode
            // overrides auto-detect.
            mb::POINTER_AUTO => {
                self.pointer_mode = PointerMode::Auto;
                return;
            }
            mb::POINTER_MOUSE => {
                self.pointer_mode = PointerMode::Mouse;
                return;
            }
            mb::POINTER_TRACKPAD => {
                self.pointer_mode = PointerMode::Trackpad;
                return;
            }
            // The grid of this user, view state alone (`CHROME-149`). A
            // hidden grid also holds back the snap.
            mb::GRID => {
                self.grid = self.grid.toggled();
                self.machine.set_grid(self.grid);
                self.needs_full = true;
                return;
            }
            // The snap of this user, a setting of the account that writes
            // nothing to the board (`CHROME-149`, `TOILE-UI-434`). The shell
            // reads it off the look of the board and keeps it.
            mb::SNAP => {
                self.set_snap(self.snap.toggled());
                return;
            }
            _ => {}
        }

        // Clearing a link needs the selection, which a menu id does not carry,
        // so the view attaches it here (`toile-links`). Setting one goes to the
        // shell, which owns the chooser.
        if id == mb::LINK_CLEAR {
            if let [target] = self.selection.as_slice() {
                self.send_edit(ToileCommand::SetLink {
                    id: target.clone(),
                    link: None,
                });
                self.needs_full = true;
            }
            return;
        }
        if id == super::menu::SELECT_ALL {
            self.select_all();
            return;
        }
        if id == super::menu::EDIT_TEXT {
            if !self.edit_text() {
                self.notices.publish(ambre_commands::shown(&NO_TEXT_HERE));
            }
            return;
        }
        // A line is an arrow's alone, so the elements selected with it keep
        // theirs (`TOILE-UI-559`).
        if arrow::LINES.contains(&id) || arrow::HEADS.contains(&id) {
            let edit = arrow::WireLook::of(&self.arrows, &self.display).and_then(|w| w.edit(id));
            match edit {
                Some(edit) => {
                    self.send_edit(ToileCommand::EditWires {
                        ids: self.arrows.clone(),
                        edit,
                    });
                    self.needs_full = true;
                }
                None => self.notices.publish(ambre_commands::shown(&NO_ARROW)),
            }
            return;
        }
        // A removal the selection's membership cannot honour says so, rather
        // than send a command Logic would answer with nothing (`TOILE-UI-153`).
        if id == super::menu::REMOVE_FROM_FRAME
            && !self
                .selection
                .iter()
                .any(|s| self.selection_framed.contains(s))
        {
            self.notices.publish(ambre_commands::shown(&NO_FRAME_HOLDS));
            return;
        }
        // With arrows alone selected the ordinary resolution would answer
        // nothing. An arrow has a table of its own (`toile-connectors`).
        let cmds = match self.selection.as_slice() {
            [] if !self.arrows.is_empty() => arrow::arrow_command_for(id, &self.arrows),
            _ => match super::menu::resolve_menu_command(
                id,
                &self.selection,
                self.group_scope.as_ref(),
                &self.selection_data,
                &self.display,
            ) {
                Some(cmds) => cmds,
                // An id the resolver does not know is refused, never treated as
                // a view-only intent (`TOILE-UI-152`).
                None => {
                    tracing::warn!("Toile: unknown menu command id {id:?}");
                    return;
                }
            },
        };
        if id == super::menu::ADD_TO_FRAME && cmds.is_empty() {
            self.notices
                .publish(ambre_commands::shown(&NO_FRAME_CONTAINS));
            return;
        }
        if id == super::menu::SPLIT_LINES && cmds.is_empty() {
            self.notices.publish(ambre_commands::shown(&NO_LINES));
            return;
        }
        if crate::ui::combine::ALL.contains(&id) && cmds.is_empty() {
            self.notices.publish(ambre_commands::shown(&NO_SHAPES));
            return;
        }
        // A refused command ends the sequence: a cut whose copy went nowhere
        // deletes nothing (`UI-THREAD-045`).
        let mut sent_all = true;
        let arrows = if self.selection.is_empty() {
            Vec::new()
        } else {
            self.arrows.clone()
        };
        for mut cmd in cmds {
            // The shape made of the others takes the selection from them.
            if let ToileCommand::BooleanOp { correlate, .. } = &mut cmd {
                *correlate = Some(self.next_create_token);
                self.next_create_token = self.next_create_token.next();
                self.select_on_create = *correlate;
            }
            if !self.send_edit(arrow::with_arrows(cmd, &arrows)) {
                sent_all = false;
                break;
            }
        }
        // The entry does what its `Del` chord does, so the deleted ids leave
        // the selection here too (`TOILE-UI-052`).
        if id == super::menu::DELETE && sent_all {
            self.selection.clear();
            self.arrows.clear();
        }
        self.needs_full = true;
    }

    /// Add a slide of the shape `format` after the current one, which the
    /// selection names (`TOILE-UI-551`). The first slide of a board lies in
    /// the middle of the view. A show plays the slides and adds none.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn add_slide(&mut self, format: crate::message::SlideFormat) {
        if self.present.is_presenting() {
            return;
        }
        self.send_edit(ToileCommand::AddSlide {
            near: self.selection.first().cloned(),
            at: self.cam.center,
            format,
        });
    }

    /// Select every displayed element (local, never synced). Shared by `Ctrl+A`
    /// and the context-menu "Select all" entry (`toile-selection`).
    pub(super) fn select_all(&mut self) {
        // The whole board, not the culled viewport (`TOILE-UI-033`): Logic
        // answers the ids, and the answer selects them.
        if self.send_edit(ToileCommand::RequestBoardIds) {
            self.select_all_pending = true;
        }
    }
}
