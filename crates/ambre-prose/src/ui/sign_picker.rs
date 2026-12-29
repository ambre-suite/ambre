//! Where the picker of a special character hangs, and what a press of it
//! writes (`features/ambre-spec-prose-special-characters.md section 4`).

use ambre_client_core::Sign;
use ambre_core::{Point, Px, View};
use ambre_draw::Consumed;

use crate::message::ProseCommand;
use crate::ui::state::{ProseUiState, SendResult};

ambre_core::define_flag! {
    /// Whether the picker of a special character is open.
    pub enum SignPicker {
        Closed,
        Open,
    }
}

/// What a press of the picker hands the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignPick {
    /// This sign, at the caret. The picker stays open.
    Insert(Sign),
    /// The picker closes and writes nothing.
    Close,
}

impl ProseUiState {
    /// Open the picker under the caret (`PROSE-UI-730`). A reader opens none.
    pub(crate) fn open_sign_picker(&mut self) {
        if self.cursor.is_some() && self.band.access != crate::ui::band::ReadsOnly::Reads {
            self.sign_picker = SignPicker::Open;
        }
    }

    /// Where the open picker hangs on the canvas, `None` while it is closed.
    #[must_use]
    pub fn sign_picker_at(&self) -> Option<Point<Px<View>>> {
        if self.sign_picker == SignPicker::Closed {
            return None;
        }
        let cursor = self.cursor?;
        self.under((cursor.block_id, cursor.offset))
    }

    /// Act on a press of the picker. The sign is typed as it is: no form of
    /// the punctuation replaces it, and it opens no menu (`PROSE-FEAT-535`).
    pub(crate) fn pick_sign(
        &mut self,
        pick: SignPick,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        match pick {
            SignPick::Insert(sign) => self.type_text(sign.get().encode_utf8(&mut [0; 4]), send),
            SignPick::Close => {
                self.sign_picker = SignPicker::Closed;
                Consumed::Yes
            }
        }
    }
}
