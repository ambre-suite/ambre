//! The keys and the pointer events the composer takes, and the question it
//! asks before a send.

use super::state::After;
use super::{Asking, Composer, Composing, DraftOf, Drag, Typing};
use crate::ui::markers;
use crate::ui::mention_list::{MentionEntry, query_at};
use crate::ui::read_aloud::Say;
use ambre_canvas::{EditIntent, TextEditor};
use ambre_commands::{Key, KeyChar, ModifierKeys};
use ambre_core::index::{Delta, IdxVec, Pos};
use ambre_core::{Doc, Px, Scale, View};
use ambre_core::{Flags, HistoryStep};
use ambre_draw::Consumed;

impl Composer {
    /// A key while the composer holds the focus. Enter sends and Shift+Enter
    /// breaks the line (`MURMURE-199`, `MURMURE-200`). Alt+Enter in a thread
    /// checks the box or unchecks it (`MURMURE-534`). `Ctrl+Z` undoes, and
    /// `Ctrl+Shift+Z` or `Ctrl+Y` redoes (`MURMURE-433`). Escape cancels an
    /// edit (`MURMURE-204`), and otherwise gives the keys back to the list.
    ///
    /// An open `@` list takes its own keys first (`MURMURE-554`). Answers
    /// whether the composer took the key. `Ctrl` here is the primary
    /// accelerator, the command key on macOS (`UI-THREAD-028`).
    pub fn key(&mut self, of: DraftOf, key: Key, mods: Flags<ModifierKeys>) -> Consumed {
        if self.composing == Composing::Preview {
            return Consumed::No;
        }
        if self.holds_back() {
            return self.key_held_back(of, key, mods);
        }
        if mods == ModifierKeys::NONE && self.list_key(of, key).is_yes() {
            return Consumed::Yes;
        }
        let (primary, alt, shift) = (
            mods.contains(ModifierKeys::PRIMARY),
            mods.contains(ModifierKeys::ALT),
            mods.contains(ModifierKeys::SHIFT),
        );
        // A chord puts its style on the selection once the keys before it
        // landed (`MURMURE-431`).
        if let Some(style) = markers::chord_style(ambre_commands::KeyBinding::new(mods, key)) {
            self.toggle(of, style);
            return Consumed::Yes;
        }
        let word = ambre_canvas::Stride::word_if(primary || alt);
        let intent = match key {
            Key::Enter if shift => {
                // A line break closes the block marker of its line.
                self.breaking = Some(of);
                EditIntent::Newline
            }
            Key::Enter if alt && matches!(of, DraftOf::Thread(..)) => {
                self.toggle_also(of);
                return Consumed::Yes;
            }
            Key::Enter => {
                self.send = Some(of);
                return Consumed::Yes;
            }
            Key::Escape if self.editing(of) => {
                self.end_edit(of);
                return Consumed::Yes;
            }
            Key::Escape => {
                self.blur();
                return Consumed::Yes;
            }
            Key::Char(KeyChar::Z | KeyChar::Y) if primary => {
                let step = if shift || key == Key::Char(KeyChar::Y) {
                    HistoryStep::Redo
                } else {
                    HistoryStep::Undo
                };
                self.typed = Typing::Typed;
                self.editor(of);
                self.history(of).asked.push(step);
                self.saying = Some((of, Say::Draft));
                return Consumed::Yes;
            }
            Key::Char(KeyChar::A) if primary => EditIntent::SelectAll,
            Key::Backspace => EditIntent::Backspace,
            Key::Delete => EditIntent::Delete,
            Key::ArrowLeft => EditIntent::Left {
                select: ambre_canvas::Extend::select_if(shift),
                word,
            },
            Key::ArrowRight => EditIntent::Right {
                select: ambre_canvas::Extend::select_if(shift),
                word,
            },
            Key::ArrowUp => EditIntent::Up {
                select: ambre_canvas::Extend::select_if(shift),
            },
            Key::ArrowDown => EditIntent::Down {
                select: ambre_canvas::Extend::select_if(shift),
            },
            Key::Home => EditIntent::LineStart {
                select: ambre_canvas::Extend::select_if(shift),
            },
            Key::End => EditIntent::LineEnd {
                select: ambre_canvas::Extend::select_if(shift),
            },
            _ => return Consumed::No,
        };
        let edits = matches!(
            intent,
            EditIntent::Newline | EditIntent::Backspace | EditIntent::Delete
        );
        if edits {
            self.typed = Typing::Typed;
        }
        self.saying = match intent {
            EditIntent::Newline => None,
            EditIntent::Backspace | EditIntent::Delete => Some((of, Say::Removed)),
            EditIntent::Left {
                word: ambre_canvas::Stride::Word,
                ..
            }
            | EditIntent::Right {
                word: ambre_canvas::Stride::Word,
                ..
            } => Some((of, Say::Word)),
            EditIntent::Left { .. } | EditIntent::Right { .. } | EditIntent::SelectAll => {
                Some((of, Say::Char))
            }
            _ => Some((of, Say::Line)),
        };
        // A caret move ends the step, and a line break is one of its own.
        let history = self.history(of);
        match intent {
            EditIntent::Newline => history.apart(),
            EditIntent::Backspace | EditIntent::Delete => history.edit(),
            _ => history.seal(),
        }
        self.editor(of).push(intent);
        Consumed::Yes
    }

