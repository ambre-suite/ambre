//! The clipboard inputs: a copy, a cut, a paste and a drop of text, and the
//! payload the host mirrors to the system clipboard
//! (`features/ambre-spec-prose-clipboard.md`).

use super::ProseInput;
use crate::logic::layout::run::Affinity;
use crate::message::{CursorPosition, ProseCommand, ProseEvent};
use crate::ui::state::{ProseUiState, SendResult};
use ambre_bus::PasteSource;
use ambre_commands::ClipboardWrite;
use ambre_core::{Point, Px, View};
use ambre_draw::Consumed;

/// Whether the view takes `event` after it left the document the event names.
/// The answer to a copy is one: the user copied it from that document to paste
/// it anywhere (`UI-THREAD-086`).
#[must_use]
pub fn outlives_its_document(event: &ProseEvent) -> bool {
    matches!(event, ProseEvent::Clipboard { .. })
}

impl ProseUiState {
    /// This state, holding the copies of `old`, the one under way too. A copy
    /// outlives the document it was taken from.
    #[must_use]
    pub fn keeping_copy_of(mut self, old: &mut Self) -> Self {
        self.copies = std::mem::take(&mut old.copies);
        self
    }

    /// The payload of the last copy, once, for the host to mirror to the
    /// system clipboard (`PROSE-UI-041`).
    pub fn poll_clipboard(&mut self) -> Option<ambre_bus::ClipboardBlob> {
        self.copies.publish()
    }

    /// Which answer of its copy the last blob drained was.
    #[must_use]
    pub fn copy_turn(&self) -> ambre_bus::CopyTurn {
        self.copies.turn()
    }

    /// The paste that what the host read stands for. The payload kept from
    /// the last copy serves while the host found this tab's token on the
    /// clipboard; otherwise what the host read serves (`PROSE-UI-043`). The
    /// choice is the one every view makes (`UI-THREAD-053`).
    #[must_use]
    pub fn paste_input(&self, read: ambre_bus::ClipboardBlob, from: PasteSource) -> ProseInput {
        let source = ambre_bus::ClipboardBlob::source(self.copies.kept(), &read, from);
        if source.form == ambre_core::PasteForm::Plain {
            // The menu path reads every half, so the view drops them itself.
            return ProseInput::Paste {
                text: source.text.clone(),
                html: None,
                rich: None,
            };
        }
        ProseInput::Paste {
            text: source.text.clone(),
            html: source.html.clone(),
            rich: source.ambre.clone(),
        }
    }

    /// Whether a copy has something to take: a picture or a range of text.
    #[must_use]
    pub fn copies_something(&self) -> bool {
        self.selected_picture().is_some() || self.selection().is_some()
    }

    /// Ask the Logic thread for the payload of the whole selection. A cut
    /// deletes it once the copy is sent, and not when the copy was refused
    /// (`PROSE-UI-044`, `PROSE-UI-110`). A refused copy is not consumed: no
    /// payload is under way (`UI-THREAD-084`).
    pub(super) fn copy(
        &mut self,
        write: ClipboardWrite,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let ticket = self.copies.ticket();
        // A selected picture is the thing chosen, before the text beside it
        // (`PROSE-UI-511`).
        let picture = self.selected_picture();
        let copy = match (picture, self.selection()) {
            (Some(picture), _) => ProseCommand::CopyPicture(ticket, picture.block),
            (None, Some((anchor, focus))) => ProseCommand::CopyRange {
                ticket,
                anchor,
                focus,
            },
            (None, None) => return Consumed::No,
        };
        if !send(copy).accepted() {
            return Consumed::No;
        }
        self.copies.asked(ticket);
        match (write, picture) {
            (ClipboardWrite::Copy, _) => {}
            (ClipboardWrite::Cut, Some(picture)) => self.remove_picture(picture, send),
            (ClipboardWrite::Cut, None) => {
                self.take_selection(send);
            }
        }
        Consumed::Yes
    }

    /// Paste over the selection, or at the caret. The content leaves as a
    /// command, and the view keeps no model of it (`PROSE-UI-013`).
    ///
    /// A paste over a selection leaves as one command that names the
    /// selection. One undo then takes back the paste and the text it
    /// replaced (`CHROME-184`). Only a paste of one plain line at a caret
    /// takes the typing path.
    pub(super) fn paste(
        &mut self,
        text: &str,
        html: Option<&str>,
        rich: Option<&ambre_core::Payload<ambre_core::ClipboardBytes>>,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let selection = self.selection();
        if selection.is_none() && rich.is_none() && html.is_none() && !text.contains('\n') {
            return self.type_into_menu(text, send);
        }
        let Some(cursor) = self.cursor else {
            return Consumed::No;
        };
        let (at, over) = match selection {
            Some((start, end)) => (start, Some(end)),
            None => ((cursor.block_id, cursor.offset), None),
        };
        let sent = send(ProseCommand::Paste {
            at,
            over,
            text: text.replace("\r\n", "\n"),
            html: html.map(str::to_owned),
            payload: rich.cloned(),
        });
        // The selection collapses to its start once the paste that replaces
        // it reached the channel, as a deletion of it would.
        if over.is_some() && sent.accepted() {
            self.set_caret(at);
            self.reveal_caret();
        }
        Consumed::Yes
    }

    /// Text dropped at a point: the caret goes there, collapsed, and the text
    /// takes the paste path (`PROSE-UI-204`). One line is one insertion,
    /// drawn from the draft; several lines are one paste. A drop off the
    /// text changes nothing.
    pub(super) fn drop_text(
        &mut self,
        at: Point<Px<View>>,
        text: &str,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let Some((block_id, offset)) = self.place_at(at) else {
            return Consumed::No;
        };
        self.slash = None;
        self.end_drag();
        self.cursor = Some(CursorPosition {
            block_id,
            offset,
            anchor: None,
        });
        self.caret_affinity = Affinity::Downstream;
        self.x_goal = None;
        let text = text.replace("\r\n", "\n");
        if text.contains('\n') {
            return self.paste(&text, None, None, send);
        }
        // The drop placed the caret, so it is the view's whether or not the
        // insertion landed.
        let _ = self.type_text(&text, send);
        Consumed::Yes
    }
}
