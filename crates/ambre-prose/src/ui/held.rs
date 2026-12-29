//! The marks pressed at a caret, held for the letters typed next
//! (`features/ambre-spec-prose-inline-styles.md section 3`).

use ambre_core::Flag as _;

use super::toolbar::state_of;
use crate::logic::layout::measure::{MarkedSpan, TextKind};
use crate::logic::outcome::block_id;
use crate::message::mark::MarkRoot;
use crate::message::{ActiveMarks, CursorPosition, HeldMarks, MarkAction, TriState};
use crate::ui::input::{ProseInput, ProseKey};
use crate::ui::state::ProseUiState;

ambre_core::define_flag! {
    /// Whether the text before the caret carries the marks held.
    pub(crate) enum Carried {
        /// The next letter is written with them.
        No,
        /// A letter was typed with them, and the next one follows it.
        Yes,
    }
}

/// The marks held, and whether the text took them already.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct HeldStyle {
    pub(crate) marks: HeldMarks,
    /// Where the caret stands while they apply.
    at: Option<CursorPosition>,
    carried: Carried,
}

impl HeldStyle {
    /// The marks the next insertion writes. None once the text before the
    /// caret carries them: the letters after it take its marks.
    fn to_write(self) -> HeldMarks {
        match self.carried {
            Carried::No => self.marks,
            Carried::Yes => HeldMarks::default(),
        }
    }
}

/// `span` with the marks held over its own.
pub(super) fn held_span(held: HeldMarks, mut span: MarkedSpan) -> MarkedSpan {
    for (root, action) in held.iter() {
        let on = action == MarkAction::Apply;
        match root {
            // The block may give the mark, so off is a mark of its own
            // (`PROSE-FEAT-544`).
            MarkRoot::Bold => span.bold = Some(ambre_core::Weight::from_bool(on)),
            MarkRoot::Italic => span.italic = Some(ambre_core::Slant::from_bool(on)),
            MarkRoot::Underline => span.underline = Some(ambre_core::Underline::from_bool(on)),
            MarkRoot::Strike => span.strike = Some(ambre_core::Strikethrough::from_bool(on)),
            MarkRoot::Code => span.kind = TextKind::from_bool(on),
            // The shaper draws neither, and no other root is held.
            _ => {}
        }
    }
    span
}

impl ProseUiState {
    /// Hold the mark `root` for the next letters, or let it go: the button
    /// flips what it shows (`PROSE-FEAT-522`).
    pub(super) fn hold_mark(&mut self, root: MarkRoot) {
        if self.cursor.is_none() {
            return;
        }
        self.drop_moved_held();
        let bar = self.toolbar().active;
        let shown = match self.marks_heard_here() {
            true => bar.unwrap_or_default(),
            false => self.held_marks().over(self.drawn_marks()),
        };
        let is_on = |root| state_of(&shown, root) == TriState::On;
        let held = self.held.marks;
        let flipped = |on: bool| {
            if on {
                MarkAction::Remove
            } else {
                MarkAction::Apply
            }
        };
        // A second press goes back to what the text before the caret gives.
        let action = match held.of(root) {
            Some(_) if self.held.carried == Carried::No => None,
            _ => Some(flipped(is_on(root))),
        };
        let mut marks = held.with(root, action);
        // A letter stands above the line or under it, never both.
        let other = match root {
            MarkRoot::Superscript => Some(MarkRoot::Subscript),
            MarkRoot::Subscript => Some(MarkRoot::Superscript),
            _ => None,
        };
        if let Some(other) = other.filter(|other| action.is_some() && is_on(*other)) {
            marks = marks.with(other, Some(MarkAction::Remove));
        }
        self.held = HeldStyle {
            marks,
            at: self.cursor,
            carried: Carried::No,
        };
    }

    /// Whether the Logic thread answered for the caret where it stands.
    fn marks_heard_here(&self) -> bool {
        let spots = self.marks_spots();
        self.marks.as_ref().map(|(read, _)| *read) == spots && spots.is_some()
    }

