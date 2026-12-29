//! The keys and the inputs the host hands in, and the command each sends.

use crate::message::HeldMarks;
use crate::message::{DocChar, ProseCommand};
use crate::ui::caret::{Direction, Spot};
use crate::ui::presence::Told;
use crate::ui::state::{KindsShown, ProseUiState, SendResult, SyncHold};
use ambre_commands::{ModifierKeys, SelectionMode};
use ambre_core::Flags;
use ambre_core::StepDirection;
use ambre_core::index::{Pos, Span};
use ambre_draw::Consumed;

pub use super::event::ProseInput;
pub use super::keys::ProseKey;
use super::sent::Sent;

/// How many inputs the view holds while it waits on a structural command. A
/// wait lasts one round trip, so the bound is never reached by a hand. Text
/// is held past it, joined to the text before it (`PROSE-UI-198`).
const QUEUED_INPUTS: usize = 256;

impl ProseUiState {
    /// Act on one input. Answers whether the view consumed it; a key it does
    /// not act on is left to the host.
    ///
    /// After a structural command the view no longer knows where its
    /// positions fall, so it holds the input until the Logic thread answers
    /// (`features/ambre-spec-prose-text-editing.md section 3`). The host
    /// calls [`replay`](Self::replay) once events have been taken.
    pub fn handle_input(
        &mut self,
        input: &ProseInput,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        // The menu key reads no document and writes none, so it waits for no
        // held input. The browser's own menu event follows the key at once,
        // and finds the page menu placed (`PROSE-UI-237`).
        if let ProseInput::Key {
            key: ProseKey::Menu,
            ..
        } = input
        {
            self.open_menu_from_keys();
            // With the caret in a misspelled word, the menu opens on its
            // spelling group (`PROSE-UI-467`).
            if let Some(command) = self.spelling_at_caret() {
                let _ = send(command);
            }
            return Consumed::Yes;
        }
        // `F7` reads the underlines the view holds and writes nothing, so it
        // waits for no held input either (`PROSE-UI-468`).
        if let ProseInput::Key {
            key: ProseKey::Spelling(step),
            ..
        } = input
        {
            if let Some(command) = self.step_misspelling(*step) {
                self.slash = None;
                let _ = send(command);
            }
            return Consumed::Yes;
        }
        // A zoom key reads no document and writes none either, so it waits
        // for no held input (`PROSE-UI-129`).
        if let ProseInput::Key {
            key: ProseKey::Zoom(step),
            ..
        } = input
        {
            let _ = self.step_zoom(*step);
            return Consumed::Yes;
        }
        // A Tab right after Escape goes to the browser, which moves the
        // focus out of the page: the page sets no keyboard trap
        // (`PROSE-UI-370`). Any other key, text or press takes it back.
        if matches!(
            input,
            ProseInput::Key {
                key: ProseKey::Tab,
                ..
            }
        ) && self.tab_key == super::TabKey::Leaves
        {
            return Consumed::No;
        }
        // Ctrl with Tab outside a cell stays the browser's, held input or
        // not (`PROSE-FEAT-430`).
        if let ProseInput::Key {
            key: ProseKey::Tab,
            mods,
        } = input
            && mods.contains(ambre_commands::ModifierKeys::PRIMARY)
            && self.caret_cell_block().is_none()
        {
            return Consumed::No;
        }
        if matches!(
            input,
            ProseInput::Key { .. }
                | ProseInput::Text(_)
                | ProseInput::Press { .. }
                | ProseInput::Tap { .. }
        ) {
            self.tab_key = match input {
                ProseInput::Key {
                    key: ProseKey::Escape,
                    ..
                } => super::TabKey::Leaves,
                _ => super::TabKey::Edits,
            };
        }
        // A command built over the scope of its press, which moves no block,
        // passes at once: held, its positions would lag behind the text.
        let passes = matches!(input, ProseInput::Command(c)
            if matches!(Sent::of(c), None | Some(Sent::Kind)));
        // A press or Escape comes before a band the caret still waits for.
        if matches!(
            input,
            ProseInput::Press { .. }
                | ProseInput::Tap { .. }
                | ProseInput::Key {
                    key: ProseKey::Escape,
                    ..
                }
        ) {
            self.forget_awaited_band();
            self.leave_page(send);
        }
        self.ask_page(input, send);
        if self.waiting() && !passes {
            self.hold(input);
            return Consumed::Yes;
        }
        if matches!(input, ProseInput::Press { .. } | ProseInput::Tap { .. }) {
            self.end_start();
        }
        let (seen, mut sent_seen) = (self.seen, self.sent_seen);
        let mut synced = false;
        let mut sent: Vec<Sent> = Vec::new();
        let before = self.cursor;
        self.forget_colon();
        self.drop_moved_held();
        let consumed = {
            let mut tracked = |command: ProseCommand| {
                let note = Sent::of(&command);
                // The Logic thread hears what this view has applied before
                // the edit that counts on it.
                if note.is_some() && seen > sent_seen {
                    if !send(ProseCommand::Sync { seen }).accepted() {
                        return SendResult::Dropped;
                    }
                    sent_seen = seen;
                    synced = true;
                }
                let result = send(command);
                if result.accepted() {
                    sent.extend(note);
                }
                result
            };
            self.act(input, &mut tracked)
        };
        self.follow_band(before);
        self.settle_whole(before, input);
        self.settle_held(input);
        self.settle_bar_dismissal();
        self.sent_seen = sent_seen;
        if synced {
            self.syncs.push_back(SyncHold::Passes);
        }
        let (mut barrier, mut kind) = (false, false);
        let backspace = matches!(
            input,
            ProseInput::Key {
                key: ProseKey::Backspace,
                ..
            }
        );
        for note in sent {
            match note {
                Sent::Form(typeset) => {
                    let [put, taken] = typeset.edits();
                    self.draw_ahead(put, Some((typeset.form, HeldMarks::default())));
                    self.draw_ahead(taken, None);
                }
                Sent::Text(edit, typed) => {
                    let typed = typed.as_ref().map(|(text, held)| (text.as_str(), *held));
                    let erased = typed.is_none();
                    self.draw_ahead(edit, typed);
                    if erased && backspace {
                        self.backed.push(self.last_sent());
                    }
                }
                Sent::Barrier => {
                    barrier = true;
                    // It moves text or the caret in a way the edits do not
                    // tell, so the caret is told again (`PROSE-174`).
                    self.caret_told = Told::Nothing;
                    self.kinds = KindsShown::Late;
                }
                Sent::Question => barrier = true,
                Sent::Kind => {
                    kind = true;
                    self.kinds = KindsShown::Late;
                }
            }
        }
        // The answer to the sync also tells a layout made after the command
        // from one made before it.
        if (barrier || kind) && send(ProseCommand::Sync { seen: self.seen }).accepted() {
            self.sent_seen = self.seen;
            self.syncs.push_back(if barrier {
                SyncHold::Holds
            } else {
                SyncHold::Passes
            });
        }
        consumed
    }

