//! The leaf of the tree. A run holds its text, its weight and its slant,
//! the comments and changes over it, and a look a format may not keep.

use crate::{
    FootnoteCall, InlineCode, IrChange, IrThread, OwnStyle, Referencing, Subscript, Superscript,
};
use ambre_core::index::Pos;
use ambre_core::{Ordinal, Slant, Strikethrough, Underline, Weight};
use serde::{Deserialize, Serialize};

/// A run of text and what it carries. The text is content, so `Debug`
/// prints its length alone.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrRun {
    pub text: String,
    /// Bold, regular over a bold style, or `None` for the weight of the
    /// style (`PROSE-IO-161`).
    pub bold: Option<Weight>,
    /// Italic, upright over an italic style, or `None` for the slant of the
    /// style, as the two lines below (`PROSE-IO-161`).
    pub italic: Option<Slant>,
    pub underline: Option<Underline>,
    pub strikethrough: Option<Strikethrough>,
    /// Capitals drawn over the text as typed (`PROSE-IO-164`).
    pub casing: ambre_core::Casing,
    pub superscript: Superscript,
    pub subscript: Subscript,
    pub code: InlineCode,
    pub link: Option<ambre_core::LinkUrl>,
    /// A colour, a background, a size or a family the form carries no value
    /// of: a reader that cannot read the value sets it.
    pub styled: OwnStyle,
    /// The colour, the background, the size and the family the form
    /// carries the value of.
    pub look: IrLook,
    /// The id of the character style the run carries, as the file spells it:
    /// a key of [`crate::IrStyles::named`].
    pub style: Option<ambre_core::Redacted<String>>,
    /// The threads whose anchor covers the run.
    pub comments: Vec<Pos<IrThread>>,
    /// The suggested insertion the run is part of.
    pub insertion: Option<Pos<IrChange>>,
    /// The suggested deletion the run is part of.
    pub deletion: Option<Pos<IrChange>>,
    pub cross_ref: Referencing,
    /// The ordinal of the footnote this run calls.
    pub footnote_ref: Option<Ordinal<FootnoteCall>>,
}

impl IrRun {
    /// A run of plain text.
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// Whether the run carries a colour, a background, a size or a family,
    /// by its value or by the flag alone. A writer with no syntax for any of
    /// them reports the run (`PROSE-IO-004`).
    #[must_use]
    pub fn carries_look(&self) -> bool {
        self.styled == OwnStyle::Styled || !self.look.is_plain()
    }
}

/// The look of a run whose value the form carries: the four marks the HTML
/// reader and the HTML writer read (`PROSE-IO-025`). A family name may be one
/// a user typed, so `Debug` prints its length alone.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrLook {
    /// The ink of the text.
    pub color: Option<ambre_core::Rgba>,
    /// The highlight behind the text.
    pub background: Option<ambre_core::Rgba>,
    pub font_size: Option<ambre_core::FontSize>,
    pub font_family: Option<ambre_core::FontFamily>,
}

impl IrLook {
    /// Whether the run carries none of the four.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

impl std::fmt::Debug for IrLook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IrLook")
            .field("color", &self.color)
            .field("background", &self.background)
            .field("font_size", &self.font_size)
            .field(
                "font_family",
                &self
                    .font_family
                    .as_ref()
                    .map(|family| ambre_core::Redacted::new(family.label())),
            )
            .finish()
    }
}

impl std::fmt::Debug for IrRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IrRun")
            .field("text", &ambre_core::Redacted::new(&self.text))
            .field("bold", &self.bold)
            .field("italic", &self.italic)
            .field("underline", &self.underline)
            .field("strikethrough", &self.strikethrough)
            .field("casing", &self.casing)
            .field("superscript", &self.superscript)
            .field("subscript", &self.subscript)
            .field("code", &self.code)
            .field("link", &self.link)
            .field("styled", &self.styled)
            .field("look", &self.look)
            .field("style", &self.style)
            .field("comments", &self.comments)
            .field("insertion", &self.insertion)
            .field("deletion", &self.deletion)
            .field("cross_ref", &self.cross_ref)
            .field("footnote_ref", &self.footnote_ref)
            .finish()
    }
}
