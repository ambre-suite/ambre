//! Prose (word processor) data plane: the whole typed content vocabulary of a
//! Prose document, both directions (`features/ambre-spec-prose-engine.md`).
//! It lives in the application's crate, beside the engine and the view that
//! use it, and the Sync worker never builds against it (`BUS-032`,
//! `ARCH-070`). The Logic runtime carries it as `AppCommand::Prose` and
//! `AppEvent::Prose`. The plane is pure data: no `LoroDoc` handle, no
//! `unsafe`, US-keyboard characters only.

/// The notes, comments, suggestions, links and cross references the view lists.
mod annotation;
/// The axes and sequence kinds of the plane: a document character, a text change, a page.
mod axes;
/// The header and footer fields, targets and settings, and the edit mode.
mod band;
/// The identity, the type and the initializer of a block.
mod block;
/// The languages a code block can be marked as.
mod code;
/// The command enum: the content plane from the UI thread to the Logic thread.
mod command;
/// The debug form, the role gate and the name of each command.
mod command_meta;
/// The text counts of the word count.
mod count;
/// The event enum: the content plane from the Logic thread to the UI thread.
mod event;
/// The options, the matches and the refusals of a find.
mod find;
/// The marks pressed at a caret, for the letters typed next.
mod held;
/// The import and export formats, and the constructs a conversion reports.
mod interop;
/// The case a command gives the letters of a text.
mod letter_case;
/// The inline marks a run carries, and their values.
pub mod mark;
/// The paragraph style register: alignment, line height, spacing and keeps.
mod paragraph;
/// The picture values: a request, a decoded or printed picture, its size.
pub mod picture;
/// The presence sample of a cursor, local and remote.
mod presence;
/// The refusals and errors a command answers with.
mod refusal;
/// The part of a document a section break opens.
mod section;
/// The format source of the text at the caret.
mod source;
/// The commands on a misspelled word.
mod spelling;
/// The commands on the named styles, and their values.
mod style;
/// What a person decides on the suggestions of a document.
mod suggestion;
/// The vertical alignment and the border of a table cell.
mod table;
/// The heading numbers and the entries of a table of contents.
mod toc;
/// The values the toolbar shows for a selection.
mod toolbar;
/// The typographic form that replaces characters just typed.
mod typeset;

pub use annotation::{
    AnchorState, CommentReply, CommentThread, CrossRefKind, CrossRefTarget, FootnoteEntry,
    LinkSpan, RefGroup, RefTarget, ReplyOwner, ResolvedCrossRef, Resolver, Suggestion,
    SuggestionChange, SuggestionSpan,
};
pub use axes::{DocChar, Page, Part, TextAck, TextChangeSeq};
pub use band::{BandSet, BandState, DateFieldFormat, EditMode, FirstPage, HeaderField, HfTarget};
pub use block::{
    BlockId, BlockInit, BlockType, ListEdit, ListStyle, StyleId, TypedMarker, stored_code_lang,
};
pub use code::{CodeName, Language};
pub use command::ProseCommand;
pub use count::{CountedSelection, Graphemes, Paragraphs, SelectionCount, WordCount, Words};
pub use event::{BlockSeat, ChangeOrigin, ProseEvent, SharedLayout, TextEdit, TextMove, TextStep};
pub use find::{FindCommand, FindMatch, FindOptions, FindRefusal, FindReveal, PatternKind};
pub use held::HeldMarks;
pub use interop::{
    ConversionReport, ExportFormat, ImportFormat, LiftedBlock, PdfExport, ProseConstruct,
    ProseImport, ProseInterop, ReviewExport, WordExport,
};
pub use letter_case::{CaseStep, LetterCase};
pub use mark::MarkValue;
pub use paragraph::{
    Align, AspectLock, DropCap, DropCapEdit, DropCapLines, DropCapPlace, DropCapPosition,
    KeepTogether, KeepWithNext, LetterFont, LineHeight, LineHeightMode, LineSpacingMultiple,
    LineSpacingRatio, ListMarker, LoneLines, MAX_DROP_CAP_DISTANCE, MAX_TAB_STOPS, ParagraphStyle,
    SameStyleGap, TabAlignment, TabLeader, TabStop,
};
pub use picture::{
    DecodedPicture, DisplaySize, DropPlace, ImageAlign, ImageWrap, MediaFailure, MediaRequest,
    Orientation, PictureShown, PrintedPicture,
};
pub use presence::{
    CaretAudience, CursorPosition, EncodedCursor, PresencePayload, RemoteCursor, SampledCaret,
};
pub use refusal::{LeftOut, ProseError, ProseRefusal, RefusedAction, TableValue};
pub use section::{
    BreakKind, PageEdit, PageMargin, PageNumbering, PageStart, SectionBands, SectionEdit,
};
pub use source::{SourceLevel, SourceProperty, SourceRow, SourceValue};
pub use spelling::SpellingCommand;
pub use style::{ParagraphField, StyleCommand, StyleEdit, StyleGone, StyleRefusal, StyleShown};
pub use suggestion::SuggestionVerdict;
pub use table::{
    CellEdge, CellEdges, CellFormat, ColSize, LineAxis, LineSide, MOST_TABLE_COLS, MOST_TABLE_ROWS,
    MergeMode, TableBorders, TablePlace, VAlign,
};
pub use toc::{HeadingEntry, HeadingNumber, TableOfContents, TocEntry, TocNumbering};
pub use toolbar::{
    ActiveMarks, DefaultFont, FormatStep, IndentStep, MarkAction, MoveStep, ParagraphKind,
    SelectionValues, StyleChoice, StyleLook, TriState,
};
pub use typeset::Typeset;
// The kinds the intermediate form names live in its own crate, so the Office
// module can link the form (`features/ambre-spec-prose-import-export.md`).
pub use ambre_prose_form::{
    CodeLang, DroppedElement, EmptyCodeLang, FootnoteCall, HeadingLevel, HeadingLevelCode, MarkKey,
    OrderedStyle, OrderedStyleCode, SuggestionKind, TimeZone, TodoMark, UnsupportedFeature,
};

/// Why a conversion produced nothing (`INTEROP-002`, `PROSE-IO-047`).
pub use ambre_bus::interop::InteropError;

/// The plane tests: redaction, wire forms and the command table.
#[cfg(test)]
mod tests;
