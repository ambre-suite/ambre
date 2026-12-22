//! The format source: for each property of the text at the caret, the level
//! of the cascade that gives it
//! (`features/ambre-spec-prose-style-management.md section 3`).

use super::MarkKey;
use super::block::StyleId;
use super::mark::MarkValue;
use super::paragraph::ParagraphStyle;
use super::style::ParagraphField;

/// One property the format source names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceProperty {
    /// A property of the text: a mark root.
    Mark(MarkKey),
    /// A property of the paragraph.
    Paragraph(ParagraphField),
}

/// The value a row reads.
#[derive(Clone, Debug, PartialEq)]
pub enum SourceValue {
    /// The value of a mark, or `None` for a mark that is on or off.
    Mark(Option<MarkValue>),
    /// The paragraph field, alone set in this paragraph style.
    Paragraph(ParagraphStyle),
    /// The value the document defaults give.
    Default,
}

/// The level of the cascade that gives a property (`PROSE-STYLE-019`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceLevel {
    /// The text or the paragraph sets it itself. A clear removes it
    /// (`PROSE-STYLE-075`).
    Direct,
    /// The character style of the text, or `giver`, a parent of it.
    CharacterStyle {
        style: StyleId,
        giver: Option<StyleId>,
    },
    /// The style the paragraph names, or `giver`, a parent of it
    /// (`PROSE-STYLE-020`).
    ParagraphStyle {
        style: StyleId,
        giver: Option<StyleId>,
    },
    /// The built-in the paragraph reads as, from the values compiled in.
    BuiltIn(StyleId),
    /// The document defaults.
    Default,
}

/// One row of the format source.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceRow {
    pub property: SourceProperty,
    pub value: SourceValue,
    pub level: SourceLevel,
}
