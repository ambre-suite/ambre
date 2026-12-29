//! The values of the style commands: one edit of a named style, and why a
//! style command is refused (`features/ambre-spec-prose-style-management.md`).

use super::MarkKey;
use super::axes::DocChar;
use super::block::{BlockId, ListStyle, StyleId};
use super::mark::MarkValue;
use super::paragraph::ParagraphStyle;
use ambre_core::index::Pos;
use ambre_core::{CommandNames, StaticKey};

/// One paragraph field of a style, which a reset takes back to the parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParagraphField {
    Align,
    IndentFirst,
    IndentLeft,
    IndentRight,
    SpaceBefore,
    SpaceAfter,
    LineHeight,
    KeepTogether,
    KeepWithNext,
    LoneLines,
    SameStyleGap,
}

impl ParagraphField {
    /// Every field, in the order of the edit view.
    pub const ALL: [Self; 11] = [
        Self::Align,
        Self::IndentFirst,
        Self::IndentLeft,
        Self::IndentRight,
        Self::SpaceBefore,
        Self::SpaceAfter,
        Self::LineHeight,
        Self::KeepTogether,
        Self::KeepWithNext,
        Self::LoneLines,
        Self::SameStyleGap,
    ];
}

/// One edit of a named style: each one writes one field, or takes one back
/// (`PROSE-STYLE-051`, `PROSE-STYLE-052`).
#[derive(Clone, Debug, PartialEq)]
pub enum StyleEdit {
    /// Set each paragraph field the value names, and no other.
    SetParagraph(ParagraphStyle),
    /// Set one character default, in the grammar of its mark. A key whose
    /// presence is the format carries `None`.
    SetMark {
        key: MarkKey,
        value: Option<MarkValue>,
    },
    /// Take these fields and character defaults back to the parent
    /// (`PROSE-STYLE-052`).
    Reset(Vec<super::SourceProperty>),
    /// Base the style on another one of its kind (`PROSE-STYLE-054`).
    SetParent(StyleId),
    /// Name the style of the paragraph a split at the end opens, or none
    /// (`PROSE-STYLE-072`).
    SetNext(Option<StyleId>),
    /// Give the paragraphs of the style a list kind, or none
    /// (`PROSE-STYLE-008`).
    SetNumbering(Option<ListStyle>),
}

/// Why a style command wrote nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StyleRefusal {
    /// A create or a rename with no name.
    #[error("a style needs a name")]
    EmptyName,
    /// A create or a rename to the name of another live style.
    #[error("this document already holds a style of that name")]
    NameTaken,
    /// The command names a style the document does not hold, or a deleted
    /// one.
    #[error("that style is not in the document")]
    NoSuchStyle,
    /// A rename, or a deletion with no override, of a built-in style.
    #[error("a built-in style keeps its name and stays in the document")]
    BuiltIn,
    /// A parent that would make the style its own ancestor.
    #[error("a style cannot be based on itself")]
    Cycle,
    /// A parent, or a next style, of the other kind.
    #[error("that style is of another kind")]
    OtherKind,
    /// A character default outside the formatting a style carries.
    #[error("a style carries formatting alone")]
    NotAFormat,
    /// An update to match whose first paragraph sets nothing over its style.
    #[error("the selection sets nothing over its style")]
    NothingToMatch,
}

/// The values of a style the edit view shows: its links, and its fields
/// folded as the panel reads a selection.
#[derive(Clone, Debug, PartialEq)]
pub struct StyleShown {
    pub style: StyleId,
    pub kind: crate::logic::document::sheet::StyleKind,
    /// The style it is based on, as stored.
    pub parent: Option<StyleId>,
    /// The style of the paragraph a split at the end opens, as stored.
    pub next: Option<StyleId>,
    /// The stored entry the style reads: itself, or the entry that takes
    /// the place of a built-in. `None` for a built-in no one edited.
    pub stored: Option<StyleId>,
    pub marks: super::ActiveMarks,
    /// For each property, the level that gives it. A row the style sets
    /// itself names no parent (`PROSE-STYLE-017`).
    pub sources: Vec<super::SourceRow>,
}

