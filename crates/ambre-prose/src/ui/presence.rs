//! The presence sample the view sends as its caret moves
//! (`1-Foundations/ambre-spec-presence.md section 4`).
//!
//! The Logic thread puts a picture where this caret is, and a peer draws it.
//! The text a user types moves the caret on every replica by itself, since a
//! cursor rides the characters around it. So the view sends a sample only for
//! a move its text does not tell (`PROSE-174`).

use ambre_core::index::Pos;

use crate::logic::document::rebase;
use crate::message::{CaretAudience, CursorPosition, DocChar, ProseCommand, TextStep};
use crate::ui::state::{ProseUiState, SendResult};

/// What the Logic thread and the peers know of the caret.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Told {
    /// Nothing that holds: the next frame sends a sample.
    #[default]
    Nothing,
    /// The caret of the last sample, moved by the text since.
    Caret(CursorPosition),
    /// The caret the opening placed, which the Logic thread has not heard of.
    Opening(CursorPosition),
    /// The same, once the Logic thread knows it. No peer hears of it while it
    /// stands there (`PROSE-UI-586`).
    Start(CursorPosition),
}

/// Whether the caret still stands where the opening put it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Start {
    /// The user has not moved it.
    Stands,
    /// The user moved it, or the opening placed none.
    Left,
}

impl Told {
    fn place(self) -> Option<CursorPosition> {
        match self {
            Self::Nothing => None,
            Self::Caret(at) | Self::Start(at) => Some(at),
            Self::Opening(_) => None,
        }
    }
}

impl ProseUiState {
    /// Send the caret when it moved since the last sample. The host calls it
    /// once per frame, so a held key or a drag costs one sample per frame at
    /// most. A dropped sample is offered again on the next frame.
    ///
    /// It waits while a structural command is unanswered, since the caret is
    /// about to move. It also waits while the Logic thread has not heard which
    /// changes this caret counts.
    pub fn tell_caret(&mut self, send: &mut dyn FnMut(ProseCommand) -> SendResult) {
        let Some(pos) = self.cursor else {
            return;
        };
        if self.caret_told.place() == Some(pos) || self.waiting() || self.seen > self.sent_seen {
            return;
        }
        let (told, next) = match self.at_start() {
            Start::Stands => (CaretAudience::LogicAlone, Told::Start(pos)),
            Start::Left => (CaretAudience::Peers, Told::Caret(pos)),
        };
        if send(ProseCommand::UpdateCursor { pos, told }).accepted() {
            self.caret_told = next;
        }
    }

    /// Move the caret last told by edits of the text, as each peer does. A
    /// deletion that takes the character a peer's cursor rides forgets it.
    /// Text typed there next may fall on either side of that cursor. Text that
    /// went to another block took the character too: a peer's cursor stays
    /// where it was.
    pub(super) fn carry_told(&mut self, steps: &[TextStep]) {
        let through = |mut told: CursorPosition| {
            for step in steps {
                (told.block_id, told.offset) = carried(step, (told.block_id, told.offset))?;
                if let Some(anchor) = told.anchor {
                    told.anchor = Some(carried(step, anchor)?);
                }
            }
            Some(told)
        };
        self.caret_told = match self.caret_told {
            Told::Nothing => Told::Nothing,
            Told::Caret(at) => through(at).map_or(Told::Nothing, Told::Caret),
            told @ (Told::Opening(_) | Told::Start(_)) => told,
        };
    }

    /// Whether the caret is still where the opening put it.
    pub(super) fn at_start(&self) -> Start {
        match self.caret_told {
            Told::Opening(at) | Told::Start(at) if self.cursor == Some(at) => Start::Stands,
            _ => Start::Left,
        }
    }

    /// A change of another session landed under the caret of the opening. The
    /// caret stays at the start of its block (`PROSE-UI-566`). The last text
    /// of a document may arrive after the page shows, and the first letters go
    /// before it. The Logic thread hears of the caret again, since its
    /// own moved with the text. No peer holds it, so none is told.
    pub(super) fn follow_start(&mut self, start: Start) {
        if start == Start::Stands && self.at_start() == Start::Left {
            if let Some(cursor) = &mut self.cursor {
                cursor.offset = Pos::<DocChar>::ZERO;
            }
            self.caret_told = self.cursor.map_or(Told::Nothing, Told::Opening);
        }
    }

    /// The user placed the caret or typed: the caret of the opening is theirs
    /// from now on, even where it did not move.
    pub(super) fn end_start(&mut self) {
        if matches!(self.caret_told, Told::Opening(_) | Told::Start(_)) {
            self.caret_told = Told::Nothing;
        }
    }
}

/// Where `step` moves a place. `None` when it takes the character there out of
/// its block.
fn carried(step: &TextStep, place: rebase::Place) -> Option<rebase::Place> {
    let (block, offset) = place;
    let taken = match step {
        TextStep::Edit(edit) => {
            edit.block_id == block
                && edit.delta.is_negative()
                && (edit.at..edit.at + edit.delta.magnitude()).contains(&offset)
        }
        TextStep::Move(moved) => moved.from == block && offset >= moved.at,
    };
    (!taken).then(|| rebase::through_all(place, std::slice::from_ref(step)))
}
