//! The comment threads (`toile-comments`).

use super::ThreadMessage;
use ambre_core::id::{Element, Id, Thread, User};
use ambre_core::index::Len;
use ambre_core::{Authored, Instant};
use kurbo::Point;
use serde::{Deserialize, Serialize};
use std::fmt;

// -----------------------------------------------------------------------------
// Comment threads (`toile-comments`) -- the asynchronous half of collaborating
// on a board. A thread is its own entry under a minted id, so two peers
// commenting on one spot mint distinct threads (`TOILE-FEAT-011`).
// -----------------------------------------------------------------------------

/// What a comment thread hangs on (`toile-comments`, `TOILE-024`). An element
/// anchor tracks the element through every move; a point anchor carries a remark
/// on empty board. A viewport coordinate is never an anchor: it means nothing on
/// the second screen.
///
/// Postcard-encoded into the thread map's `anchor` key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CommentAnchor {
    Element(Id<Element>),
    Point(kurbo::Point),
}

ambre_core::define_flag! {
    /// Who wrote a message, as the reader of the board sees it. Only its
    /// author corrects a message (`TOILE-UI-565`).
    pub enum WrittenBy {
        Another,
        Me,
    }
}

/// One message of a thread, read from the CRDT (`toile-comments`). The
/// `author` is the canonical `Id<User>`, never a `PeerID` (`TOILE-FEAT-014`). The
/// reader sees the `ts`, and nothing orders by it (`TOILE-FEAT-012`).
/// `Debug` prints the length of the body alone.
#[derive(Clone, PartialEq, Eq)]
pub struct CommentMessage {
    pub author: Id<User>,
    /// Whether the local user wrote it.
    pub by: WrittenBy,
    pub ts: Instant<Authored>,
    /// When the author last corrected the message, `None` before a first
    /// correction (`TOILE-FEAT-126`). Shown, and nothing orders by it.
    pub edited: Option<Instant<Authored>>,
    pub body: String,
}

impl fmt::Debug for CommentMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommentMessage")
            .field("author", &self.author)
            .field("by", &self.by)
            .field("ts", &self.ts)
            .field("edited", &self.edited)
            .field("body", &ambre_core::RedactedChars::of(&self.body))
            .finish()
    }
}

/// A whole thread, read on demand (`toile-comments`). Derived on read, never
/// stored: the display viewport carries the pins alone, so a body reaches the UI
/// only through this projection (`TOILE-026`). `messages` is in the
/// `LoroMovableList` order.
#[derive(Clone, Debug, PartialEq)]
pub struct CommentThread {
    pub id: Id<Thread>,
    pub anchor: CommentAnchor,
    pub resolved: ambre_core::ThreadState,
    pub messages: Vec<CommentMessage>,
}

/// One pin of the derived viewport (`toile-comments`, `TOILE-026`). Carries
/// where the pin sits, how many messages the thread holds and the resolved
/// flag -- and no body (`TOILE-205`).
///
/// `at` is a world point: the anchor point itself, or the top-right corner of
/// the anchored element, which the pin follows through every move. The painter
/// maps it to screen and draws a constant-size marker there (`TOILE-UI-022`).
#[derive(Clone, Debug, PartialEq)]
pub struct CommentPin {
    pub thread: Id<Thread>,
    pub at: Point,
    pub messages: Len<ThreadMessage>,
    pub resolved: ambre_core::ThreadState,
}

/// One row of the board-wide thread list (`toile-comments`). The panel shows
/// every thread, including one whose anchor element is gone
/// (`TOILE-FEAT-016`). This list therefore reads the whole document, not the
/// culled viewport. `preview` is the opening message, so a reader recognises
/// the thread before opening it. The rest of the conversation arrives only when
/// the reader opens the thread (`TOILE-205`). `Debug` prints the length of
/// the preview alone.
#[derive(Clone, PartialEq)]
pub struct CommentSummary {
    pub id: Id<Thread>,
    pub anchor: CommentAnchor,
    pub resolved: ambre_core::ThreadState,
    pub messages: Len<ThreadMessage>,
    pub preview: String,
}

impl fmt::Debug for CommentSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommentSummary")
            .field("id", &self.id)
            .field("anchor", &self.anchor)
            .field("resolved", &self.resolved)
            .field("messages", &self.messages)
            .field("preview", &ambre_core::RedactedChars::of(&self.preview))
            .finish()
    }
}