    /// Hold an input until the structural command is answered.
    ///
    /// A preview replaces the preview held before it, and text joins the text
    /// held before it. Past the bound a key or a pointer input is dropped;
    /// text never is, since the user cannot tell it went (`PROSE-UI-198`).
    fn hold(&mut self, input: &ProseInput) {
        match (self.queued.back_mut(), input) {
            (Some(ProseInput::Compose(held)), ProseInput::Compose(text)) => {
                held.clone_from(text);
                return;
            }
            // The end of a composition takes the place of its last preview.
            (Some(held @ ProseInput::Compose(_)), ProseInput::ComposeEnd(_)) => {
                held.clone_from(input);
                return;
            }
            (
                Some(ProseInput::Text(held) | ProseInput::ComposeEnd(held)),
                ProseInput::Text(text),
            ) => {
                held.push_str(text);
                return;
            }
            _ => {}
        }
        // A press of a control is one gesture, and it is never lost either.
        let kept = matches!(
            input,
            ProseInput::Text(_)
                | ProseInput::Compose(_)
                | ProseInput::ComposeEnd(_)
                | ProseInput::SignPick(_)
                | ProseInput::Format(_)
                | ProseInput::Band(_)
                | ProseInput::Command(_)
        );
        if kept || self.queued.len() < QUEUED_INPUTS {
            self.queued.push_back(input.clone());
        } else {
            tracing::warn!("Prose: too much input held, a key or a pointer input is dropped");
        }
    }

    /// Whether a structural command is still unanswered, or the caret still
    /// waits for the band the next letters belong to (`PROSE-UI-603`). It may
    /// wait for its page too (`PROSE-UI-696`).
    pub(in crate::ui) fn waiting(&self) -> bool {
        self.syncs.contains(&SyncHold::Holds) || self.awaits_band() || self.awaits_page()
    }

