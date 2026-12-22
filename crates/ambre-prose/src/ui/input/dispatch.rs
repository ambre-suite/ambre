//! The keys and the inputs the host hands in, and the command each sends.

use crate::message::DocChar;
use crate::message::{ProseCommand, TextEdit};
use crate::ui::caret::{Direction, Spot};
use crate::ui::state::{ProseUiState, SendResult, SyncHold};
use crate::ui::zoom::ZoomStep;
use ambre_commands::{ClipboardWrite, FunctionKey, Key, KeyChar, ModifierKeys, SelectionMode};
use ambre_core::Flags;
use ambre_core::StepDirection;
use ambre_core::index::{Delta, Pos, Span};
use ambre_core::{Instant, PageLoad};
use ambre_core::{Point, Px, View};
use ambre_draw::Consumed;

/// How many inputs the view holds while it waits on a structural command. A
/// wait lasts one round trip, so the bound is never reached by a hand. Text
/// is held past it, joined to the text before it (`PROSE-UI-198`).
const QUEUED_INPUTS: usize = 256;

/// A key the view acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProseKey {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Backspace,
    Delete,
    Enter,
    Escape,
    /// Tab, or Shift with Tab: a tab in the text, or a nesting step in a
    /// list (`PROSE-UI-367`, `PROSE-UI-368`).
    Tab,
    SelectAll,
    /// `Ctrl+Z`; with `Shift` it redoes (`UNDO-010`, `UNDO-011`).
    Undo,
    /// `Ctrl+Y`, the second redo chord.
    Redo,
    /// The context-menu key, alone or with `Shift`, or `Shift+F10`: the page
    /// menu opens at the caret (`PROSE-UI-237`).
    Menu,
    /// `F7` or `Shift+F7`: the next or the previous misspelled word, its
    /// spelling menu open (`PROSE-UI-453`).
    Spelling(crate::ui::annotate::SpellingStep),
    /// `Ctrl` with `=`, `-` or `0`: the zoom steps one preset, or returns to
    /// a hundred per cent (`PROSE-UI-250`).
    Zoom(ZoomStep),
}

impl ProseKey {
    /// The key a pressed key stands for under the chord's modifiers.
    /// `None` for a key the view leaves to the host.
    #[must_use]
    pub fn from_key(key: Key, mods: Flags<ModifierKeys>) -> Option<Self> {
        let ctrl = mods.contains(ModifierKeys::PRIMARY);
        // A plain `F10` and a chord with `Ctrl` stay the browser's, as on
        // the board and in the message list.
        if let (Key::ContextMenu, ModifierKeys::NONE | ModifierKeys::SHIFT)
        | (Key::F(FunctionKey::F10), ModifierKeys::SHIFT) = (key, mods)
        {
            return Some(Self::Menu);
        }
        // `Ctrl+.` stays the toggle of the context panel (`CHROME-175`), so
        // the spelling keys are the ones Word gives its spelling: `F7`.
        match (key, mods) {
            (Key::F(FunctionKey::F7), ModifierKeys::NONE) => {
                return Some(Self::Spelling(crate::ui::annotate::SpellingStep::Next));
            }
            (Key::F(FunctionKey::F7), ModifierKeys::SHIFT) => {
                return Some(Self::Spelling(crate::ui::annotate::SpellingStep::Previous));
            }
            _ => {}
        }
        // The zoom chords are the suite's, decided once (`ZOOM-004`).
        if let Some(step) = ambre_commands::shared::zoom_step(key, mods) {
            return Some(Self::Zoom(step));
        }
        Some(match key {
            Key::ArrowLeft => Self::Left,
            Key::ArrowRight => Self::Right,
            Key::ArrowUp => Self::Up,
            Key::ArrowDown => Self::Down,
            Key::Home => Self::Home,
            Key::End => Self::End,
            Key::PageUp => Self::PageUp,
            Key::PageDown => Self::PageDown,
            Key::Backspace => Self::Backspace,
            Key::Delete => Self::Delete,
            Key::Enter => Self::Enter,
            Key::Escape => Self::Escape,
            // `Ctrl+Tab` stays the browser's: it moves between its tabs.
            Key::Tab if !ctrl => Self::Tab,
            Key::Char(KeyChar::A) if ctrl => Self::SelectAll,
            // `Ctrl+Alt+Shift+Z` is the chord of suggestion mode, never a
            // history step (`PROSE-UI-332`).
            Key::Char(KeyChar::Z) if ctrl && !mods.contains(ModifierKeys::ALT) => Self::Undo,
            Key::Char(KeyChar::Y) if ctrl => Self::Redo,
            _ => return None,
        })
    }
}

