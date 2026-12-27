//! The form state of the correction of a reply
//! (`features/ambre-spec-trame-cell-comments.md` section 4, `CHROME-693`).
//!
//! A user opens one of their own replies, types, and saves or gives up. The
//! view is `chrome::comments`.

use ambre_core::id::{Id, Thread};

use super::comments::CommentIntent;
use crate::message::ReplyId;

/// The reply under correction.
#[derive(Clone, PartialEq, Eq)]
struct Editing {
    thread: Id<Thread>,
    reply: ReplyId,
    /// The text as the user found it.
    found: String,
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
    /// A press on Edit beside a reply of the user, which reads `text`.
    EditPressed {
        thread: Id<Thread>,
        reply: ReplyId,
        text: String,
    },
    Typed(String),
    /// Save, or Enter in the field.
    SavePressed,
    /// Cancel, or Escape in the field.
    Dismissed,
}

/// A text a user wrote prints as its length alone (`ZK-006`).
impl std::fmt::Debug for Msg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use ambre_core::Redacted;
        match self {
            Self::EditPressed {
                thread,
                reply,
                text,
            } => f
                .debug_struct("EditPressed")
                .field("thread", thread)
                .field("reply", reply)
                .field("text", &Redacted::new(text))
                .finish(),
            Self::Typed(text) => f.debug_tuple("Typed").field(&Redacted::new(text)).finish(),
            Self::SavePressed => f.write_str("SavePressed"),
            Self::Dismissed => f.write_str("Dismissed"),
        }
    }
}

impl State {
    /// Takes `msg`, and answers what the sheet must do for it.
    pub fn update(&mut self, msg: Msg) -> Option<CommentIntent> {
        match msg {
            Msg::EditPressed {
                thread,
                reply,
                text,
            } => {
                self.editing = Some(Editing {
                    thread,
                    reply,
                    found: text.clone(),
                    draft: text,
                });
                None
            }
            Msg::Typed(text) => {
                if let Some(editing) = &mut self.editing {
                    editing.draft = text;
                }
                None
            }
            // An empty reply is no correction: the field stays open.
            Msg::SavePressed => self
                .editing
                .take_if(|editing| !editing.draft.trim().is_empty())
                .filter(|editing| editing.draft != editing.found)
                .map(|editing| CommentIntent::Edit {
                    thread: editing.thread,
                    reply: editing.reply,
                    text: editing.draft,
                }),
            Msg::Dismissed => {
                self.editing = None;
                None
            }
        }
    }

    /// Whether the field of `reply` is open.
    #[must_use]
    pub fn edits(&self, reply: ReplyId) -> bool {
        self.editing.as_ref().is_some_and(|e| e.reply == reply)
    }

    /// The text of the field.
    #[must_use]
    pub fn draft(&self) -> &str {
        self.editing.as_ref().map_or("", |e| &e.draft)
    }
}

/// The unit tests of the correction.
#[cfg(test)]
#[path = "comment_edit_form_state_tests.rs"]
mod tests;
