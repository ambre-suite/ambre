//! TrameView: the life of an inline edit session, from its opening to its
//! commit or its cancel (`trame-cell-editing`).

use super::*;
use crate::message::Filled;
use ambre_core::index::Delta;

/// The sign a formula starts with.
const FORMULA_SIGN: &str = "=";

impl TrameView {
    /// Seed text for an editor opened on `at`: the cell's current text, or
    /// empty if not cached.
    pub(crate) fn cell_seed(&self, at: CellPos) -> String {
        self.state
            .cell_cache
            .get(&at)
            .map(|c| c.raw.as_str().to_owned())
            .unwrap_or_default()
    }

    /// Slide the textarea pipe onto a cell (CSS px) so the IME popup anchors
    /// there. The grid lays out in CSS px too (`CANVAS-032`).
    pub(crate) fn park_input_on(&self, at: CellPos) {
        if let Some(cell) = self.state.cell_pixel_rect(at) {
            let height = ambre_core::Px::<ambre_core::View>::new(cell.height() as f32);
            self.text_input
                .set_caret(view_point(ambre_draw::Point::new(cell.x0, cell.y0)), height);
        }
    }

    /// Open an edit session on the active cell, seeded with `seed`. Focuses the
    /// pipe (clearing its buffer) and positions it on the cell.
    ///
    /// `seed` replaces the content of the cell.
    pub(crate) fn begin_edit(&mut self, seed: String) {
        self.begin_session(seed, None);
    }

    /// Open an edit session on the text the active cell holds, as `F2` and a
    /// double-click do.
    pub(crate) fn begin_edit_on_content(&mut self) {
        let seed = self.cell_seed(self.state.active_cell());
        self.begin_session(seed.clone(), Some(seed));
    }

    /// Make the active cell a formula (`CHROME-255`). A cell not being edited
    /// opens on the sign. Over an open text the sign goes in front of it,
    /// unless it is there, and the caret stays on its letter
    /// (`TRAME-UI-254`).
    pub(crate) fn insert_function(&mut self) {
        let in_bar = self.formula.focused == BarFocus::Focused;
        if in_bar {
            // A text typed in the bar since the last frame opens its session.
            self.sync_formula_bar();
        }
        let Some(editor) = self.editor.as_mut() else {
            self.begin_edit(FORMULA_SIGN.to_owned());
            self.edit_mode = EditMode::Formula;
            return;
        };
        // An arrow commits no formula (`TRAME-UI-214`).
        if !editor.text().starts_with(FORMULA_SIGN) {
            self.edit_mode = EditMode::Formula;
        }
        if !in_bar {
            editor.lead_with(FORMULA_SIGN);
        } else if !self.formula.text.starts_with(FORMULA_SIGN) {
            // The bar owns the text while it holds the focus.
            let text = format!("{FORMULA_SIGN}{}", self.formula.text);
            editor.set_text(&text);
            self.show_formula_text(text);
        }
        self.reset_blink();
    }

    fn begin_session(&mut self, seed: String, seen: Option<String>) {
        let at = self.state.active_cell();
        if !self.open_session(at, seed.clone(), seen) {
            return;
        }
        self.editor_text_drag = false;
        self.edit_mode = EditMode::Edit;
        self.text_input.clear();
        self.text_input.focus();
        self.park_input_on(at);
        self.reset_blink();
        self.show_formula_text(seed);
    }

    /// Open an edit session on the active cell WITHOUT touching focus or the
    /// formula bar text. Used when an edit originates from the HTML formula bar
    /// input, which keeps DOM focus and owns the buffer. The in-cell editor is
    /// only the rendering/commit vehicle. Stealing focus to the textarea pipe
    /// (as [`begin_edit`](Self::begin_edit) does) would abort the user's typing.
    pub(crate) fn begin_edit_external(&mut self) {
        let at = self.state.active_cell();
        let seed = self.cell_seed(at);
        // The user typed over the text the bar showed.
        let seen = self.formula.shown.clone();
        if !self.open_session(at, seed, Some(seen)) {
            return;
        }
        self.editor_text_drag = false;
        self.edit_mode = EditMode::Edit;
        self.reset_blink();
    }

