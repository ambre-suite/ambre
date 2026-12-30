//! The version history of a document, between the page and the Logic thread
//! (`ambre-spec-versions.md section 4`).

use ambre_core::id::{self, Document, Id};
use ambre_core::{DocVersion, DocVersionName, Validated};

ambre_core::define_flag! {
    /// Whether the page shows the list of versions of a document.
    pub enum VersionList {
        /// It does not, so no change of the list is told.
        Hidden,
        /// It does: the list is told now, and at each change.
        Shown,
    }
}

/// What a member does with the versions of a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionRequest {
    /// The page shows the list, or hides it.
    Watch(VersionList),
    /// Mark the document as it stands now, under this name.
    Save { name: Validated<DocVersionName> },
    /// Give a version a name, whatever it had.
    Rename {
        version: Id<id::DocVersion>,
        name: Validated<DocVersionName>,
    },
    /// Take a version off the list.
    Delete { version: Id<id::DocVersion> },
    /// Put a deleted version back in the list.
    PutBack { version: Id<id::DocVersion> },
    /// Read the document as it stood at a version. The Logic thread answers
    /// [`VersionAnswer::Opened`].
    Open { version: Id<id::DocVersion> },
    /// The canvas shows the version that is open, and holds nothing of it yet.
    Show,
    /// Drop the version that is open. The canvas shows the document again,
    /// and holds nothing of it.
    Close,
    /// Write back what the open version shows.
    Restore,
    /// Take the last restore back, while no edit of this session followed it.
    UndoRestore,
}

/// What the Logic thread answers about the versions of a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionAnswer {
    /// The versions a reader lists, the newest first.
    Listed(Vec<DocVersion>),
    /// The version `version` is open under an identity of its own, which no
    /// other thread knows as a document, or it could not be read.
    Opened {
        version: Id<id::DocVersion>,
        outcome: Result<Id<Document>, VersionFailure>,
    },
    /// The document shows what the open version showed, or nothing changed.
    Restored(Result<(), VersionFailure>),
}

/// Why a version was not opened or not restored. The view makes the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionFailure {
    /// The module that reads old versions is not on this device yet, and did
    /// not download.
    NotFetched,
    /// The device stopped the read, for its memory most often.
    Stopped,
    /// The entry names no point of the history this build reads.
    Unreadable,
    /// The document takes no edit of this user now.
    Refused,
}
