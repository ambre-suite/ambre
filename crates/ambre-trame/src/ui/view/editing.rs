//! TrameView: the input while a cell is in edit, and the pointer inside the
//! inline editor.

use super::*;
use ambre_canvas::PointerButton;
use ambre_commands::{Key, KeyChar};
use ambre_core::index::Delta;
use ambre_core::{Doc, Point, Px, View};
use ambre_draw::Consumed;

impl TrameView {
    /// Map a logical pointer position into the open editor's local (text-relative)
    /// frame, for a pointer intent the shared core resolves against its layout.
    fn editor_local_point(&self, at: Point<Px<View>>) -> Option<Point<Px<Doc>>> {
        let ed = self.editor.as_ref()?;
        let text = renderer::edit_origin(&self.state, ed, self.editor_field?);
        let past = |v: Px<View>, from: f64| (f64::from(v.get()) - from).max(0.0) as f32;
        Some(Point::new(
            Px::<Doc>::new(past(at.x, text.x)),
            Px::<Doc>::new(past(at.y, text.y)),
        ))
    }

    /// True when logical pixel `at` falls on the edit field, as the last paint
    /// drew it: the gate for in-cell mouse text selection vs. committing.
    pub(crate) fn pointer_in_editor(&self, at: Point<Px<View>>) -> bool {
        let Some(ed) = self.editor.as_ref() else {
            return false;
        };
        if self.editor_is_away() {
            return false;
        }
        match self.editor_field {
            Some(field) => field.contains(ambre_draw::Point::new(
                f64::from(at.x.get()),
                f64::from(at.y.get()),
            )),
            // The session opened since the last paint.
            None => self.state.cell_at(at) == Some(ed.at),
        }
    }

    /// Turn the reference the caret touches to its next anchored form
    /// (`TRAME-UI-255`), from `F4` or the `$` button (`TRAME-UI-364`).
    pub(crate) fn turn_anchors(&mut self) {
        self.pick = None;
        if let Some(ed) = self.editor.as_mut() {
            ed.rewrite(ambre_xlsx::formula::cycle_anchors);
        }
        self.reset_blink();
    }