/// One input, as the host hands it over. Points are pixels of the view, from
/// the canvas's corner.
///
/// The text an input carries is the user's, so `Debug` prints its length
/// alone.
#[derive(Clone, PartialEq)]
pub enum ProseInput {
    Key {
        key: ProseKey,
        mods: Flags<ModifierKeys>,
    },
    /// Committed text: typing, dictation, a plain paste.
    Text(String),
    Press {
        at: Point<Px<View>>,
        /// The modifiers held. A press with the primary one on a link follows
        /// the link (`PROSE-UI-071`); one with Shift extends the selection.
        mods: Flags<ModifierKeys>,
        now: Instant<PageLoad>,
    },
    /// A finger tap. A touch screen has no modifier, so the tap places the
    /// caret as a plain press does. On a cross reference or a contents entry
    /// it also shows the Go chip (`PROSE-UI-364`, `PROSE-UI-365`).
    Tap {
        at: Point<Px<View>>,
        now: Instant<PageLoad>,
    },
    Drag {
        at: Point<Px<View>>,
    },
    Release,
    /// Text dropped into the page at a point: one insertion there
    /// (`PROSE-UI-204`).
    Drop {
        at: Point<Px<View>>,
        text: String,
    },
    /// An item of the slash menu picked with the pointer, by its place in
    /// the filtered list.
    SlashPick(Pos<crate::ui::slash::SlashChoice>),
    /// The input method's text in progress, replacing the previous one. It
    /// is drawn and never sent (`PROSE-UI-142`).
    Compose(String),
    /// The input method committed its text: one insertion at the caret
    /// (`PROSE-UI-029`).
    ComposeEnd(String),
    /// Copy the selection, and delete it after for a cut
    /// (`PROSE-UI-044`).
    Copy(ClipboardWrite),
    /// Paste over the selection or at the caret: this application's own
    /// bytes when there are any, the plain text otherwise (`PROSE-UI-042`).
    Paste {
        text: String,
        html: Option<String>,
        rich: Option<ambre_core::Payload<ambre_core::ClipboardBytes>>,
    },
}

impl std::fmt::Debug for ProseInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use ambre_core::Redacted;
        match self {
            Self::Key { key, mods } => f
                .debug_struct("Key")
                .field("key", key)
                .field("mods", mods)
                .finish(),
            Self::Text(text) => f.debug_tuple("Text").field(&Redacted::new(text)).finish(),
            Self::Press { at, mods, now } => f
                .debug_struct("Press")
                .field("at", at)
                .field("mods", mods)
                .field("now", now)
                .finish(),
            Self::Tap { at, now } => f
                .debug_struct("Tap")
                .field("at", at)
                .field("now", now)
                .finish(),
            Self::Drag { at } => f.debug_struct("Drag").field("at", at).finish(),
            Self::Release => f.write_str("Release"),
            Self::Drop { at, text } => f
                .debug_struct("Drop")
                .field("at", at)
                .field("text", &Redacted::new(text))
                .finish(),
            Self::SlashPick(choice) => f.debug_tuple("SlashPick").field(choice).finish(),
            Self::Compose(text) => f
                .debug_tuple("Compose")
                .field(&Redacted::new(text))
                .finish(),
            Self::ComposeEnd(text) => f
                .debug_tuple("ComposeEnd")
                .field(&Redacted::new(text))
                .finish(),
            Self::Copy(write) => f.debug_tuple("Copy").field(write).finish(),
            Self::Paste { text, html, rich } => f
                .debug_struct("Paste")
                .field("text", &Redacted::new(text))
                .field("html", &html.as_ref().map(Redacted::new))
                .field("rich", rich)
                .finish(),
        }
    }
}

/// A command sent, as the view keeps track of it.
enum Sent {
    /// An insertion or a deletion inside one block, in the text the view
    /// shows, with the text an insertion carries.
    Text(TextEdit, Option<String>),
    /// A command that changes the blocks.
    Barrier,
}