/// What a local deletion of a style changed, for the notice that offers its
/// Undo (`PROSE-STYLE-066`).
#[derive(Clone, Debug, PartialEq)]
pub struct StyleGone {
    /// The style as the command named it: a built-in name, or a stored id.
    pub style: StyleId,
    /// The stored entry the deletion marked. Undo restores this one.
    pub stored: StyleId,
    /// The name the entry holds. `None` for an entry with no name of its
    /// own, such as the one in the place of a built-in.
    pub name: Option<ambre_core::Opaque<crate::logic::document::sheet::StyleNames>>,
    /// The paragraphs that named the style, which now read as its parent.
    pub restyled: ambre_core::Count<super::count::Paragraphs>,
}

/// One command on the named styles of a document.
#[derive(Clone, Debug, PartialEq)]
pub enum StyleCommand {
    /// Read the styles the document holds, for the Styles section a page
    /// shows with nothing in focus. It writes nothing (`PROSE-STYLE-084`).
    ListStyles,
    /// Read the values a style resolves to, as the edit view shows them. It
    /// writes nothing; the answer is [`ProseEvent::StyleValues`].
    ///
    /// [`ProseEvent::StyleValues`]: super::ProseEvent::StyleValues
    ReadStyle { style: StyleId },
    /// The edit view closed: a remote change no longer reads its style
    /// again. It writes nothing and answers nothing.
    StopReadingStyle,
    /// Make a style of what the first block of a selection sets over its own
    /// style. The selection then names it, in the same commit
    /// (`features/ambre-spec-prose-style-management.md section 1.3`).
    CreateStyleFromSelection {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        name: ambre_core::Opaque<crate::logic::document::sheet::StyleNames>,
        kind: crate::logic::document::sheet::StyleKind,
    },
    /// Write one field of a style, or take one back. A built-in name edits
    /// the style that takes its place (`PROSE-STYLE-053`).
    EditStyle { style: StyleId, edit: StyleEdit },
    /// Move what the first block of a selection sets over its style into
    /// that style. The blocks of the selection then lose it
    /// (`features/ambre-spec-prose-style-management.md section 1.5`).
    UpdateStyleToMatch {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    },
    /// Write the name of a stored style, and nothing else (`PROSE-STYLE-061`).
    RenameStyle {
        style: StyleId,
        name: ambre_core::Opaque<crate::logic::document::sheet::StyleNames>,
    },
    /// Mark a stored style deleted, and write no block (`PROSE-STYLE-065`).
    DeleteStyle { style: StyleId },
    /// Take the deletion marker off stored entry `style`, as the Undo of the
    /// notice of a deletion does (`PROSE-STYLE-066`, `PROSE-STYLE-067`).
    RestoreStyle { style: StyleId },
    /// Remove the properties that the text or the paragraphs of a selection
    /// set themselves. The clear of a direct row of the format source sends
    /// one (`PROSE-STYLE-075`), and the cross of a field each one it shows.
    ClearSourceProperty {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        properties: Vec<super::SourceProperty>,
    },
}

impl StyleCommand {
    /// The page asks the list again on a later frame, so it may be lost.
    pub(super) const fn traffic(&self) -> ambre_bus::Traffic {
        match self {
            Self::ListStyles => ambre_bus::Traffic::Lossy,
            Self::ReadStyle { .. }
            | Self::StopReadingStyle
            | Self::CreateStyleFromSelection { .. }
            | Self::EditStyle { .. }
            | Self::UpdateStyleToMatch { .. }
            | Self::RenameStyle { .. }
            | Self::DeleteStyle { .. }
            | Self::RestoreStyle { .. }
            | Self::ClearSourceProperty { .. } => ambre_bus::Traffic::Lossless,
        }
    }

    /// What the person was doing, as a refusal names it.
    pub(super) fn name(&self) -> StaticKey<CommandNames> {
        StaticKey::new(match self {
            Self::ListStyles => "listing the styles",
            Self::ReadStyle { .. } => "reading the style",
            Self::StopReadingStyle => "closing the style",
            Self::CreateStyleFromSelection { .. } => "making a style of the selection",
            Self::EditStyle { .. } => "editing the style",
            Self::UpdateStyleToMatch { .. } => "updating the style to match the selection",
            Self::RenameStyle { .. } => "renaming the style",
            Self::DeleteStyle { .. } => "deleting the style",
            Self::RestoreStyle { .. } => "restoring the style",
            Self::ClearSourceProperty { .. } => "clearing the property",
        })
    }
}
