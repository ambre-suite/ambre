//! The typographic form of characters just typed
//! (`features/ambre-spec-prose-typographic-punctuation.md section 3`).

use super::axes::DocChar;
use super::block::BlockId;
use super::event::TextEdit;
use ambre_core::RedactedChars;
use ambre_core::index::{Delta, Pos, Span};
use std::fmt;

/// Characters the writer typed, and the form that takes their place.
///
/// Both texts are the user's, so `Debug` prints their lengths alone.
#[derive(Clone, PartialEq)]
pub struct Typeset {
    pub block_id: BlockId,
    /// Where the typed characters start.
    pub at: Pos<DocChar>,
    pub typed: String,
    pub form: &'static str,
}

impl Typeset {
    /// The range of the typed characters.
    #[must_use]
    pub fn span(&self) -> Span<DocChar> {
        Span::<DocChar>::from_len(
            self.at,
            ambre_core::char_len(&self.typed).as_axis::<DocChar>(),
        )
    }

    /// The two edits that replace the text, in the order they apply. The form
    /// goes in after the typed characters, so it takes their marks. Then the
    /// typed characters go.
    #[must_use]
    pub fn edits(&self) -> [TextEdit; 2] {
        let span = self.span();
        let form = ambre_core::char_len(self.form).as_axis::<DocChar>();
        [
            TextEdit {
                block_id: self.block_id,
                at: span.end,
                delta: Delta::<DocChar>::from_len(form),
            },
            TextEdit {
                block_id: self.block_id,
                at: self.at,
                delta: Delta::<DocChar>::from_len(span.end.len_from(self.at)).reversed(),
            },
        ]
    }
}

impl fmt::Debug for Typeset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Typeset")
            .field("block_id", &self.block_id)
            .field("at", &self.at)
            .field("typed", &RedactedChars::of(&self.typed))
            .field("form", &RedactedChars::of(self.form))
            .finish()
    }
}
