//! The form state of the correction of a comment
//! (`specs/3-Toile/features/ambre-spec-toile-comments.md`, `CHROME-693`).
//!
//! A user opens one of their own messages, types, and saves or gives up. The
//! view is `chrome::CommentsPanel`.

use ambre_core::id::{Id, Thread};
use ambre_core::index::Pos;
use ambre_core::{Authored, Instant};

use super::presenter::notes_delta;
use crate::message::{CommentMessage, TextDelta, ThreadMessage, WrittenBy};

/// The message under correction. The index of a message moves when a reply
/// lands before it, so the row is the thread and the time of the message.
#[derive(Clone, PartialEq, Eq)]
struct Editing {
    thread: Id<Thread>,
    ts: Instant<Authored>,
    draft: String,
}

/// What the correction decides from.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct State {
    /// `None` while the user corrects nothing.
    editing: Option<Editing>,
}

/// What happened to the correction.
#[derive(Clone, PartialEq, Eq)]
pub enum Msg {
    /// A press on Edit beside a message of the user, which reads `body`.
    EditPressed {
        thread: Id<Thread>,
        ts: Instant<Authored>,
        body: String,
    },
    Typed(String),
    /// Save, or Enter in the field. It carries the messages the thread holds
    /// now.
    SavePressed(Vec<CommentMessage>),
    /// Cancel, or Escape in the field.
    Dismissed,
    /// The panel shows this thread, or none.
    ThreadShown(Option<Id<Thread>>),
}

/// A text a user wrote prints as its length alone (`ZK-006`).
impl std::fmt::Debug for Msg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use ambre_core::Redacted;
        match self {
            Self::EditPressed { thread, ts, body } => f
                .debug_struct("EditPressed")
                .field("thread", thread)
                .field("ts", ts)
                .field("body", &Redacted::new(body))
                .finish(),
            Self::Typed(text) => f.debug_tuple("Typed").field(&Redacted::new(text)).finish(),
            Self::SavePressed(messages) => f.debug_tuple("SavePressed").field(messages).finish(),
            Self::Dismissed => f.write_str("Dismissed"),
            Self::ThreadShown(shown) => f.debug_tuple("ThreadShown").field(shown).finish(),
        }
    }
}

/// What the view does for the correction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Write the correction.
    Edit {
        thread: Id<Thread>,
        message: Pos<ThreadMessage>,
        delta: TextDelta,
    },
}

impl State {
    pub fn update(&mut self, msg: Msg) -> Vec<Ask> {
        match msg {
            Msg::EditPressed { thread, ts, body } => {
                self.editing = Some(Editing {
                    thread,
                    ts,
                    draft: body,
                });
                Vec::new()
            }
            Msg::Typed(text) => {
                if let Some(editing) = &mut self.editing {
                    editing.draft = text;
                }
                Vec::new()
            }
            // An empty message is no correction: the field stays open.
            Msg::SavePressed(messages) => self
                .editing
                .take_if(|editing| !editing.draft.trim().is_empty())
                .and_then(|editing| editing.write(&messages))
                .into_iter()
                .collect(),
            Msg::Dismissed => {
                self.editing = None;
                Vec::new()
            }
            Msg::ThreadShown(shown) => {
                self.editing.take_if(|e| Some(&e.thread) != shown.as_ref());
                Vec::new()
            }
        }
    }

    /// Whether the field of the message written at `ts` in `thread` is open.
    #[must_use]
    pub fn edits(&self, thread: &Id<Thread>, ts: Instant<Authored>) -> bool {
        self.editing
            .as_ref()
            .is_some_and(|e| e.thread == *thread && e.ts == ts)
    }

    /// The text of the field.
    #[must_use]
    pub fn draft(&self) -> &str {
        self.editing.as_ref().map_or("", |e| &e.draft)
    }
}

impl Editing {
    /// The write that turns the message, as the thread holds it now, into the
    /// draft. `None` when they are the same, or the thread lost the message.
    fn write(self, messages: &[CommentMessage]) -> Option<Ask> {
        let (index, held) = messages
            .iter()
            .enumerate()
            .find(|(_, m)| m.by == WrittenBy::Me && m.ts == self.ts)?;
        Some(Ask::Edit {
            delta: notes_delta(&held.body, &self.draft)?,
            message: Pos::from_usize(index),
            thread: self.thread,
        })
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "comment_edit_form_state_tests.rs"]
mod tests;