    /// The marks of the text before the caret as the page draws it. A press
    /// right after a move of the caret reads them: no answer names that place
    /// yet (`PROSE-UI-762`). The page draws neither a superscript nor a
    /// subscript, so the two read off.
    fn drawn_marks(&self) -> ActiveMarks {
        let drawn = || {
            let (block, at) = self.caret_spot()?;
            let run = self.run_of(block)?;
            let text = self.shown_text(block)?;
            let end = ambre_core::char_to_byte(&text, at.as_axis::<ambre_core::Char>());
            let marks = if self.provisional_run(block).is_some() {
                run.marks().to_vec()
            } else {
                self.draft.marks_of(block, run.text(), run.marks())
            };
            let span = marks
                .into_iter()
                .find(|mark| mark.start < end && end <= mark.end)
                .unwrap_or_default();
            let (weight, slant) = run
                .style()
                .map(|style| (style.weight, style.slant))
                .unwrap_or_default();
            let state = |on: bool| if on { TriState::On } else { TriState::Off };
            Some(ActiveMarks {
                bold: state(span.bold.unwrap_or(weight).as_bool()),
                italic: state(span.italic.unwrap_or(slant).as_bool()),
                underline: state(span.underline.unwrap_or_default().as_bool()),
                strikethrough: state(span.strike.unwrap_or_default().as_bool()),
                code: state(span.kind.as_bool()),
                ..ActiveMarks::default()
            })
        };
        drawn().unwrap_or_default()
    }

    /// The marks the next letters take, where the caret stands.
    pub(super) fn held_marks(&self) -> HeldMarks {
        if self.holds_here() {
            self.held.marks
        } else {
            HeldMarks::default()
        }
    }

    /// The marks the insertion about to leave writes.
    pub(super) fn held_to_write(&self) -> HeldMarks {
        self.held.to_write()
    }

    /// The text took the marks held: the letters after it follow it.
    pub(super) fn held_written(&mut self) {
        self.held.carried = Carried::Yes;
    }

    /// The text before the caret changed: the next letter writes the marks.
    pub(super) fn held_again(&mut self) {
        self.held.carried = Carried::No;
    }

    /// Whether the caret stands where the marks held apply.
    pub(super) fn holds_here(&self) -> bool {
        self.cursor.is_some() && self.held.at == self.cursor
    }

    /// Drop the marks held once something other than the text moved the
    /// caret (`PROSE-FEAT-523`): the headings list, a menu, a note.
    pub(super) fn drop_moved_held(&mut self) {
        if !self.holds_here() {
            self.held = HeldStyle::default();
        }
    }

    /// The document moved the caret with its text, after a paste or under
    /// the edit of a peer: the marks held go along.
    pub(super) fn carry_held(&mut self) {
        self.held.at = self.cursor;
    }

    /// After an input: one that writes or deletes text carries the marks held
    /// along, and any other that moved the caret drops them
    /// (`PROSE-FEAT-523`).
    pub(super) fn settle_held(&mut self, input: &ProseInput) {
        match input {
            ProseInput::Text(_)
            | ProseInput::Compose(_)
            | ProseInput::ComposeEnd(_)
            | ProseInput::Paste { .. } => self.carry_held(),
            ProseInput::Key {
                key: ProseKey::Backspace | ProseKey::Delete | ProseKey::Enter,
                ..
            } => {
                self.held_again();
                self.carry_held();
            }
            ProseInput::Key {
                key: ProseKey::Undo | ProseKey::Redo,
                ..
            } => self.held = HeldStyle::default(),
            _ => self.drop_moved_held(),
        }
    }

    /// Whether a mark pressed now has no letter to write over: a caret, or a
    /// selection of empty cells (`PROSE-FEAT-522`).
    pub(super) fn selects_no_letter(&self) -> bool {
        if self.selection().is_none() && self.cell_range().is_none() {
            return true;
        }
        let Some(range) = self.cell_range() else {
            return false;
        };
        let table = crate::logic::outcome::tree_id(range.table);
        let Some(shape) = self.shaped.tables.get(&table) else {
            return false;
        };
        let mut cells = shape.cells.iter().filter(|cell| range.holds(cell));
        cells.all(|cell| {
            let mut texts = cell.blocks.iter();
            texts.all(|(id, _, _)| {
                let text = self.shown_text(block_id(*id));
                text.is_none_or(|text| text.is_empty())
            })
        })
    }
}