    /// Open the editor on `at` under a fresh session token, once the
    /// Logic thread has been asked to pin that cell (`TRAME-UI-160`). A session
    /// Logic never heard of could not commit, so a refused request opens none.
    ///
    /// `seen` is the text of the cell the buffer starts from. The Logic thread
    /// checks it against the cell, and refuses the commit of a session that
    /// opened on an old one (`TRAME-UI-252`).
    fn open_session(&mut self, at: CellPos, seed: String, seen: Option<String>) -> bool {
        let session = self.next_edit_session;
        self.next_edit_session = session.next();
        let begin = TrameCommand::BeginCellEdit {
            session,
            row: at.row,
            col: at.col,
            seen: seen.clone(),
        };
        if self.send_command_lossless(begin).is_err() {
            tracing::error!("Trame: the outbox is full, the edit session did not open");
            return false;
        }
        self.editor = Some(CellEditor::new(
            at,
            self.state.active_sheet.clone(),
            session,
            seed,
        ));
        self.pick = None;
        self.sync_pipe_typing();
        self.seed = seen.map(|seen| EditSeed {
            session,
            seen,
            held: None,
        });
        true
    }

    /// Give the open editor the text its cell holds, when it opened on an old
    /// one (`TRAME-UI-252`). It runs after the paint flush, so the buffer
    /// holds each key typed so far. What was typed after the old text follows
    /// the new one.
    ///
    /// A changed buffer whose commit waits is left alone. The user never saw
    /// the new text, so the Logic thread refuses that commit and says so.
    pub(crate) fn settle_stale_seed(&mut self) {
        let Some(seed) = self.seed.take_if(|s| s.held.is_some()) else {
            return;
        };
        let (Some(editor), Some(held)) = (self.editor.as_ref(), seed.held) else {
            return;
        };
        if editor.session != seed.session {
            return;
        }
        let in_bar = self.formula.focused == BarFocus::Focused;
        let typed = if in_bar {
            self.formula.text.clone()
        } else {
            editor.text()
        };
        if self.pending_commit.is_some() && typed != seed.seen {
            return;
        }
        let at = editor.at;
        let text = match typed.strip_prefix(seed.seen.as_str()) {
            Some(tail) => format!("{held}{tail}"),
            // A function put in front of the old text (`TRAME-UI-254`).
            None => match typed
                .strip_prefix(FORMULA_SIGN)
                .and_then(|text| text.strip_prefix(seed.seen.as_str()))
            {
                Some(tail) if held.starts_with(FORMULA_SIGN) => format!("{held}{tail}"),
                Some(tail) => format!("{FORMULA_SIGN}{held}{tail}"),
                None => held.clone(),
            },
        };
        if self.open_session(at, text.clone(), Some(held)) {
            self.edit_dirty = true;
            self.show_formula_text(text);
        }
    }

    /// The cell session `session` writes to is gone (`TRAME-UI-176`). The
    /// chrome toasts the loss. An open editor stays, with the text in it. A
    /// text its commit had already sent comes back in `text`: the next frame
    /// opens the editor on it again.
    pub(crate) fn keep_lost_edit(
        &mut self,
        session: ambre_bus::Token<crate::EditSession>,
        text: Option<String>,
    ) {
        if let Some(text) = text {
            self.lost_edits.push((session, text));
        } else if self.editor.as_ref().is_none_or(|e| e.session != session) {
            return;
        } else {
            self.gone_session = Some(session);
        }
        self.edit_dirty = true;
        self.announce_lost_edit();
    }

    /// Close the editor to write its text. An editor whose cell is gone has
    /// nowhere to write, so it stays open with its text (`TRAME-UI-176`). With
    /// no text in it, it closes as an `Escape` does.
    fn take_editor(&mut self) -> Option<CellEditor> {
        let gone = self.gone_session;
        if self.editor.as_ref().is_none_or(|e| Some(e.session) != gone) {
            return self.editor.take();
        }
        if self.editor.as_ref().is_some_and(|e| e.text().is_empty()) {
            self.cancel_edit();
        } else {
            self.edit_dirty = true;
            self.announce_lost_edit();
        }
        None
    }

    /// Tell the keyboard pipe whether a key on it is typed text. It is while an
    /// editor is open. Otherwise `Alt+S` is the sort (`CHROME-457`).
    pub(super) fn sync_pipe_typing(&self) {
        let typing = ambre_canvas::Typing::text_if(self.editor.is_some());
        if typing != self.text_input.typing() {
            self.text_input.set_typing(typing);
        }
    }

