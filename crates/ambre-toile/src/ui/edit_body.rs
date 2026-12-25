//! The looks of a body under edit (`TOILE-UI-501`).
//!
//! The shared editor holds letters alone, and this module follows them. After
//! each change of the buffer it moves the looks with their letters, and gives a
//! typed letter its look. It reads and writes the look of what is selected.

use ambre_core::index::{Pos, Span};
use ambre_core::{Char, TypedMarker, char_len};

use crate::message::{Body, FontSpec, ListKind, ParagraphLook, RunLook, TextEdit};

/// What the controls of a text show: the look of the letters selected, or of
/// the next one typed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextState {
    /// A switch reads on when every selected letter has it on. Any other
    /// field reads as the first selected letter sets it.
    pub run: RunLook,
    pub paragraph: ParagraphLook,
}

/// What a change of the buffer turns into once its letters are followed.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Followed {
    /// Nothing more to do.
    Done,
    /// The letters of this span are a marker a person typed. They leave the
    /// buffer, and the paragraph is an item now (`TOILE-UI-507`).
    Marker(Span<Char>),
}

/// The body under edit, with its looks.
#[derive(Debug, Default)]
pub(super) struct BodyEdit {
    /// The body the editor opened on.
    opened: Body,
    body: Body,
    /// The look a control set for the next letter typed at this place.
    typing: Option<(Pos<Char>, RunLook)>,
}

impl BodyEdit {
    pub(super) fn open(body: Body) -> Self {
        Self {
            opened: body.clone(),
            body,
            typing: None,
        }
    }

    pub(super) fn opened(&self) -> &Body {
        &self.opened
    }

    pub(super) fn body(&self) -> &Body {
        &self.body
    }

    /// The body as a close writes it, `None` when it is the one opened.
    pub(super) fn committed(&self) -> Option<Body> {
        let mut body = self.body.clone();
        body.drop_unheld();
        (body != self.opened).then_some(body)
    }

    /// Follow the buffer to `text`. `caret` stands where the change ended.
    pub(super) fn follow(&mut self, text: &str, caret: Option<Pos<Char>>) -> Followed {
        if text == self.body.text() {
            // A caret that left the place of a set look drops it.
            if self
                .typing
                .as_ref()
                .is_some_and(|(at, _)| caret != Some(*at))
            {
                self.typing = None;
            }
            return Followed::Done;
        }
        let (gone, insert) = change(self.body.text(), text, caret);
        let look = match self.typing.take() {
            Some((at, look)) if at == gone.start => look,
            _ => self.look_typed_over(gone),
        };
        self.body.splice(gone, &insert, look);
        self.typed_marker(&insert, caret)
    }

    /// The look a letter typed over `gone` takes: the look of the letter it
    /// replaces, else of the one before it. At the start of a paragraph that
    /// holds letters, it takes the look of the next one.
    fn look_typed_over(&self, gone: Span<Char>) -> RunLook {
        let mut letters = self.body.text().chars();
        let before = gone
            .start
            .checked_sub(ambre_core::index::Len::new(1))
            .and_then(|at| letters.nth(at.to_usize()).map(|letter| (at, letter)));
        let next = letters.next();
        let at = match before {
            _ if !gone.is_empty() => gone.start,
            Some((at, letter)) if letter != '\n' || matches!(next, None | Some('\n')) => at,
            _ => gone.start,
        };
        self.body.run_at(at).0
    }

    /// Whether `insert` ended a marker at the start of a plain paragraph. The
    /// paragraph becomes an item there.
    fn typed_marker(&mut self, insert: &str, caret: Option<Pos<Char>>) -> Followed {
        let Some(caret) = caret.filter(|_| insert.ends_with(' ')) else {
            return Followed::Done;
        };
        let at = self.body.paragraph_at(caret);
        let Some((span, letters, look)) = self.body.paragraphs().nth(at.to_usize()) else {
            return Followed::Done;
        };
        let typed = caret.len_from(span.start);
        let marker = TypedMarker::ALL.into_iter().find(|marker| {
            // Longer than the marker is a paste, which keeps its letters.
            char_len(marker.text()) == typed
                && letters.starts_with(marker.text())
                && char_len(insert) <= typed
        });
        let Some(marker) = marker.filter(|_| look.list.is_none()) else {
            return Followed::Done;
        };
        let kind = marker.ordered().map_or(ListKind::Bullet, ListKind::Ordered);
        self.body
            .realign(Span::new(span.start, span.start), |look| {
                TextEdit::List(Some(kind)).on_paragraph(look);
            });
        Followed::Marker(Span::new(span.start, caret))
    }

