//! The bytes a workbook and a deck cross the module boundary as, and the
//! sniff of a WebP file.

use ambre_client_core::FileBytes;
use ambre_core::{Payload, PayloadKind};
use serde::Serialize;

use crate::ConvertError;

/// The role of Trame's form of a workbook, or of a report, as it crosses a
/// module boundary:
/// postcard bytes. Only the Office module and Trame decode them, so no other
/// module links their serde code. `Payload<WorkbookBytes>`.
pub enum WorkbookBytes {}

impl PayloadKind for WorkbookBytes {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("WorkbookBytes");
}

/// The bytes of `value`, an Excel model or report.
///
/// # Errors
///
/// [`ConvertError::Refused`] when postcard cannot write the value.
pub fn encode_workbook<T: Serialize>(value: &T) -> Result<Payload<WorkbookBytes>, ConvertError> {
    postcard::to_allocvec(value)
        .map(Payload::new)
        .map_err(|_| ConvertError::Refused(ambre_core::FileRefusal::Unwritable))
}

/// The value `bytes` hold, an Excel model or report.
///
/// # Errors
///
/// [`ConvertError::Malformed`] for bytes that decode to no such value.
pub fn decode_workbook<T: serde::de::DeserializeOwned>(
    bytes: &Payload<WorkbookBytes>,
) -> Result<T, ConvertError> {
    postcard::from_bytes(bytes.as_bytes()).map_err(|_| ConvertError::Malformed)
}

/// The role of a PowerPoint deck as it crosses into the Office module and
/// back: postcard bytes. Only that module and Toile decode them, so no
/// other module links the serde code of the deck. `Payload<DeckBytes>`.
pub enum DeckBytes {}

impl PayloadKind for DeckBytes {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("DeckBytes");
}

/// The bytes of `deck`.
///
/// # Errors
///
/// [`ConvertError::Refused`] when postcard cannot write the deck.
pub fn encode_deck(deck: &ambre_pptx::model::Deck) -> Result<Payload<DeckBytes>, ConvertError> {
    postcard::to_allocvec(deck)
        .map(Payload::new)
        .map_err(|_| ConvertError::Refused(ambre_core::FileRefusal::Unwritable))
}

/// The deck `bytes` hold.
///
/// # Errors
///
/// [`ConvertError::Malformed`] for bytes that decode to no deck.
pub fn decode_deck(bytes: &Payload<DeckBytes>) -> Result<ambre_pptx::model::Deck, ConvertError> {
    postcard::from_bytes(bytes.as_bytes()).map_err(|_| ConvertError::Malformed)
}

/// The deck a presentation reader answered, and its report.
///
/// # Errors
///
/// [`ConvertError::Malformed`] for bytes that decode to no such deck.
pub fn decode_imported_deck(
    bytes: &Payload<DeckBytes>,
) -> Result<ambre_pptx::model::ImportedDeck, ConvertError> {
    postcard::from_bytes(bytes.as_bytes()).map_err(|_| ConvertError::Malformed)
}

/// Whether `bytes` open as a WebP file: a RIFF container of the `WEBP` form.
/// A reader asks before it chooses the images module for a picture.
#[must_use]
pub fn is_webp(file: &Payload<FileBytes>) -> bool {
    let bytes = file.as_bytes();
    bytes.get(..4) == Some(b"RIFF".as_slice()) && bytes.get(8..12) == Some(b"WEBP".as_slice())
}
