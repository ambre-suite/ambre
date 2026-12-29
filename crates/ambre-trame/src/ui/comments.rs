// ambre-trame/src/ui/comments.rs
// ============================================================================
// What the comments section of the context panel shows and asks
// (`features/ambre-spec-trame-cell-comments.md` section 4).
//
// The section keeps no state of its own. It reads the threads the Logic
// thread last sent, keeps those of the active cell, and turns a press into a
// comment command. The chrome stamps the clock; this module names none.
// ============================================================================

use ambre_core::id::{Id, Thread};
use ambre_core::{Authored, Instant, ThreadState};

use crate::message::{CellPos, CellThread, ReplyId, TrameCommand};

/// What one control of the comments section asks of the sheet. It carries
/// the author's text, so it derives no `Debug` a log could print.
#[derive(Clone, PartialEq, Eq)]
pub enum CommentIntent {
    /// Open a thread on the active cell, holding `text`.
    Add { text: String },
    /// Append `text` to `thread`.
    Reply { thread: Id<Thread>, text: String },
    /// Write `text` in place of the text of `reply`.
    Edit {
        thread: Id<Thread>,
        reply: ReplyId,
        text: String,
    },
    /// Resolve `thread`, or open it again.
    SetState {
        thread: Id<Thread>,
        state: ThreadState,
    },
    /// Remove `thread` with its replies.
    Delete { thread: Id<Thread> },
}

impl CommentIntent {
    /// The command this intent becomes at `now`. A blank text sends nothing,
    /// so an empty field posts no reply (`TRAME-UI-224`).
    #[must_use]
    pub fn command(self, now: Instant<Authored>) -> Option<TrameCommand> {
        let filled = |text: String| (!text.trim().is_empty()).then_some(text);
        match self {
            Self::Add { text } => filled(text).map(|text| TrameCommand::AddComment { text, now }),
            Self::Reply { thread, text } => {
                filled(text).map(|text| TrameCommand::ReplyComment { thread, text, now })
            }
            Self::Edit {
                thread,
                reply,
                text,
            } => filled(text).map(|text| TrameCommand::EditReply {
                thread,
                reply,
                text,
                now,
            }),
            Self::SetState { thread, state } => {
                Some(TrameCommand::SetCommentState { thread, state })
            }
            Self::Delete { thread } => Some(TrameCommand::DeleteComment { thread }),
        }
    }
}

/// The threads on the cell `at`, in the order the sheet sent them. A thread
/// whose cell is gone sits on no cell, so no section shows it.
#[must_use]
pub fn threads_at(threads: &[CellThread], at: CellPos) -> Vec<CellThread> {
    threads
        .iter()
        .filter(|t| t.at == Some(at))
        .cloned()
        .collect()
}

/// The unit tests of the comments section.
#[cfg(test)]
#[path = "comments_tests.rs"]
mod tests;
