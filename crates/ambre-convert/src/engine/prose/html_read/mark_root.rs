//! The marks a paste sets, and the spelling of a mark's value.

use ambre_prose_form::MarkKey;

/// The marks a paste sets, each spelled as the key Prose's registry declares
/// it (`ambre-spec-prose-schema.md section 3`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MarkRoot {
    Bold,
    Italic,
    Underline,
    Strike,
    Superscript,
    Subscript,
    Code,
    Link,
    Ink,
    Highlight,
    FontSize,
    FontFamily,
}

impl MarkRoot {
    /// The key the document stores the mark under.
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Bold => "b",
            Self::Italic => "i",
            Self::Underline => "u",
            Self::Strike => "s",
            Self::Superscript => "sup",
            Self::Subscript => "sub",
            Self::Code => "c",
            Self::Link => "a",
            Self::Ink => "fg",
            Self::Highlight => "bg",
            Self::FontSize => "fs",
            Self::FontFamily => "ff",
        }
    }

    pub(super) fn key(self) -> MarkKey {
        MarkKey::from(self.as_str())
    }
}

/// The value of one mark, in the spelling the document stores.
pub(super) type MarkValue = String;