    /// Act on the input held while a structural command was unanswered, in
    /// order, until another one holds the rest. Answers whether any was
    /// consumed.
    ///
    /// The Logic thread keeps each change until this view says it applied
    /// it, so the view says so here, once per batch of events taken.
    pub fn replay(&mut self, send: &mut dyn FnMut(ProseCommand) -> SendResult) -> Consumed {
        if !self.waiting()
            && self.seen > self.sent_seen
            && send(ProseCommand::Sync { seen: self.seen }).accepted()
        {
            self.sent_seen = self.seen;
            self.syncs.push_back(SyncHold::Passes);
        }
        let mut consumed = Consumed::No;
        self.settle_page();
        while !self.waiting() {
            let Some(input) = self.queued.pop_front() else {
                break;
            };
            if self.handle_input(&input, send).is_yes() {
                consumed = Consumed::Yes;
            }
        }
        consumed
    }

    fn act(
        &mut self,
        input: &ProseInput,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        // A press or a key stops the motion a flick left (`PROSE-UI-218`).
        if matches!(
            input,
            ProseInput::Press { .. } | ProseInput::Tap { .. } | ProseInput::Key { .. }
        ) {
            self.stop_fling();
        }
        // The Go chip lasts until the next input that is not the end of its
        // own tap (`PROSE-UI-364`, `PROSE-UI-365`).
        let mut tip = None;
        if !matches!(
            input,
            ProseInput::Release
                | ProseInput::Drag { .. }
                | ProseInput::Copy(_)
                | ProseInput::Format(_)
                | ProseInput::Command(_)
        ) {
            self.go_to = None;
            // So does the text of a note a tap showed (`PROSE-UI-627`).
            tip = self.note.tip.take().map(|tip| tip.footnote_id);
        }
        // Escape ends the drag of a column edge first (`PROSE-UI-673`).
        if let ProseInput::Key { key, .. } = input
            && *key == ProseKey::Escape
            && self.leave_column_edge().is_yes()
        {
            return Consumed::Yes;
        }
        // Delete, Backspace and Escape act on a selected object first
        // (`PROSE-UI-510`, `PROSE-UI-506`, `PROSE-UI-704`).
        if let ProseInput::Key { key, .. } = input
            && self.picture_key(*key, send).is_yes()
        {
            return Consumed::Yes;
        }
        self.leave_picture(input);
        match input {
            ProseInput::Text(text) => self.type_run(text, send),
            ProseInput::Key { key, mods } => {
                if let Some(consumed) = self.menu_key(*key, *mods, send) {
                    return consumed;
                }
                // Enter takes the table of the open picker (`PROSE-UI-501`).
                // The host hands the size the picker shows. This one comes
                // before the picker is drawn, so it takes the first size.
                if *key == ProseKey::Enter && mods.is_empty() && self.table_picker.is_some() {
                    let (rows, cols) = crate::ui::table_picker::START_SIZE;
                    let pick = crate::ui::table_picker::TablePick::Size(rows, cols);
                    if let Some(command) = self.pick_table(pick) {
                        send(command);
                    }
                    return Consumed::Yes;
                }
                if *key == ProseKey::Tab {
                    return self.tab(*mods, send);
                }
                self.key(*key, *mods, send)
            }
            ProseInput::SlashPick(index) => self.pick(*index, send),
            ProseInput::TablePick(pick) => {
                if let Some(command) = self.pick_table(*pick) {
                    send(command);
                }
                Consumed::Yes
            }
            ProseInput::RefPick(pick) => {
                if let Some(command) = self.pick_reference(pick) {
                    send(command);
                }
                Consumed::Yes
            }
            ProseInput::SignPick(pick) => self.pick_sign(*pick, send),
            ProseInput::Format(id) => {
                if let Some(step) = crate::ui::commands::format_step(*id) {
                    self.copy_format(step, send);
                } else if let Some(step) = crate::ui::commands::move_step(*id) {
                    self.move_blocks(step, send);
                } else if *id == crate::ui::commands::DELETE_BLOCK {
                    self.delete_blocks(send);
                } else if let Some(side) = crate::ui::commands::band_side(*id) {
                    self.enter_band(side, None, send);
                } else if *id == crate::ui::commands::INSERT_PAGE_NUMBER {
                    self.number_pages(send);
                } else if *id == crate::ui::commands::PICTURE_DELETE {
                    // The entry removes it as the key does (`PROSE-UI-645`).
                    if let Some(picture) = self.selected_picture() {
                        self.remove_object(picture.block, send);
                    }
                } else if *id == crate::ui::commands::PICTURE_BESIDE {
                    if let Some(command) = self.turn_beside() {
                        send(command);
                    }
                } else if *id == crate::ui::commands::INSERT_REFERENCE {
                    self.open_ref_picker(send);
                } else if *id == crate::ui::commands::INSERT_SIGN {
                    self.open_sign_picker();
                } else if *id == crate::ui::commands::FOOTNOTE {
                    self.add_note(send);
                } else if crate::ui::commands::NOTE_MENU.contains(id) {
                    self.note_command(*id, send);
                } else if let Some(root) =
                    crate::ui::commands::mark_key(*id).filter(|_| self.selects_no_letter())
                {
                    self.hold_mark(root);
                } else if let Some(command) = self.format(*id) {
                    send(command);
                }
                Consumed::Yes
            }
            ProseInput::Heading(heading) => {
                self.caret_to_heading(*heading);
                Consumed::Yes
            }
            ProseInput::Band(pick) => {
                self.pick_band(*pick, send);
                Consumed::Yes
            }
            ProseInput::Command(command) => {
                send(command.as_ref().clone());
                Consumed::Yes
            }
            ProseInput::Compose(text) => {
                // The preview replaces the selection, as typing does
                // (`PROSE-UI-197`).
                if !text.is_empty() && !self.take_selection(send) {
                    return Consumed::Yes;
                }
                self.composing.clone_from(text);
                Consumed::Yes
            }
            ProseInput::ComposeEnd(text) => {
                self.composing.clear();
                // The end of a composition is the view's whether or not the
                // run landed.
                let _ = self.type_run(text, send);
                Consumed::Yes
            }
            ProseInput::Press { at, mods, now } => {
                let target = mods
                    .contains(ModifierKeys::PRIMARY)
                    .then(|| self.link_at(*at).map(|link| link.url.clone()))
                    .flatten();
                match target {
                    // The target goes to the host, and the caret and the
                    // selection stay as they are (`PROSE-UI-170`). A target
                    // that could run code in the page's stead is held back
                    // (`PROSE-UI-186`).
                    Some(url) => {
                        if crate::logic::document::link::openable(&url) {
                            self.followed = Some(url);
                        }
                        Consumed::Yes
                    }
                    None => {
                        // A press with the modifier on a reference or a
                        // contents entry follows it, as a link does. A plain
                        // press places the caret (`PROSE-UI-085`,
                        // `PROSE-UI-082`).
                        let internal = mods
                            .contains(ModifierKeys::PRIMARY)
                            .then(|| self.internal_target_at(*at))
                            .flatten();
                        match internal {
                            Some(crate::ui::annotate::InternalTarget::Reference(block_id, pos)) => {
                                // Following writes nothing (`PROSE-UI-086`).
                                let _ = send(ProseCommand::FollowCrossRef { block_id, pos });
                                Consumed::Yes
                            }
                            Some(crate::ui::annotate::InternalTarget::Entry(entry)) => {
                                self.follow_toc_entry(&entry);
                                Consumed::Yes
                            }
                            None => {
                                // A press on the canvas is outside the menu.
                                self.slash = None;
                                if mods.is_empty() && self.press_note(*at).went() {
                                    return Consumed::Yes;
                                }
                                // A finger never takes the edge of a column:
                                // it taps, and a tap is another input
                                // (`PROSE-UI-674`).
                                if self.press_column_edge(*at).is_yes() {
                                    return Consumed::Yes;
                                }
                                self.press(*at, SelectionMode::from_mods(*mods), *now, send)
                            }
                        }
                    }
                }
            }
            ProseInput::Tap { at, now } => {
                self.slash = None;
                if self.tap_note(*at, tip).went() {
                    return Consumed::Yes;
                }
                let consumed = self.press(
                    *at,
                    SelectionMode::from_mods(ModifierKeys::NONE),
                    *now,
                    send,
                );
                self.tap_go_chip(*at);
                consumed
            }
            ProseInput::Drag { at } if self.drag_column_edge(*at).is_yes() => Consumed::Yes,
            ProseInput::Release if self.release_column_edge(send).is_yes() => Consumed::Yes,
            ProseInput::Drag { at } if self.drag_handle(*at).is_yes() => Consumed::Yes,
            ProseInput::Release if self.release_handle(send).is_yes() => Consumed::Yes,
            ProseInput::Drag { at } => {
                self.update_drag(*at);
                self.leave_picture_behind(*at);
                Consumed::yes_if(self.dragging.is_some())
            }
            ProseInput::Release => {
                let dragged = self.end_drag();
                if dragged {
                    self.lay_on_pointer(send);
                }
                Consumed::yes_if(dragged)
            }
            ProseInput::Drop { at, text } => self.drop_text(*at, text, send),
            ProseInput::Copy(write) => self.copy(*write, send),
            ProseInput::Paste { text, html, rich } => {
                self.paste(text, html.as_deref(), rich.as_ref(), send)
            }
        }
    }

