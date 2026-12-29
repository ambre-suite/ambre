//! The keyboard input of the board.

use super::super::arrow;
use super::*;
use crate::message::{PlacedBy, RankStep};

impl ToileView {
    /// Release of a key the board held. `Space` is the only one: it arms the
    /// pan, and the release gives the board back to its tool (`TOILE-UI-256`).
    /// A pan already under the pointer is ended with it, so the drag does not
    /// outlive the key that started it.
    pub(super) fn handle_key_up(&mut self, key: Key) -> Consumed {
        if key != Key::Space {
            return Consumed::No;
        }
        self.space_down = false;
        if self.machine.tool() != Tool::Hand {
            self.panning = None;
        }
        Consumed::Yes
    }

    /// Keyboard shortcuts (`toile-tools`). Modifiers ride the event:
    /// `ctrl || meta` is the command chord (Ctrl on Windows/Linux, Cmd on macOS).
    /// Ctrl+C/X/V are intentionally NOT decoded here -- they ride the native
    /// clipboard events (Phase A). Answers `Consumed::Yes` for a key it takes
    /// (host `preventDefault`).
    pub(super) fn handle_key(&mut self, key: Key, mods: Flags<ModifierKeys>) -> Consumed {
        let cmd = mods.contains(ModifierKeys::PRIMARY);
        let shift = mods.contains(ModifierKeys::SHIFT);
        // A zoom chord steps the camera about the screen center, the zoom
        // entries of the View menu with it (`ZOOM-004`, `ZOOM-005`). The only
        // message it owes is the cull of the new view (`ZOOM-001`).
        if let Some(step) = ambre_commands::shared::zoom_step(key, mods) {
            self.cam.step_zoom(step);
            self.needs_full = true;
            self.queue_viewport();
            return Consumed::Yes;
        }
        // Command chords first, so a bare-key fallthrough never shadows them.
        if cmd {
            match key {
                // Undo / redo (`toile-undo`). Ctrl+Shift+Z and
                // Ctrl+Y both redo.
                Key::Char(KeyChar::Z) if shift => {
                    self.send_edit(ToileCommand::Redo);
                }
                Key::Char(KeyChar::Z) => {
                    self.send_edit(ToileCommand::Undo);
                }
                Key::Char(KeyChar::Y) => {
                    self.send_edit(ToileCommand::Redo);
                }
                // Duplicate the selection with a small diagonal nudge
                // (`toile-undo`).
                Key::Char(KeyChar::D) if !self.selection.is_empty() => {
                    self.send_edit(ToileCommand::DuplicateElements {
                        ids: self.selection.clone(),
                        delta: super::menu::duplicate_delta(),
                    });
                }
                // Group / ungroup the selection (`toile-groups`).
                // One command for the whole selection, so one undo item
                // (`TOILE-094`).
                Key::Char(KeyChar::G) if shift => {
                    if let Some(cmd) = super::menu::ungroup_chord(&self.selection) {
                        self.send_edit(cmd);
                    }
                }
                Key::Char(KeyChar::G) if !self.selection.is_empty() => {
                    self.send_edit(ToileCommand::GroupElements {
                        ids: self.selection.clone(),
                    });
                }
                // Local select-all over every displayed element (connectors are
                // selected with their endpoints, not directly).
                Key::Char(KeyChar::A) => self.select_all(),
                // The chords the arrange rows of the panel name: Shift moves
                // to the end of the order, and the bare bracket one step
                // (`CHROME-345`, `CHROME-582`).
                // An arrow moves in the order as an element does (`TOILE-043`).
                Key::Char(c)
                    if (c == KeyChar::new('[') || c == KeyChar::new(']'))
                        && !(self.selection.is_empty() && self.arrows.is_empty()) =>
                {
                    self.run_chord(match (c == KeyChar::new(']'), shift) {
                        (true, true) => super::menu::BRING_FRONT,
                        (true, false) => super::menu::FORWARD,
                        (false, true) => super::menu::SEND_BACK,
                        (false, false) => super::menu::BACKWARD,
                    });
                }
                Key::Char(KeyChar::L) if shift && !self.selection.is_empty() => {
                    self.run_chord(super::menu::LOCK);
                }
                // The fine step of one unit, off the grid, as PowerPoint's
                // Ctrl+arrow (`TOILE-UI-426`).
                Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight
                    if !shift && !self.selection.is_empty() =>
                {
                    self.nudge(key, NudgeSize::Fine);
                }
                _ => return Consumed::No,
            }
            self.needs_full = true;
            return Consumed::Yes;
        }
        // The context-menu key, alone or with Shift, and `Shift+F10` open
        // the menu (`TOILE-UI-422`). A plain `F10` stays the browser's, as
        // in the Murmure message list.
        if let (Key::ContextMenu, ModifierKeys::NONE | ModifierKeys::SHIFT)
        | (Key::F(FunctionKey::F10), ModifierKeys::SHIFT) = (key, mods)
        {
            self.open_menu_from_keys();
            return Consumed::Yes;
        }
        // Type-to-edit: with a single sticky/text selected and no editor open, a
        // printable character enters edit and REPLACES the body (Trame-cell
        // parity, feedback). Double-click edits the existing body instead. Space
        // is excluded (it pans). The character is NOT consumed, so the textarea
        // still emits the `input` event that inserts it over the selected-all
        // body in the now-open editor.
        if matches!(key, Key::Char(_))
            && let Some(id) = self.types_into()
        {
            self.open_editor(id);
            self.push_intent(EditIntent::SelectAll);
            return Consumed::No;
        }
        // Enter opens the text of the lone note or text and keeps its body,
        // as the Text entry of the context bar does (`CHROME-338`).
        if key == Key::Enter && mods == ModifierKeys::NONE {
            return if self.edit_text() {
                Consumed::Yes
            } else {
                Consumed::No
            };
        }
        match key {
            Key::Space => {
                self.space_down = true;
                Consumed::Yes
            }
            Key::Escape => {
                // Leaving a focused embed is the whole action: the board's
                // selection survives. Escape steps out one level at a time rather
                // than also clearing what was selected (`toile-embeds`).
                //
                // This arm is reachable while an embed holds focus: `FrameHost`
                // routes every input into the focused child EXCEPT `Escape`,
                // which it hands to this view. Otherwise the key that exits the
                // child would be swallowed by it.
                if self.blur_embed() {
                    return Consumed::Yes;
                }
                // Cancel any in-flight gesture and revert an armed creation tool
                // to Select so it stops silently placing elements
                // (`toile-tools`). Republish the shared signal when the
                // tool changed, so the palette follows.
                if self.machine.escape() {
                    self.publish_active_tool();
                }
                self.preview = None;
                self.gesture_overrides.clear();
                self.gesture_commit_pending = false;
                if !self.selection.is_empty() {
                    self.selection.clear();
                }
                // A select-all still in flight would select again once its
                // answer comes (`TOILE-UI-396`).
                self.select_all_pending = false;
                // An arrow deselects on the same Escape, and an in-flight re-aim
                // is abandoned without a write (`toile-connectors`).
                self.arrows.clear();
                self.arrow_drag = None;
                // Leave any entered group scope (`toile-groups`):
                // the next click selects whole groups again.
                self.group_scope = None;
                self.needs_full = true;
                Consumed::Yes
            }
            Key::Delete | Key::Backspace => {
                let arrows = std::mem::take(&mut self.arrows);
                let ids = std::mem::take(&mut self.selection);
                if !ids.is_empty() || !arrows.is_empty() {
                    self.send_edit(arrow::with_arrows(
                        ToileCommand::DeleteElements { ids },
                        &arrows,
                    ));
                    self.needs_full = true;
                }
                Consumed::Yes
            }
            // Nudge the selection by 1 world unit (10 with Shift),
            // `toile-elements`, or along the grid of a snapping board.
            Key::ArrowLeft | Key::ArrowRight
                if ambre_commands::text_chord(key, mods)
                    == Some(ambre_commands::TextChord::Browser) =>
            {
                Consumed::No
            }
            Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight
                if !self.selection.is_empty() =>
            {
                let size = if shift {
                    NudgeSize::Large
                } else {
                    NudgeSize::Grid
                };
                self.nudge(key, size);
                Consumed::Yes
            }
            _ => Consumed::No,
        }
    }