    /// Say that the text of the editor has no cell.
    fn announce_lost_edit(&self) {
        self.text_input.announce(ambre_commands::tr!(
            "A collaborator deleted the cell you were editing. Your text is still in the editor: copy it, or press Escape."
        ));
    }

    /// Open the editor again on a text no cell took, once no other editor is
    /// open. It keeps the token of its session, which holds no cell any more.
    /// So Enter writes on no other cell, until the user copies the text and
    /// presses Escape.
    pub(crate) fn reopen_lost_edit(&mut self) {
        if self.is_editing() || self.lost_edits.is_empty() {
            return;
        }
        let (session, text) = self.lost_edits.remove(0);
        let at = self.state.active_cell();
        self.editor = Some(CellEditor::new(
            at,
            self.state.active_sheet.clone(),
            session,
            text.clone(),
        ));
        self.gone_session = Some(session);
        self.seed = None;
        self.edit_dirty = true;
        self.show_formula_text(text);
    }

    /// Carry the gestures under way along with the lines a peer moved. One whose
    /// lines are gone or apart ends, and does nothing on its release. A cut is
    /// not among them: the Logic thread holds its block by the lines, and
    /// pastes a copy once they are apart (`TRAME-386`).
    fn follow_gestures(&mut self, moved: &crate::ui::grid::LinesMoved) {
        self.fill_drag = self
            .fill_drag
            .take()
            .and_then(|(rect, block)| Some((moved.same_rect(rect)?, block)));
        if self.fill_drag.is_none() {
            self.state.fill_preview = None;
        }
        self.reorder_drag = self.reorder_drag.and_then(|line| moved.header(line));
        if self.reorder_drag.is_none() {
            self.state.reorder_preview = None;
        }
        self.resize_drag = self.resize_drag.and_then(|hit| moved.border(hit));
        if self.resize_drag.is_none() {
            self.state.resize_preview = None;
        }
        self.pending_column_fit = self
            .pending_column_fit
            .take()
            .and_then(|(col, cells)| Some((moved.cols.kept(col)?, cells)));
    }

    /// Carry what the view holds of the sheet along with the lines a peer
    /// moved. Then tell the Logic thread that the view shows them
    /// (`TRAME-UI-282`). A view that missed an event drops its cells.
    pub(crate) fn follow_lines(&mut self, moved: &crate::ui::grid::LinesMoved) {
        if self.layout.is_some_and(|shown| shown != moved.from) {
            self.state.forget_cells();
        } else {
            let active = self.state.active_cell();
            self.state.follow_lines(moved);
            self.follow_gestures(moved);
            if let Some(editor) = self.editor.as_mut() {
                let here = editor.at == active;
                editor.at = moved.near(editor.at);
                let at = editor.at;
                // The editor is drawn on the active cell.
                if here && self.state.active_cell() != at {
                    self.state.select(at);
                }
            }
        }
        self.layout = Some(moved.to);
        self.needs_full = true;
        self.viewport_changed = true;
        self.edit_dirty = true;
        let shows = TrameCommand::Shows {
            layout: self.layout,
        };
        if self.send_command_lossless(shows).is_err()
            || self.send_command_lossless(self.set_active_cmd()).is_err()
        {
            tracing::error!("Trame: the outbox is full, the shown lines were not confirmed");
        }
        self.park_input_on(self.state.active_cell());
    }

    /// Commit the current edit into the CRDT (via Logic) and update the local
    /// cache optimistically, then leave edit mode. No-op if not editing.
    pub(crate) fn commit_edit(&mut self) {
        let Some(editor) = self.take_editor() else {
            return;
        };
        self.pick = None;
        let home = editor.sheet == self.state.active_sheet;
        let text = editor.text();
        tracing::info!(
            "[UI] commit_edit -> session {} at row={} col={} text='{:.80}'",
            editor.session,
            editor.at.row.get(),
            editor.at.col.get(),
            text,
        );
        let sent = self.send_command_lossless(editor.commit_command(text.clone()));
        // Close the undo group on cell exit so the whole edit is one undo item
        // (`trame-cell-editing`). It travels only behind an edit that left: a
        // boundary around nothing would seal the previous group early.
        if sent.is_ok()
            && self
                .send_command_lossless(TrameCommand::CommitEdit)
                .is_err()
        {
            // A dropped boundary leaves the group open, so the next edit joins
            // it and one undo takes both. It must not be dropped in silence
            // (`TRAME-UI-142`).
            tracing::error!("Trame: the undo group boundary was refused, the group stays open");
        }
        // The grid cache mirrors the document, so it takes the text only when
        // the command is on its way (`BUS-018`). A refused edit leaves the cell
        // as the document holds it. The user then reads the loss, rather than a
        // value no peer will ever receive.
        if sent.is_err() {
            tracing::error!("[UI] the edit was refused, the cell keeps its stored value");
        } else if home {
            self.state.set_cell_text(editor.at, text);
        } else if text.starts_with(FORMULA_SIGN) {
            // The formula was finished on another sheet (`TRAME-UI-361`).
            self.return_to_sheet(editor.sheet);
        }
        // Content layer must repaint to show the committed text; overlay too, to
        // drop the edit field.
        self.needs_full = true;
        self.edit_dirty = true;
        self.text_input.clear();
        // Announce the committed value to assistive tech.
        self.announce_active();
    }