    /// Type a run of text at the caret (`PROSE-UI-136`, `PROSE-UI-176`).
    ///
    /// The selection goes first. The draft then takes the text only when the
    /// insertion reached the channel: a dropped command never happened.
    pub(in crate::ui) fn type_text(
        &mut self,
        text: &str,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let text: String = text
            .chars()
            .filter(|&c| crate::logic::document::body_keeps(c))
            .collect();
        if text.is_empty() || self.cursor.is_none() {
            return Consumed::No;
        }
        if !self.take_selection(send) {
            return Consumed::Yes;
        }
        let Some(cursor) = self.cursor else {
            return Consumed::Yes;
        };
        let (block_id, pos) = (cursor.block_id, cursor.offset);
        let (held, typed) = (self.held_to_write(), text.clone());
        let command = if held.is_empty() {
            ProseCommand::InsertText {
                block_id,
                pos,
                text: typed,
            }
        } else {
            ProseCommand::InsertHeld {
                block_id,
                pos,
                text: typed,
                held,
            }
        };
        if send(command).accepted() {
            self.held_written();
            self.advance_cursor(ambre_core::char_len(&text).as_axis::<DocChar>());
        }
        Consumed::Yes
    }

    /// Delete the active selection, and collapse the caret to where it
    /// started. The one primitive every editing path calls, and it sends the
    /// deletion alone: what follows is the caller's.
    ///
    /// Answers whether the caller may go on: true with no selection, or once
    /// the deletion reached the channel.
    pub(crate) fn take_selection(
        &mut self,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> bool {
        let Some((start, end)) = self.taken() else {
            return true;
        };
        let caret = self.taken_caret();
        let command = if start.0 == end.0 {
            ProseCommand::DeleteText {
                block_id: start.0,
                range: Span::<DocChar>::new(start.1, end.1),
            }
        } else {
            ProseCommand::DeleteRange {
                anchor: start,
                focus: end,
            }
        };
        if !send(command).accepted() {
            return false;
        }
        self.set_caret(caret.unwrap_or(start));
        self.reveal_caret();
        true
    }

    fn key(
        &mut self,
        key: ProseKey,
        mods: Flags<ModifierKeys>,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let ctrl = mods.contains(ModifierKeys::PRIMARY);
        // A history step needs no caret: the engine places it after
        // (`UNDO-010`, `UNDO-011`). The key is the view's whether or not the
        // command was taken, so the pipe never runs its own undo.
        if matches!(key, ProseKey::Undo | ProseKey::Redo) {
            let redo = key == ProseKey::Redo || mods.contains(ModifierKeys::SHIFT);
            send(if redo {
                ProseCommand::Redo
            } else {
                ProseCommand::Undo
            });
            return Consumed::Yes;
        }
        if key == ProseKey::Escape && self.gives_up().is_yes() {
            return Consumed::Yes;
        }
        // The whole text needs no caret to start from (`PROSE-UI-167`).
        if key == ProseKey::SelectAll {
            self.select_all();
            return Consumed::Yes;
        }
        if self.cursor.is_none() {
            return Consumed::No;
        }
        let direction = match key {
            ProseKey::Left if ctrl => Direction::WordLeft,
            ProseKey::Left => Direction::Left,
            ProseKey::Right if ctrl => Direction::WordRight,
            ProseKey::Right => Direction::Right,
            ProseKey::Up => Direction::Up,
            ProseKey::Down => Direction::Down,
            ProseKey::Home if ctrl => Direction::DocStart,
            ProseKey::Home => Direction::LineStart,
            ProseKey::End if ctrl => Direction::DocEnd,
            ProseKey::End => Direction::LineEnd,
            ProseKey::PageUp => Direction::PageUp,
            ProseKey::PageDown => Direction::PageDown,
            ProseKey::Backspace => return self.delete(StepDirection::Backward, send),
            ProseKey::Delete => return self.delete(StepDirection::Forward, send),
            ProseKey::Enter => return self.split(send),
            ProseKey::Escape => {
                if !self.escape_band() && !self.escape_note() {
                    self.escape();
                }
                return Consumed::Yes;
            }
            // Taken above, before the caret is asked for, and the menu key
            // before any input is held.
            ProseKey::Undo
            | ProseKey::Redo
            | ProseKey::SelectAll
            | ProseKey::Menu
            | ProseKey::Spelling(_)
            | ProseKey::Zoom(_)
            | ProseKey::Tab => {
                return Consumed::Yes;
            }
        };
        self.move_cursor(direction, SelectionMode::from_mods(mods));
        Consumed::Yes
    }

    /// Backspace, or Delete forward: the selection, else the grapheme beside
    /// the caret, else the join with the paragraph beside it.
    fn delete(
        &mut self,
        direction: StepDirection,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let forward = direction == StepDirection::Forward;
        if let Some(command) = self.delete_over_cells() {
            let _ = send(command);
            return Consumed::Yes;
        }
        if self.taken().is_some() {
            self.take_selection(send);
            return Consumed::Yes;
        }
        let Some(cursor) = self.cursor else {
            return Consumed::No;
        };
        let here: Spot = (cursor.block_id, cursor.offset);
        let beside = self.grapheme_beside(here, direction);
        let (command, caret) = match beside {
            Some(other) if forward => (
                ProseCommand::DeleteText {
                    block_id: here.0,
                    range: Span::<DocChar>::new(here.1, other),
                },
                here,
            ),
            Some(other) => (
                ProseCommand::DeleteText {
                    block_id: here.0,
                    range: Span::<DocChar>::new(other, here.1),
                },
                (here.0, other),
            ),
            // The Logic thread finds the block beside it, and joins the two
            // or neither (`PROSE-190`). A text the view does not hold has no
            // edge here (`PROSE-UI-696`).
            None if self.run_of(here.0).is_none() => return Consumed::Yes,
            None if self.delete_beside(here.0, direction, send).is_yes() => {
                return Consumed::Yes;
            }
            None => {
                let caret = match self.beside(here.0, direction) {
                    Some(before) if !forward => (before, self.block_len(before).as_end()),
                    _ => here,
                };
                (
                    ProseCommand::JoinBlock {
                        block_id: here.0,
                        pos: here.1,
                        side: direction,
                    },
                    caret,
                )
            }
        };
        if send(command).accepted() {
            self.set_caret(caret);
            self.reveal_caret();
        }
        Consumed::Yes
    }

    /// The grapheme boundary beside a place, in document offsets, reading the
    /// text the view shows. `None` at the edge of the block.
    fn grapheme_beside(&self, spot: Spot, direction: StepDirection) -> Option<Pos<DocChar>> {
        use unicode_segmentation::UnicodeSegmentation;
        let text = self.shown_text(spot.0)?;
        let boundaries = text
            .grapheme_indices(true)
            .map(|(byte, _)| {
                ambre_core::char_len(text.get(..byte).unwrap_or(""))
                    .as_axis::<DocChar>()
                    .as_end()
            })
            .chain(std::iter::once(
                ambre_core::char_len(&text).as_axis::<DocChar>().as_end(),
            ));
        match direction {
            StepDirection::Forward => boundaries.into_iter().find(|b| *b > spot.1),
            StepDirection::Backward => boundaries.into_iter().rfind(|b| *b < spot.1),
        }
    }

    /// Enter: the selection goes, then the paragraph parts at the caret. The
    /// caret moves when the split confirms, onto the block it minted
    /// (`PROSE-UI-141`).
    fn split(&mut self, send: &mut dyn FnMut(ProseCommand) -> SendResult) -> Consumed {
        // A header, a footer and a note are one paragraph (`PROSE-UI-609`).
        if self.cursor.is_some_and(|c| self.is_band(c.block_id)) {
            return Consumed::Yes;
        }
        if !self.take_selection(send) {
            return Consumed::Yes;
        }
        if self.break_code(send).is_yes() {
            return Consumed::Yes;
        }
        self.form_at_break(send);
        let Some(cursor) = self.cursor else {
            return Consumed::Yes;
        };
        let command = ProseCommand::SplitBlock {
            block_id: cursor.block_id,
            pos: cursor.offset,
        };
        let room = self.menu_room(cursor.block_id);
        if send(command).accepted() {
            // Drawn parted until the document answers (`PROSE-UI-203`).
            self.splitting = Some(crate::ui::provisional::Splitting {
                block: cursor.block_id,
                at: cursor.offset,
                new_block: None,
                room,
            });
        }
        Consumed::Yes
    }
}
