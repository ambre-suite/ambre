//! The model of a Word document, as the format holds it
//! (`ambre-spec-prose-import-export.md section 3`).
//!
//! The model names the constructs of WordprocessingML that the codec reads
//! and writes, and nothing of Prose. A Word comment anchors on two markers
//! that may sit in two paragraphs, so the model keeps the two markers. A
//! tracked change wraps runs, so a run carries its revision. The mapping to
//! an application's form lives with that application.
//!
//! Every text a person wrote is content. So `Debug` prints its length alone,
//! through `Redacted`, and a log carries none of it (`INTEROP-004`).

/// The blocks of a Word document: paragraphs, lists, tab stops and tables.
mod document;
/// What a paragraph holds inline: runs, fields, changes, links and images.
mod inline;

pub use crate::word_style::{
    KeepLines, KeepNext, LineSpacing, ParagraphFormat, WidowControl, WordStyle, WordStyleKind,
};
pub use document::{
    Alignment, Block, CellBorder, GridSpan, HeadingDepth, ListDepth, ListKind, ListMembership,
    MAX_TAB_STOPS, Margins, MarkerText, NumberFormat, Orientation, PageSetup, Paragraph,
    ParagraphRole, Placement, RowRole, TabAlignment, TabLeader, TabStop, Table, TableCell,
    TableRow, TableRules, VerticalMerge, WordDate, WordDocument,
};
pub use inline::{
    BreakKind, Comment, CommentMarker, CommentState, Field, FieldKind, Image, ImageBytes,
    ImageFormat, Inline, Link, LinkTarget, ListInstance, Note, NoteKind, NoteMarker, Revision,
    RevisionKind, RevisionMarker, Run, RunFormat, VerticalPosition, WordId,
};