    /// Commit the current edit's value into *every* selected cell (Ctrl+Enter),
    /// then leave edit mode keeping the selection and active cell put. Each cell
    /// gets the same raw text; the whole fill is one undo group (a single
    /// `CommitEdit` seals it). For a lone single-cell selection this is identical
    /// to [`commit_edit`](Self::commit_edit) but without the cursor advance.
    ///
    /// Note: the raw text is copied verbatim, so a filled *formula* keeps its
    /// references as typed. There is no per-cell relative reindexing; that lives
    /// in the Logic thread's paste/fill path, not the UI.
    pub(crate) fn commit_edit_filled(&mut self) {
        let Some(editor) = self.take_editor() else {
            return;
        };
        let text = editor.text();
        let cells = self.state.selection.selected_cells();
        // One command so the whole fill is a single undo item. It names its
        // session: a tab press may have left before this frame, and the session
        // holds the sheet the user filled (`TRAME-UI-281`).
        let sent = self.send_command_lossless(TrameCommand::FillCellEdit {
            session: editor.session,
            cells: cells.clone().map_or(Filled::Selection, Filled::These),
            text: text.clone(),
        });
        // The optimistic update mirrors the batch, so it runs only when the
        // batch is on its way (`BUS-018`).
        if sent.is_ok() {
            for at in cells.into_iter().flatten() {
                self.state.set_cell_text(at, text.clone());
            }
        } else {
            tracing::error!("[UI] the fill was refused, the cells keep their stored values");
        }
        self.needs_full = true;
        self.edit_dirty = true;
        self.text_input.clear();
        self.announce_active();
    }

    /// Release session `session` on the Logic side with no write. A lost
    /// release leaves Logic pinning a cell no editor shows, so a later delete
    /// of it would report a session already closed.
    fn end_session(&mut self, session: ambre_bus::Token<crate::EditSession>) {
        if self
            .send_command_lossless(TrameCommand::EndCellEdit { session })
            .is_err()
        {
            tracing::error!("Trame: the outbox is full, the edit session release was dropped");
        }
    }

    /// Abandon the current edit without writing anything, then leave edit mode.
    pub(crate) fn cancel_edit(&mut self) {
        if let Some(editor) = self.editor.take() {
            self.pick = None;
            self.end_session(editor.session);
            if editor.text().starts_with(FORMULA_SIGN) {
                self.return_to_sheet(editor.sheet);
            }
            // Content is untouched; only the overlay field must be cleared. The
            // formula bar reverts to the (unchanged) active cell's stored value,
            // not blank. Blanking it would read as "user typed empty" next frame
            // and could re-open an edit that clears the cell.
            self.edit_dirty = true;
            self.text_input.clear();
            self.show_formula_text(self.cell_seed(self.state.active_cell()));
        }
    }

