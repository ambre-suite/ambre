//! The comment threads of a sheet, as the view reads them
//! (`trame-cell-comments`).

use std::fmt;

use ambre_core::id::{Id, Thread, User};
use ambre_core::{Authored, DisplayName, Instant, ThreadState, Validated};

use super::CellPos;

/// One thread of the active sheet: its cell, its state and the replies a
/// reader may show (`TRAME-FEAT-078`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CellThread {
    /// The minted id the commands name the thread by.
    pub id: Id<Thread>,
    /// The cell the thread sits on, `None` once its row or its column is
    /// gone (`TRAME-FEAT-076`).
    pub at: Option<CellPos>,
    /// Open, or resolved.
    pub state: ThreadState,
    /// The replies whose every write resolves to their author, in thread
    /// order.
    pub replies: Vec<CellReply>,
}

/// One reply of a thread, stamped by the engine from the session that wrote
/// it (`TRAME-FEAT-077`).
#[derive(Clone, PartialEq, Eq)]
pub struct CellReply {
    /// The display name the session or the imported file gave, if any.
    pub author: Option<Validated<DisplayName>>,
    /// The user every write to the reply resolves to.
    pub user: Id<User>,
    /// The writer's clock, shown and never used to order.
    pub created_at: Instant<Authored>,
    /// The body.
    pub text: String,
}

// The reply's body is the author's: a log carries its length alone.
impl fmt::Debug for CellReply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CellReply")
            .field("author", &self.author)
            .field("user", &self.user)
            .field("created_at", &self.created_at)
            .field("text", &ambre_core::RedactedChars::of(&self.text))
            .finish()
    }
}