    /// Take the item at `caret` one level out, or out of its list. This is
    /// what `Enter` does on an empty item, and `Backspace` at the start of
    /// one (`TOILE-UI-507`). Answers whether it did.
    pub(super) fn leaves_item(&mut self, caret: Option<Pos<Char>>, key: ItemKey) -> bool {
        let Some(caret) = caret else {
            return false;
        };
        let at = self.body.paragraph_at(caret);
        let leaves =
            self.body
                .paragraphs()
                .nth(at.to_usize())
                .is_some_and(|(span, letters, look)| {
                    look.list.is_some()
                        && match key {
                            ItemKey::Enter => letters.is_empty(),
                            ItemKey::Backspace => span.start == caret,
                        }
                });
        if leaves {
            self.body.realign(Span::new(caret, caret), |look| {
                TextEdit::Level(ambre_core::StepDirection::Backward).on_paragraph(look);
            });
        }
        leaves
    }

    /// Whether the paragraph at the start of `at` is an item, so `Tab` moves
    /// its level.
    pub(super) fn in_list(&self, at: Span<Char>) -> bool {
        let paragraph = self.body.paragraph_at(at.start);
        self.body.paragraph(paragraph).list.is_some()
    }

    /// Set `edit` on the letters or the paragraphs of `at`. With no letter
    /// selected, a change of a run waits for the next letter typed. `font` is
    /// the one of the element.
    pub(super) fn format(&mut self, at: Span<Char>, edit: &TextEdit, font: &FontSpec) {
        if edit.is_of_paragraph() {
            self.body.realign(at, |look| edit.on_paragraph(look));
        } else if at.is_empty() {
            let mut look = self.state(at).run;
            edit.on_run(&mut look);
            look.drop_same(&font.switches());
            self.typing = Some((at.start, look));
        } else {
            self.body.restyle(at, |look| {
                edit.on_run(look);
                look.drop_same(&font.switches());
            });
        }
    }

    /// What the controls show for `at`, the selection or the caret.
    pub(super) fn state(&self, at: Span<Char>) -> TextState {
        let paragraph = self.body.paragraph(self.body.paragraph_at(at.start));
        if at.is_empty() {
            let run = match &self.typing {
                Some((held, look)) if *held == at.start => look.clone(),
                _ => self.look_typed_over(at),
            };
            return TextState { run, paragraph };
        }
        let (mut run, mut next) = self.body.run_at(at.start);
        while let Some(from) = next.filter(|from| *from < at.end) {
            let (other, end) = self.body.run_at(from);
            // One letter without a switch reads the switch off.
            run.weight = off_unless(run.weight, other.weight);
            run.slant = off_unless(run.slant, other.slant);
            run.underline = off_unless(run.underline, other.underline);
            run.strike = off_unless(run.strike, other.strike);
            next = end;
        }
        TextState { run, paragraph }
    }

    /// The body as it is drawn while `preedit` is composed at `at`. The letters
    /// of the composition are in the buffer, and are no text yet.
    pub(super) fn composed(&self, at: Pos<Char>, preedit: &str) -> Body {
        let place = Span::new(at, at);
        let mut body = self.body.clone();
        body.splice(place, preedit, self.state(place).run);
        body
    }
}

/// The key that may take an item out of its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ItemKey {
    Enter,
    Backspace,
}

/// `held` where `other` says the same, nothing where they differ.
fn off_unless<T: PartialEq>(held: Option<T>, other: Option<T>) -> Option<T> {
    held.filter(|held| other.as_ref() == Some(held))
}

/// The one change that brings `old` to `new`: the letters that go, and those
/// that come in their place. `caret` stands where the change ended, which
/// settles a letter typed beside the same letter.
fn change(old: &str, new: &str, caret: Option<Pos<Char>>) -> (Span<Char>, String) {
    let (old, new): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    let room = caret.map_or(new.len(), |at| new.len().saturating_sub(at.to_usize()));
    let alike =
        |pairs: usize, same: &dyn Fn(usize) -> bool| (0..pairs).take_while(|i| same(*i)).count();
    let short = old.len().min(new.len());
    let tail = alike(short.min(room), &|i| {
        old.get(old.len() - 1 - i) == new.get(new.len() - 1 - i)
    });
    let head = alike(short - tail, &|i| old.get(i) == new.get(i));
    let gone = Span::new(
        Pos::<Char>::from_usize(head),
        Pos::<Char>::from_usize(old.len() - tail),
    );
    let insert = new.iter().take(new.len() - tail).skip(head).collect();
    (gone, insert)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "edit_body_tests.rs"]
mod tests;
