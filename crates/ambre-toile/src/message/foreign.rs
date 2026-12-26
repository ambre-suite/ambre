//! What another application copied, as a paste on the bare board carries it.

use ambre_core::Body;

/// The content of a paste from another application (`toile-clipboard`).
#[derive(Clone, PartialEq)]
pub enum ForeignPaste {
    /// Letters no module has to read: a plain text, or the copy of a text of
    /// a board with its looks.
    Letters(Body),
    /// A page, with the plain text beside it. The text is blank when the
    /// clipboard holds a picture alone.
    Page { text: String, html: String },
}

// The words are the user's, so the form prints their count alone (`ZK-006`).
impl std::fmt::Debug for ForeignPaste {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Letters(body) => f.debug_tuple("Letters").field(body).finish(),
            Self::Page { text, html } => f
                .debug_struct("Page")
                .field("text", &ambre_core::RedactedChars::of(text))
                .field("html", &ambre_core::RedactedChars::of(html))
                .finish(),
        }
    }
}
