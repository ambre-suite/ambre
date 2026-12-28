//! The errors of the engine.

use super::ElementKind;
use ambre_core::id::{Connector, Element, Id, Thread};
use std::fmt;

/// Why the board refused a command. The reason of a failed write may quote
/// the board, so `Debug` prints its length alone.
#[derive(Clone, PartialEq, Eq, thiserror::Error)]
pub enum ToileError {
    #[error("element {} not found", .0.as_str())]
    NoSuchElement(Id<Element>),
    #[error("connector {} not found", .0.as_str())]
    NoSuchConnector(Id<Connector>),
    #[error("comment thread {} not found", .0.as_str())]
    NoSuchThread(Id<Thread>),
    #[error("{} cannot be created via CreateElement", .kind.type_tag())]
    NotCreatable { kind: ElementKind },
    #[error("InitContent does not match the requested element kind")]
    ContentKindMismatch,
    #[error("an element needs a finite size that is not empty")]
    UnusableSize,
    #[error("a group needs at least two distinct members")]
    GroupNeedsTwo,
    #[error("element {} is not a group", .0.as_str())]
    NotAGroup(Id<Element>),
    #[error("a collaborator's change could not be applied; the board may be behind")]
    RemoteImportFailed,
    #[error("boolean op needs at least two eligible shape / path elements")]
    BooleanNeedsTwo,
    /// The shapes on top cover the bottom one whole.
    #[error("boolean op produced an empty result")]
    BooleanEmpty,
    /// The shapes to intersect share no area.
    #[error("the shapes do not overlap")]
    NoOverlap,
    #[error("the board engine could not write the change")]
    WriteFailed,
    /// The session has minted every id its counter holds. A fresh id would
    /// repeat one, and overwrite the thing that holds it. A reopened board
    /// mints under a new PeerID.
    #[error("this session has no fresh id left; reopen the board to create more")]
    IdsExhausted,
    /// A paste names more elements and connectors than one import may
    /// create (`UI-THREAD-082`). Any page can write the private type, so its
    /// count is a count a stranger chose.
    #[error("the paste holds more items than a board takes at once")]
    PasteTooLarge,
    /// A pasted text holds more letters than one note takes (`TOILE-358`).
    #[error("the pasted text is longer than a note takes")]
    NoteTooLong,
    /// A note holds more lines than one split makes notes of (`TOILE-361`).
    #[error("the note holds more lines than a split takes")]
    TooManyNotes,
    /// The clipboard held no text and no picture a board reads (`TOILE-359`).
    #[error("the paste holds nothing a board reads")]
    NothingToPaste,
    /// A pasted picture passes the bound of the clipboard (`TOILE-359`).
    #[error("the pasted picture is too large")]
    PastedPictureTooLarge,
    /// A paste landed, and a picture of it shows its thumbnail for good: its
    /// copy held no file (`TOILE-353`).
    #[error("a pasted picture came without its file")]
    PictureNotCopied,
    /// The same, for a file past what one copy carries (`TOILE-353`).
    #[error("a pasted picture is too large for a copy")]
    PictureTooLarge,
    /// The same, for a picture this board could not store (`TOILE-353`).
    #[error("a pasted picture could not be stored")]
    PictureNotStored,
    /// A show asked of a board that holds no frame (`TOILE-FEAT-118`).
    #[error("the board holds no frame to present")]
    NoFrameToPresent,
}

impl fmt::Debug for ToileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchElement(id) => f.debug_tuple("NoSuchElement").field(id).finish(),
            Self::NoSuchConnector(id) => f.debug_tuple("NoSuchConnector").field(id).finish(),
            Self::NoSuchThread(id) => f.debug_tuple("NoSuchThread").field(id).finish(),
            Self::NotCreatable { kind } => {
                f.debug_struct("NotCreatable").field("kind", kind).finish()
            }
            Self::ContentKindMismatch => f.write_str("ContentKindMismatch"),
            Self::UnusableSize => f.write_str("UnusableSize"),
            Self::GroupNeedsTwo => f.write_str("GroupNeedsTwo"),
            Self::NotAGroup(id) => f.debug_tuple("NotAGroup").field(id).finish(),
            Self::RemoteImportFailed => f.write_str("RemoteImportFailed"),
            Self::BooleanNeedsTwo => f.write_str("BooleanNeedsTwo"),
            Self::BooleanEmpty => f.write_str("BooleanEmpty"),
            Self::NoOverlap => f.write_str("NoOverlap"),
            Self::WriteFailed => f.write_str("WriteFailed"),
            Self::IdsExhausted => f.write_str("IdsExhausted"),
            Self::PasteTooLarge => f.write_str("PasteTooLarge"),
            Self::NoteTooLong => f.write_str("NoteTooLong"),
            Self::TooManyNotes => f.write_str("TooManyNotes"),
            Self::NothingToPaste => f.write_str("NothingToPaste"),
            Self::PastedPictureTooLarge => f.write_str("PastedPictureTooLarge"),
            Self::PictureNotCopied => f.write_str("PictureNotCopied"),
            Self::PictureTooLarge => f.write_str("PictureTooLarge"),
            Self::PictureNotStored => f.write_str("PictureNotStored"),
            Self::NoFrameToPresent => f.write_str("NoFrameToPresent"),
        }
    }
}