    /// Input routing while editing a cell.
    pub(crate) fn handle_input_editing(&mut self, ev: &InputEvent) -> Consumed {
        // Whatever follows a picked reference ends the pick, a move of the
        // pointer apart.
        if !matches!(
            ev,
            InputEvent::PointerMove { .. } | InputEvent::PointerUp { .. }
        ) {
            self.pick = None;
        }
        match ev {
            InputEvent::Text { text } => {
                // Queue the insertion; the shared editor applies it at the paint
                // flush and the formula bar mirrors `ed.text()` there (frame.rs).
                if let Some(ed) = self.editor.as_mut() {
                    ed.insert(text);
                }
                self.reset_blink();
                Consumed::Yes
            }
            InputEvent::CompositionUpdate { text } => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.set_compose(text);
                }
                self.reset_blink();
                Consumed::Yes
            }
            InputEvent::CompositionEnd { text } => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.commit_compose(text);
                }
                self.reset_blink();
                Consumed::Yes
            }
            // A press inside the edited cell starts a mouse text selection; a
            // press outside commits and reselects the clicked cell.
            InputEvent::PointerDown {
                at,
                button: PointerButton::Primary,
                ..
            } => {
                if self.pointer_in_editor(*at) {
                    if let Some(local) = self.editor_local_point(*at)
                        && let Some(ed) = self.editor.as_mut()
                    {
                        ed.point_down(local);
                    }
                    self.editor_text_drag = true;
                    self.reset_blink();
                    return Consumed::Yes;
                }
                // Press outside: commit (deferred to the paint flush) and let the
                // click select the cell under it.
                self.pending_commit = Some(PendingCommit::Stay);
                self.edit_dirty = true;
                self.text_input.focus();
                if let Some(at) = self.state.cell_at(*at) {
                    self.select_cell(at);
                }
                Consumed::Yes
            }
            // Drag inside the edited cell extends the text selection.
            InputEvent::PointerMove { at } if self.editor_text_drag => {
                if let Some(local) = self.editor_local_point(*at)
                    && let Some(ed) = self.editor.as_mut()
                {
                    ed.point_drag(local);
                }
                self.reset_blink();
                Consumed::Yes
            }
            InputEvent::PointerUp { .. } if self.editor_text_drag => {
                self.editor_text_drag = false;
                Consumed::Yes
            }
            // Double-click inside the edited cell selects the word under it.
            InputEvent::DoubleClick { at } if self.pointer_in_editor(*at) => {
                if let Some(local) = self.editor_local_point(*at)
                    && let Some(ed) = self.editor.as_mut()
                {
                    ed.word_at(local);
                }
                self.reset_blink();
                Consumed::Yes
            }
            // A right-click commits and selects the cell under the cursor, so the
            // DOM context menu opens on it. We don't preventDefault (the
            // `contextmenu` listener owns the menu).
            InputEvent::PointerDown {
                at,
                button: PointerButton::Secondary,
                ..
            } => {
                self.pending_commit = Some(PendingCommit::Stay);
                self.edit_dirty = true;
                self.text_input.focus();
                if let Some(at) = self.state.cell_at(*at) {
                    self.select_cell(at);
                }
                Consumed::No
            }
            InputEvent::Key { key, mods } => {
                // By word, and to the ends of the line and of the text, as the
                // keyboard of the machine asks (`TRAME-UI-383`).
                if let Some(chord) = ambre_commands::text_chord(*key, *mods) {
                    let shift = mods.contains(ambre_commands::ModifierKeys::SHIFT);
                    let select = ambre_canvas::Extend::select_if(shift);
                    let Some(intent) = ambre_canvas::EditIntent::of_chord(chord, select) else {
                        return Consumed::No;
                    };
                    if let Some(ed) = self.editor.as_mut() {
                        ed.push(intent);
                    }
                    self.reset_blink();
                    return Consumed::Yes;
                }
                // Ctrl/Cmd+Enter fills the whole selection with the typed value;
                // Ctrl/Cmd+A selects the whole buffer; other command chords
                // (Ctrl/Cmd+X) fall through to the chrome keymap.
                if mods.contains(ambre_commands::ModifierKeys::PRIMARY) && *key != Key::Delete {
                    if *key == Key::Enter {
                        // Deferred: the fill reads the buffer after the paint flush.
                        // `edit_dirty` schedules that paint (else it would wait for
                        // the blink tick).
                        self.pending_commit = Some(PendingCommit::Fill);
                        self.edit_dirty = true;
                        return Consumed::Yes;
                    }
                    if *key == Key::Char(KeyChar::A) {
                        if let Some(ed) = self.editor.as_mut() {
                            ed.select_all();
                        }
                        self.reset_blink();
                        return Consumed::Yes;
                    }
                    return Consumed::No;
                }
                // Enter mode: a bare arrow commits and moves, as Excel and Calc
                // do after a typed entry (`TRAME-UI-214`).
                if self.edit_mode == EditMode::Enter && *mods == ambre_commands::ModifierKeys::NONE
                {
                    let step = match *key {
                        Key::ArrowUp => Some((Delta::<Row>::new(-1), Delta::<Col>::ZERO)),
                        Key::ArrowDown => Some((Delta::<Row>::new(1), Delta::<Col>::ZERO)),
                        Key::ArrowLeft => Some((Delta::<Row>::ZERO, Delta::<Col>::new(-1))),
                        Key::ArrowRight => Some((Delta::<Row>::ZERO, Delta::<Col>::new(1))),
                        _ => None,
                    };
                    if let Some((rows, cols)) = step {
                        self.pending_commit = Some(PendingCommit::Nav(rows, cols));
                        self.edit_dirty = true;
                        return Consumed::Yes;
                    }
                }
                match *key {
                    // F2 turns Enter mode into Edit mode and back (`TRAME-UI-214`).
                    Key::F(ambre_commands::FunctionKey::F2) => {
                        let text = self.editor.as_ref().map(|ed| ed.text());
                        self.edit_mode = self.edit_mode.toggled(&text.unwrap_or_default());
                        Consumed::Yes
                    }
                    // F4 turns the reference under the caret to its next
                    // anchored form (`TRAME-UI-255`).
                    Key::F(ambre_commands::FunctionKey::F4)
                        if *mods == ambre_commands::ModifierKeys::NONE =>
                    {
                        self.turn_anchors();
                        Consumed::Yes
                    }
                    // Alt+Enter inserts a newline (multi-line cell); a bare Enter
                    // commits and moves down (spreadsheet convention).
                    Key::Enter if mods.contains(ambre_commands::ModifierKeys::ALT) => {
                        if let Some(ed) = self.editor.as_mut() {
                            ed.newline();
                        }
                        self.reset_blink();
                        Consumed::Yes
                    }
                    // Enter / Tab commit and move (spreadsheet). The commit is
                    // deferred to the paint flush so the queued edits are applied
                    // before the buffer is read (`trame-cell-editing`).
                    Key::Enter => {
                        self.pending_commit =
                            Some(PendingCommit::Nav(Delta::<Row>::new(1), Delta::<Col>::ZERO));
                        self.edit_dirty = true;
                        Consumed::Yes
                    }
                    Key::Tab => {
                        self.pending_commit =
                            Some(PendingCommit::Nav(Delta::<Row>::ZERO, Delta::<Col>::new(1)));
                        self.edit_dirty = true;
                        Consumed::Yes
                    }
                    Key::Escape => {
                        self.cancel_edit();
                        Consumed::Yes
                    }
                    Key::Backspace => {
                        if let Some(ed) = self.editor.as_mut() {
                            ed.backspace();
                        }
                        self.reset_blink();
                        Consumed::Yes
                    }
                    // Delete removes the selection, else the char after the caret.
                    // Shift+Delete is "cut": let it fall through so the browser
                    // fires the `cut` clipboard event the host listens for.
                    Key::Delete if !mods.contains(ambre_commands::ModifierKeys::SHIFT) => {
                        if let Some(ed) = self.editor.as_mut() {
                            ed.delete_forward();
                        }
                        self.reset_blink();
                        Consumed::Yes
                    }
                    // Shift extends the selection; a bare arrow collapses it.
                    Key::ArrowLeft => {
                        if let Some(ed) = self.editor.as_mut() {
                            if mods.contains(ambre_commands::ModifierKeys::SHIFT) {
                                ed.extend_left()
                            } else {
                                ed.move_left()
                            }
                        }
                        self.reset_blink();
                        Consumed::Yes
                    }
                    Key::ArrowRight => {
                        if let Some(ed) = self.editor.as_mut() {
                            if mods.contains(ambre_commands::ModifierKeys::SHIFT) {
                                ed.extend_right()
                            } else {
                                ed.move_right()
                            }
                        }
                        self.reset_blink();
                        Consumed::Yes
                    }
                    Key::Home => {
                        if let Some(ed) = self.editor.as_mut() {
                            if mods.contains(ambre_commands::ModifierKeys::SHIFT) {
                                ed.extend_home()
                            } else {
                                ed.move_home()
                            }
                        }
                        self.reset_blink();
                        Consumed::Yes
                    }
                    Key::End => {
                        if let Some(ed) = self.editor.as_mut() {
                            if mods.contains(ambre_commands::ModifierKeys::SHIFT) {
                                ed.extend_end()
                            } else {
                                ed.move_end()
                            }
                        }
                        self.reset_blink();
                        Consumed::Yes
                    }
                    // Up/Down move the caret between lines inside the edit (a
                    // multi-line cell); Shift extends the selection. Cell nav by
                    // arrows only applies when NOT editing.
                    Key::ArrowUp => {
                        if let Some(ed) = self.editor.as_mut() {
                            if mods.contains(ambre_commands::ModifierKeys::SHIFT) {
                                ed.extend_up()
                            } else {
                                ed.move_up()
                            }
                        }
                        self.reset_blink();
                        Consumed::Yes
                    }
                    Key::ArrowDown => {
                        if let Some(ed) = self.editor.as_mut() {
                            if mods.contains(ambre_commands::ModifierKeys::SHIFT) {
                                ed.extend_down()
                            } else {
                                ed.move_down()
                            }
                        }
                        self.reset_blink();
                        Consumed::Yes
                    }
                    // Printable keys fall through to the textarea -> `Text`.
                    _ => Consumed::No,
                }
            }
            _ => Consumed::No,
        }
    }
}
