//! The blocks a key moves, and the caret that goes with them
//! (`features/ambre-spec-prose-block-moves.md section 4`).

use ambre_core::index::Pos;
use ambre_core::{Doc, Px};

use crate::message::{DocChar, MoveStep, ProseCommand};
use crate::ui::band::ReadsOnly;
use crate::ui::state::{ProseUiState, SendResult};

/// A move asked for, and where the caret stood then. The next layout shows
/// the caret in its new place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Followed {
    /// The top of the caret, from the top of the column.
    from: Px<Doc>,
}

impl ProseUiState {
    /// Move the block of the caret, or every block the selection touches, by
    /// one place (`PROSE-UI-700`). A selected object goes alone
    /// (`PROSE-UI-688`). A reader moves nothing.
    pub(crate) fn move_blocks(
        &mut self,
        step: MoveStep,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) {
        if self.band.access == ReadsOnly::Reads {
            return;
        }
        let object = self
            .object_selected
            .map(|object| (object.block(), Pos::<DocChar>::ZERO));
        let Some((anchor, focus)) = object.map(|at| (at, at)).or_else(|| self.marks_spots()) else {
            return;
        };
        let sent = send(ProseCommand::MoveSelection {
            anchor,
            focus,
            step,
        });
        if sent.accepted() {
            self.pulled.followed = self.caret_span().map(|(from, _)| Followed { from });
        }
    }

    /// A layout was taken: a caret that moved with its block comes back into
    /// the window (`PROSE-UI-701`).
    pub(crate) fn follow_moved(&mut self) {
        let Some(Followed { from }) = self.pulled.followed.take() else {
            return;
        };
        if self.caret_span().is_some_and(|(top, _)| top != from) {
            self.reveal_caret();
        }
    }
}