    /// The one selected element, when the rule of its frame places it.
    fn lone_placed_by_rule(&self) -> Option<Id<Element>> {
        let [only] = self.selection.as_slice() else {
            return None;
        };
        self.display.nodes.iter().find_map(|node| match node {
            DisplayNode::Element(e) if e.id == *only => {
                (e.placed_by == PlacedBy::Rule).then(|| e.id.clone())
            }
            _ => None,
        })
    }

    /// Move the selection one nudge along the arrow `key` (`TOILE-UI-426`).
    /// On a snapping board a bare arrow reaches the next grid line, and
    /// `Shift` ten lines. Off the grid a bare arrow moves one unit, and
    /// `Shift` ten. The fine step moves one unit on any board.
    fn nudge(&mut self, key: Key, size: NudgeSize) {
        let dir = match key {
            Key::ArrowUp => Vec2::new(0.0, -1.0),
            Key::ArrowDown => Vec2::new(0.0, 1.0),
            Key::ArrowLeft => Vec2::new(-1.0, 0.0),
            _ => Vec2::new(1.0, 0.0),
        };
        // A frame that places its members gives the arrows their rank
        // (`TOILE-UI-577`).
        if let Some(id) = self.lone_placed_by_rule() {
            let step = match key {
                Key::ArrowUp | Key::ArrowLeft => RankStep::Back,
                _ => RankStep::Forth,
            };
            self.send_edit(ToileCommand::StepInLayout { id, step });
            self.needs_full = true;
            return;
        }
        let step = self.snap_step().filter(|_| size != NudgeSize::Fine);
        let on_grid = step.and_then(|step| {
            super::tool::selection_bounds(&self.selection, &self.display).map(|b| {
                let next = super::grid::nudge_on_grid(b.origin(), dir, step);
                match size {
                    // Ten lines: the next one, then nine whole steps past it.
                    NudgeSize::Large => next + dir * (9.0 * step.get()),
                    NudgeSize::Grid | NudgeSize::Fine => next,
                }
            })
        });
        let free = match size {
            NudgeSize::Large => NUDGE_LARGE,
            NudgeSize::Grid | NudgeSize::Fine => NUDGE_SMALL,
        };
        let delta = on_grid.unwrap_or_else(|| dir * free.get());
        self.send_edit(ToileCommand::MoveElements {
            ids: self.selection.clone(),
            delta,
        });
        self.needs_full = true;
    }
}
