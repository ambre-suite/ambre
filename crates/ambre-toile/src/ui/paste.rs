//! What a paste on the bare board asks for, and the moment right after it
//! (`toile-clipboard`). Pure, so the host tier reads it.

use ambre_bus::{ClipboardBlob, Token};
use ambre_commands::{TitleWords, words};
use ambre_core::id::{Element, Id};
#[cfg(any(test, target_arch = "wasm32"))]
use ambre_core::{Commands, StaticKey};

#[cfg(any(test, target_arch = "wasm32"))]
use crate::message::DisplayElement;
use crate::message::{ClipboardPayload, ElementCreation, ForeignPaste, ToileError};

/// What a paste on the bare board lands.
#[derive(Debug, PartialEq)]
pub(crate) enum BoardPaste {
    /// Elements copied on a board.
    Elements(ClipboardPayload),
    /// What another application copied, or the text of an element.
    Foreign(ForeignPaste),
    /// Nothing the board reads: the user is told (`TOILE-359`).
    Nothing,
}

/// What `blob` lands on the bare board. The private bytes a board reads win
/// over the HTML and the text (`TOILE-355`). The bytes of another application
/// read as nothing, and its HTML and text stand beside them.
pub(crate) fn read(blob: &ClipboardBlob) -> BoardPaste {
    if let Some(body) = super::text_clip::body(blob) {
        return BoardPaste::Foreign(ForeignPaste::Letters(body));
    }
    let own = blob
        .ambre
        .as_ref()
        .and_then(|bytes| postcard::from_bytes::<ClipboardPayload>(bytes.as_bytes()).ok())
        // The bytes name no application. A range copied at the top of a sheet
        // starts with zeros, and can read as a board of no element.
        .filter(|payload| payload.elements.iter().any(|e| !e.fields.is_empty()));
    if let Some(payload) = own {
        return BoardPaste::Elements(payload);
    }
    match &blob.html {
        Some(html) if !html.trim().is_empty() => BoardPaste::Foreign(ForeignPaste::Page {
            text: blob.text.clone(),
            html: html.clone(),
        }),
        _ if blob.text.trim().is_empty() => BoardPaste::Nothing,
        _ => BoardPaste::Foreign(ForeignPaste::Letters(blob.text.as_str().into())),
    }
}

/// The words of a paste the board refused, or `None` for another error.
pub(crate) fn refusal(error: &ToileError) -> Option<&'static TitleWords> {
    const TOO_LONG: TitleWords =
        words!("This text is too long for one note. The limit is 20,000 characters.");
    const TOO_MANY: TitleWords =
        words!("This note has too many lines. The limit is 200 notes at once.");
    const NOTHING: TitleWords = words!("Nothing to paste: no text and no picture was found.");
    const PICTURE: TitleWords = words!("This picture is too large to paste.");
    const ITEMS: TitleWords = words!("This copy holds more items than a board takes at once.");
    Some(match error {
        ToileError::NoteTooLong => &TOO_LONG,
        ToileError::TooManyNotes => &TOO_MANY,
        ToileError::NothingToPaste => &NOTHING,
        ToileError::PastedPictureTooLarge => &PICTURE,
        ToileError::PasteTooLarge => &ITEMS,
        _ => return None,
    })
}

/// The moment right after a paste of one note.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum JustPasted {
    #[default]
    No,
    /// The paste left, and the board has not named its note yet.
    Sent(Token<ElementCreation>),
    /// The note stands, and the user has done nothing since.
    Note(Id<Element>),
}

/// What happens around a paste.
pub(crate) enum PasteStep<'a> {
    Sent(Token<ElementCreation>),
    Created(&'a Id<Element>, Option<Token<ElementCreation>>),
    /// The user changed the board.
    Edited,
    /// The selection as the frame finds it.
    Selection(&'a [Id<Element>]),
}

impl JustPasted {
    /// The command that leads the context bar in this moment: the split of
    /// the pasted note into one note per line (`TOILE-UI-532`).
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(crate) fn lead(
        &self,
        selection: &[Id<Element>],
        selected: &[DisplayElement],
    ) -> Option<StaticKey<Commands>> {
        let Self::Note(pasted) = self else {
            return None;
        };
        (super::menu::splittable(selection, selected) == Some(pasted))
            .then_some(super::menu::SPLIT_LINES)
    }

    /// The state after `step`. The next action of the user ends the moment.
    #[must_use]
    pub(crate) fn step(self, step: PasteStep<'_>) -> Self {
        match (self, step) {
            (_, PasteStep::Sent(token)) => Self::Sent(token),
            (Self::Sent(token), PasteStep::Created(id, Some(named))) if token == named => {
                Self::Note(id.clone())
            }
            (Self::Note(id), PasteStep::Selection([alone])) if *alone == id => Self::Note(id),
            (Self::Note(_), PasteStep::Selection(_)) | (_, PasteStep::Edited) => Self::No,
            (kept, PasteStep::Created(..) | PasteStep::Selection(_)) => kept,
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "paste_tests.rs"]
mod tests;
