//! The inline highlights a block paint carries, and the span the Logic thread
//! answered on the laid run of its block.

use crate::logic::layout::run::RunChar;
use crate::message::DocChar;
use ambre_core::index::{Pos, Span};

/// What an inline highlight marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HighlightKind {
    Comment,
    Insertion,
    Deletion,
    /// A match of the search.
    Find,
    /// The match the search stands on.
    FindCurrent,
    /// The call of the note that holds the caret (`PROSE-UI-628`).
    NoteCall,
    /// A word the dictionary does not know: a wavy underline, no fill.
    Misspelled,
    /// A cross reference: a line under it, no fill (`PROSE-UI-695`).
    Reference,
    /// A cross reference whose target is gone: a dashed line.
    BrokenReference,
}

/// One inline highlight, on the laid run of its block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Highlight {
    pub kind: HighlightKind,
    pub span: Span<RunChar>,
}

impl Highlight {
    /// The light on the call of a note, at `span`.
    pub(crate) const fn call(span: Span<RunChar>) -> Self {
        Self {
            kind: HighlightKind::NoteCall,
            span,
        }
    }
}

/// The span `start..end` the Logic thread answered, on the laid run of its
/// block. It answers the comments, suggestions, links, find matches and
/// peers' positions. Those lists and the layout in force count the text it
/// holds, so [`Pos::as_axis`] carries each end over. The local draft
/// is not in either.
pub(crate) const fn answered_span(start: Pos<DocChar>, end: Pos<DocChar>) -> Span<RunChar> {
    Span::<RunChar>::new(start.as_axis::<RunChar>(), end.as_axis::<RunChar>())
}