    /// Sync the formula bar with the grid, once per frame (`trame-cell-editing`).
    ///
    /// While the bar has the focus, it owns the text, and the view must not
    /// overwrite what the user typed. A text the view did not write means an
    /// edit is in progress, which opens or drives a session (`TRAME-UI-155`).
    /// Without the focus, the bar mirrors the editor buffer, or the stored
    /// value when no session is open (`TRAME-UI-055`).
    pub(crate) fn sync_formula_bar(&mut self) {
        // The name box names the range, and the content below shows the
        // anchor, which is the active cell (`TRAME-UI-091`).
        self.formula.reference = self.selection_ref().reference.as_str().to_owned();
        // An action of the bar is of its text too, when the focus left before
        // the frame that reads it (`TRAME-UI-169`).
        // So is a text typed just before the focus left (`TRAME-UI-278`).
        // The `$` button and the list act on the text of the editor.
        if self.formula.focused == BarFocus::Focused
            || self
                .formula
                .action
                .as_ref()
                .is_some_and(|action| !action.is_of_editor())
            || self.formula.text != self.formula.shown
        {
            let text = self.formula.text.clone();
            if let Some(ed) = self.editor.as_mut() {
                if ed.text() != text {
                    self.pick = None;
                    ed.set_text(&text);
                    self.edit_dirty = true;
                }
            } else {
                let seed = self.cell_seed(self.state.active_cell());
                match self.formula.sync(&seed) {
                    // The first character typed in the bar opens a session on
                    // the active cell, seeded with what was typed. The focus
                    // stays in the bar (`TRAME-UI-092`).
                    super::FormulaBarSync::OpenSession => {
                        self.begin_edit_external();
                        if let Some(ed) = self.editor.as_mut() {
                            ed.set_text(&text);
                            self.edit_dirty = true;
                        }
                    }
                    super::FormulaBarSync::Refresh => self.show_formula_text(seed),
                    super::FormulaBarSync::Idle => {}
                }
            }
            // The editor took the text, so it is no longer a typed one.
            if self.editor.is_some() {
                self.formula.shown = text;
            }
        } else if let Some(ed) = self.editor.as_ref() {
            let buffer = ed.text();
            if self.formula.text != buffer {
                self.show_formula_text(buffer);
            }
        } else {
            let seed = self.cell_seed(self.state.active_cell());
            if self.formula.text != seed {
                self.show_formula_text(seed);
            }
        }
        // Without the focus, the bar holds only what the view wrote. That text
        // is the base a later keystroke is told apart from.
        if self.formula.focused == BarFocus::Blurred {
            self.formula.shown = self.formula.text.clone();
        }
        let Some(action) = self.formula.action.take() else {
            return;
        };
        match action {
            // A commit from the bar writes the bar's text (`TRAME-UI-169`).
            FormulaAction::Commit(dir) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.set_text(&self.formula.text);
                }
                self.commit_edit();
                // An editor whose cell is gone keeps its text, in the bar too.
                if self.is_editing() {
                    self.text_input.focus();
                    return;
                }
                match dir {
                    CommitDirection::Down => {
                        self.nav_move(
                            Delta::<Row>::new(1),
                            Delta::<Col>::ZERO,
                            ambre_commands::SelectionMode::Move,
                        );
                    }
                    CommitDirection::Right => {
                        self.nav_move(
                            Delta::<Row>::ZERO,
                            Delta::<Col>::new(1),
                            ambre_commands::SelectionMode::Move,
                        );
                    }
                    CommitDirection::Stay => {}
                }
                // Return the focus to the grid and reset the bar to the cell we
                // landed on. Otherwise the bar still holds the committed value.
                // Say the bar keeps the focus for one frame. The focused branch
                // above then reads that value as typed on the new cell. It
                // opens an edit there and writes the value into that cell too.
                self.text_input.focus();
                self.show_formula_text(self.cell_seed(self.state.active_cell()));
            }
            // Ctrl/Cmd+Enter: fill the value into every selected cell and keep
            // the selection put (no cursor advance).
            FormulaAction::CommitFill => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.set_text(&self.formula.text);
                }
                self.commit_edit_filled();
                if self.is_editing() {
                    self.text_input.focus();
                    return;
                }
                self.text_input.focus();
                self.show_formula_text(self.cell_seed(self.state.active_cell()));
            }
            FormulaAction::Cancel => {
                self.cancel_edit();
                self.text_input.focus();
            }
            FormulaAction::TurnAnchors => self.turn_anchors(),
            FormulaAction::TakeOffer(place) => self.take_offer(place),
            FormulaAction::StepOffer(step) => self.step_offer(step),
            FormulaAction::DismissOffers => self.dismiss_offers(),
            FormulaAction::Leave => self.text_input.focus(),
        }
    }

    /// Write `text` into the formula bar, remembering it as the view's own
    /// (`TRAME-UI-155`). The browser signal takes it at once, so the next
    /// frame copies the same text back in.
    pub(crate) fn show_formula_text(&mut self, text: String) {
        self.formula.shown.clone_from(&text);
        #[cfg(target_arch = "wasm32")]
        self.formula_text.set(text.clone());
        self.formula.text = text;
    }
}
