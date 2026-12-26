//! The presence sample the view sends as its caret moves
//! (`1-Foundations/ambre-spec-presence.md section 4`).
//!
//! The Logic thread puts a picture where this caret is, and a peer draws it.
//! The text a user types moves the caret on every replica by itself, since a
//! cursor rides the characters around it. So the view sends a sample only for
//! a move its text does not tell (`PROSE-174`).

use crate::logic::document::rebase;
use crate::message::{ProseCommand, TextEdit};
use crate::ui::state::{ProseUiState, SendResult};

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
        if self.caret_told == Some(pos) || self.waiting() || self.seen > self.sent_seen {
            return;
        }
        if send(ProseCommand::UpdateCursor { pos }).accepted() {
            self.caret_told = Some(pos);
        }
    }

    /// Move the caret last told by edits of the text, as each peer does. A
    /// deletion that takes the character a peer's cursor rides forgets it.
    /// Text typed there next may fall on either side of that cursor.
    pub(super) fn carry_told(&mut self, edits: &[TextEdit]) {
        for edit in edits {
            let Some(told) = &mut self.caret_told else {
                return;
            };
            let ends = std::iter::once((told.block_id, &mut told.offset))
                .chain(told.anchor.as_mut().map(|(block, offset)| (*block, offset)));
            let mut taken = false;
            for (block, offset) in ends {
                taken |= edit.block_id == block
                    && edit.delta.is_negative()
                    && (edit.at..edit.at + edit.delta.magnitude()).contains(offset);
                *offset = rebase::through_all(*offset, block, std::slice::from_ref(edit));
            }
            if taken {
                self.caret_told = None;
            }
        }
    }
}