impl Sent {
    fn of(command: &ProseCommand) -> Option<Self> {
        Some(match command {
            ProseCommand::InsertText {
                block_id,
                pos,
                text,
            } => Self::Text(
                TextEdit {
                    block_id: *block_id,
                    at: *pos,
                    delta: Delta::<DocChar>::from_len(
                        ambre_core::char_len(text).as_axis::<DocChar>(),
                    ),
                },
                Some(text.clone()),
            ),
            ProseCommand::DeleteText { block_id, range } => {
                let (start, end) = (range.start.min(range.end), range.start.max(range.end));
                Self::Text(
                    TextEdit {
                        block_id: *block_id,
                        at: start,
                        delta: Delta::<DocChar>::from_len(end.len_from(start)).reversed(),
                    },
                    None,
                )
            }
            ProseCommand::SplitBlock { .. }
            | ProseCommand::DeleteRange { .. }
            | ProseCommand::InsertBlock { .. }
            | ProseCommand::InsertTable { .. }
            | ProseCommand::InsertToc { .. }
            | ProseCommand::Paste { .. } => Self::Barrier,
            _ => return None,
        })
    }
}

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
            // spelling group (`PROSE-UI-452`).
            if let Some(command) = self.spelling_at_caret() {
                let _ = send(command);
            }
            return Consumed::Yes;
        }
        // `F7` reads the underlines the view holds and writes nothing, so it
        // waits for no held input either (`PROSE-UI-453`).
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
        if self.waiting() {
            self.hold(input);
            return Consumed::Yes;
        }
        let (seen, mut sent_seen) = (self.seen, self.sent_seen);
        let mut synced = false;
        let mut sent: Vec<Sent> = Vec::new();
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
        self.settle_bar_dismissal();
        self.sent_seen = sent_seen;
        if synced {
            self.syncs.push_back(SyncHold::Passes);
        }
        let mut barrier = false;
        for note in sent {
            match note {
                Sent::Text(edit, text) => {
                    // The number the Logic thread will acknowledge it by: one
                    // past the last taken, and past each command in flight.
                    let seq = self
                        .inflight
                        .iter()
                        .fold(self.popped.next(), |seq, _| seq.next());
                    match text {
                        Some(text) => self.draft.push_str(seq, &text, &edit.block_id, edit.at),
                        None => {
                            let len = edit.delta.magnitude();
                            self.draft
                                .push_delete(seq, &edit.block_id, edit.at, edit.at + len);
                        }
                    }
                    self.inflight.push_back(edit);
                }
                Sent::Barrier => barrier = true,
            }
        }
        if barrier && send(ProseCommand::Sync { seen: self.seen }).accepted() {
            self.sent_seen = self.seen;
            self.syncs.push_back(SyncHold::Holds);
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
        let carries_text = matches!(
            input,
            ProseInput::Text(_) | ProseInput::Compose(_) | ProseInput::ComposeEnd(_)
        );
        if carries_text || self.queued.len() < QUEUED_INPUTS {
            self.queued.push_back(input.clone());
        } else {
            tracing::warn!("Prose: too much input held, a key or a pointer input is dropped");
        }
    }

    /// Whether a structural command is still unanswered.
    fn waiting(&self) -> bool {
        self.syncs.contains(&SyncHold::Holds)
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
        if !matches!(
            input,
            ProseInput::Release | ProseInput::Drag { .. } | ProseInput::Copy(_)
        ) {
            self.go_to = None;
        }
        // A key or typed text leaves the picture: its handles go
        // (`PROSE-UI-241`).
        if matches!(input, ProseInput::Text(_) | ProseInput::Key { .. }) {
            self.picture_selected = None;
        }
        match input {
            ProseInput::Text(text) => self.type_into_menu(text, send),
            ProseInput::Key { key, mods } => {
                if let Some(consumed) = self.menu_key(*key, *mods, send) {
                    return consumed;
                }
                if *key == ProseKey::Tab {
                    return self.tab(*mods, send);
                }
                self.key(*key, *mods, send)
            }
            ProseInput::SlashPick(index) => self.pick(*index, send),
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
                let _ = self.type_into_menu(text, send);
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
                                self.press(*at, SelectionMode::from_mods(*mods), *now, send)
                            }
                        }
                    }
                }
            }
            ProseInput::Tap { at, now } => {
                self.slash = None;
                let consumed = self.press(
                    *at,
                    SelectionMode::from_mods(ModifierKeys::NONE),
                    *now,
                    send,
                );
                self.tap_go_chip(*at);
                consumed
            }
            ProseInput::Drag { at } if self.drag_handle(*at).is_yes() => Consumed::Yes,
            ProseInput::Release if self.release_handle(send).is_yes() => Consumed::Yes,
            ProseInput::Drag { at } => {
                self.update_drag(*at);
                Consumed::yes_if(self.dragging.is_some())
            }
            ProseInput::Release => Consumed::yes_if(self.end_drag()),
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
    pub(super) fn type_text(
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
        let command = ProseCommand::InsertText {
            block_id: cursor.block_id,
            pos: cursor.offset,
            text: text.clone(),
        };
        if send(command).accepted() {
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
        let Some((start, end)) = self.selection() else {
            return true;
        };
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
        self.set_caret(start);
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
                self.escape();
                return Consumed::Yes;
            }
            ProseKey::SelectAll => {
                self.select_all();
                return Consumed::Yes;
            }
            // Taken above, before the caret is asked for, and the menu key
            // before any input is held.
            ProseKey::Undo
            | ProseKey::Redo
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
        if self.selection().is_some() {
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
            None => {
                let Some(next) = self.neighbour(here.0, direction) else {
                    return Consumed::Yes;
                };
                let edge = (
                    next,
                    if forward {
                        Pos::<DocChar>::ZERO
                    } else {
                        self.block_len(next).as_end()
                    },
                );
                let (first, second) = if forward { (here, edge) } else { (edge, here) };
                (
                    ProseCommand::DeleteRange {
                        anchor: first,
                        focus: second,
                    },
                    first,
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
        if !self.take_selection(send) {
            return Consumed::Yes;
        }
        let Some(cursor) = self.cursor else {
            return Consumed::Yes;
        };
        let command = ProseCommand::SplitBlock {
            block_id: cursor.block_id,
            pos: cursor.offset,
        };
        if send(command).accepted() {
            // Drawn parted until the document answers (`PROSE-UI-203`).
            self.splitting = Some(crate::ui::provisional::Splitting {
                block: cursor.block_id,
                at: cursor.offset,
                new_block: None,
            });
        }
        Consumed::Yes
    }
}