    /// Whether what the member does waits for the next paint: a send or a
    /// pick asked for it (`MURMURE-960`, `MURMURE-1020`).
    pub(super) const fn holds_back(&self) -> bool {
        self.send.is_some() || self.picked.is_some()
    }

    /// A key between Enter and the paint that sends or writes the pick. It
    /// waits for the next draft (`MURMURE-960`), or for the name
    /// (`MURMURE-1020`). Escape gives the keys back to the list at once.
    /// Answers as [`Self::key`] does.
    fn key_held_back(&mut self, of: DraftOf, key: Key, mods: Flags<ModifierKeys>) -> Consumed {
        let taken = match key {
            Key::Escape => {
                self.blur();
                return Consumed::Yes;
            }
            Key::Enter
            | Key::Backspace
            | Key::Delete
            | Key::ArrowLeft
            | Key::ArrowRight
            | Key::ArrowUp
            | Key::ArrowDown
            | Key::Home
            | Key::End => true,
            Key::Char(KeyChar::A | KeyChar::Y | KeyChar::Z) => mods.contains(ModifierKeys::PRIMARY),
            _ => false,
        };
        let chord = markers::chord_style(ambre_commands::KeyBinding::new(mods, key)).is_some();
        if !taken && !chord {
            return Consumed::No;
        }
        self.after.push((of, After::Key(key, mods)));
        Consumed::Yes
    }

    /// Do what the member did since Enter, now that its draft left or its pick
    /// landed. A second Enter keeps what follows it for the next paint.
    pub(super) fn do_held_back(&mut self) {
        let after = std::mem::take(&mut self.after);
        if after.is_empty() {
            return;
        }
        // The keys stay where the last press or key put them.
        let focus = self.focus;
        for (of, done) in after {
            match done {
                After::Text(text) => self.text(of, &text),
                After::Compose(text, stage) => self.compose(of, &text, stage),
                After::Key(key, mods) => {
                    let _ = self.key(of, key, mods);
                }
                After::Send => self.ask_send(of),
            }
        }
        self.focus = focus;
    }

    /// Whether Enter asked for a send the next paint makes.
    pub fn sends(&self) -> bool {
        self.send.is_some()
    }

