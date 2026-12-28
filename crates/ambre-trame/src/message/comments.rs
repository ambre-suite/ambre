//! The comment threads of a sheet, as the view reads them
//! (`trame-cell-comments`).

use std::fmt;

use ambre_core::id::{Id, Thread, User};
use ambre_core::{Authored, DisplayName, Instant, ThreadState, Validated};

use super::CellPos;

/// One thread of the active sheet: its cell, its state and the replies a
/// reader may show (`TRAME-FEAT-054`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CellThread {
    /// The minted id the commands name the thread by.
    pub id: Id<Thread>,
    /// The cell the thread sits on, `None` once its row or its column is
    /// gone (`TRAME-FEAT-052`).
    pub at: Option<CellPos>,
    /// Open, or resolved.
    pub state: ThreadState,
    /// The replies whose every write resolves to their author, in thread
    /// order.
    pub replies: Vec<CellReply>,
}

/// The name a command gives one reply of a thread: the operation that wrote
/// it. A reply above it that goes or comes leaves the name as it is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ReplyId {
    pub peer: ambre_core::PeerId,
    pub counter: ambre_core::OpCounter,
}

ambre_core::define_flag! {
    /// Whether the user of this sheet wrote a reply, so may correct it
    /// (`TRAME-FEAT-108`).
    pub enum ReplyOwner {
        /// Another member wrote it.
        Another,
        /// The user of this sheet wrote it.
        Me,
    }
}

/// One reply of a thread, stamped by the engine from the session that wrote
/// it (`TRAME-FEAT-053`).
#[derive(Clone, PartialEq, Eq)]
pub struct CellReply {
    /// What a correction names it by.
    pub id: ReplyId,
    /// The display name the session or the imported file gave, if any.
    pub author: Option<Validated<DisplayName>>,
    /// The user every write to the reply resolves to.
    pub user: Id<User>,
    /// Whether that user is the one of this sheet.
    pub owner: ReplyOwner,
    /// The writer's clock, shown and never used to order.
    pub created_at: Instant<Authored>,
    /// When the author corrected the text last, `None` when they never did
    /// (`TRAME-FEAT-109`).
    pub edited_at: Option<Instant<Authored>>,
    /// The body.
    pub text: String,
}

// The reply's body is the author's: a log carries its length alone.
impl fmt::Debug for CellReply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CellReply")
            .field("id", &self.id)
            .field("author", &self.author)
            .field("user", &self.user)
            .field("owner", &self.owner)
            .field("created_at", &self.created_at)
            .field("edited_at", &self.edited_at)
            .field("text", &ambre_core::RedactedChars::of(&self.text))
            .finish()
    }
}