    /// A key while the `@` list of the draft `of` shows an entry. Up and Down
    /// move the choice round the list, Enter and Tab pick it, and Escape
    /// closes the list until its query ends (`MURMURE-554`).
    fn list_key(&mut self, of: DraftOf, key: Key) -> Consumed {
        let Some(asking) = self
            .asking
            .as_mut()
            .filter(|asking| asking.of == of && !asking.offers.is_empty())
        else {
            return Consumed::No;
        };
        let len = asking.offers.len();
        match key {
            // The list is not empty, so a wrapped entry always exists.
            Key::ArrowDown => {
                asking.chosen = asking
                    .chosen
                    .wrapped(Delta::new(1), len)
                    .unwrap_or(Pos::ZERO);
            }
            Key::ArrowUp => {
                asking.chosen = asking
                    .chosen
                    .wrapped(Delta::new(-1), len)
                    .unwrap_or(Pos::ZERO);
            }
            Key::Enter | Key::Tab => {
                let chosen = asking.chosen;
                self.pick(of, chosen);
            }
            Key::Escape => {
                self.dismissed = Some((of, asking.at));
                self.asking = None;
            }
            _ => return Consumed::No,
        }
        Consumed::Yes
    }

    /// Open the `@` list where the caret of the draft `of` ends a query, or
    /// close it. A query Escape closed stays closed until it ends.
    pub(super) fn ask(&mut self, of: DraftOf, editor: &TextEditor) {
        let text = editor.text();
        let query = editor.caret().and_then(|caret| query_at(&text, caret));
        let Some((at, query)) = query.filter(|_| self.focused()) else {
            self.asking = None;
            self.dismissed = None;
            return;
        };
        if self.dismissed != Some((of, at)) {
            self.dismissed = None;
        }
        if self.dismissed.is_some() {
            self.asking = None;
            return;
        }
        match &mut self.asking {
            Some(asking) if asking.of == of && asking.at == at => {
                query.clone_into(&mut asking.query)
            }
            _ => {
                self.asking = Some(Asking {
                    of,
                    at,
                    query: query.to_owned(),
                    offers: IdxVec::<MentionEntry, _>::default(),
                    chosen: Pos::<MentionEntry>::ZERO,
                });
            }
        }
    }

    /// A press at `(x, y)` in the band: the caret goes there, and a drag
    /// from it selects.
    pub fn press(&mut self, of: DraftOf, at: ambre_core::Point<Px<View>>) {
        let at = self.in_field(at);
        // The field that takes the focus says its draft (`MURMURE-574`).
        if !self.focused() {
            self.saying = Some((of, Say::Draft));
        }
        self.history(of).seal();
        self.editor(of).point_down(at);
        self.drag = Drag::Selecting;
    }

    /// A pointer moved: a drag from the field extends the selection.
    /// Answers whether the composer held a drag.
    pub fn drag_to(&mut self, of: DraftOf, at: ambre_core::Point<Px<View>>) -> Consumed {
        if self.drag == Drag::Idle {
            return Consumed::No;
        }
        let at = self.in_field(at);
        self.editor(of).point_drag(at);
        Consumed::Yes
    }

    /// The button lifted. Answers whether the composer held a drag.
    pub fn release(&mut self) -> Consumed {
        Consumed::yes_if(std::mem::take(&mut self.drag) == Drag::Selecting)
    }

    /// A double click in the field selects the word under it.
    pub fn word_at(&mut self, of: DraftOf, at: ambre_core::Point<Px<View>>) {
        let at = self.in_field(at);
        self.history(of).seal();
        self.editor(of).word_at(at);
    }

    /// The point `at` of the view in the field's own layout, which the list
    /// draws at no zoom.
    fn in_field(&self, at: ambre_core::Point<Px<View>>) -> ambre_core::Point<Px<Doc>> {
        let from = at - self.origin;
        ambre_core::Point::new(
            from.dx.unzoomed(Scale::<Doc, View>::ONE),
            from.dy.unzoomed(Scale::<Doc, View>::ONE),
        )
    }
}
