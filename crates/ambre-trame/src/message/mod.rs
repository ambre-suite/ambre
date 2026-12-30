//! Trame (spreadsheet) data plane: the whole typed content vocabulary of a Trame
//! document, both directions. It lives in the application's crate, beside the
//! view and the engine that use it, and the Sync worker never builds against it
//! (`BUS-032`, `ARCH-070`).
//!
//! - `command` -- the `TrameCommand` family (UI -> Logic), carried by
//!   `AppCommand::Trame` of the Logic runtime.
//! - `event` -- the `TrameEvent` family + `DisplayCell` (Logic -> UI), carried by
//!   `AppEvent::Trame` of the Logic runtime.
//! - `grid` -- the row, column and cell coordinates both directions carry,
//!   shared with Prose and re-exported from `ambre-bus`.
//! - `style` / `clipboard` / `features` / `find` -- the shared value types both
//!   directions reference (cell styles, filters, clipboard payloads, deferred
//!   feature payloads, find options).
//! - `text` -- the three forms a cell's text takes: source, stored, display.
//!
//! Re-globbed so every `crate::message::*` path (and the crate-root
//! re-export) resolves flat, and so a submodule's `super::CellStyle` reaches its
//! sibling value types.

/// The payloads of a copied or cut range.
mod clipboard;
/// The commands the UI sends to the Logic thread.
mod command;
/// The comment threads of a sheet, as the view reads them.
mod comments;
/// The events the Logic thread sends to the UI.
mod event;
/// The payloads of the deferred commands: fill, sort, conditional formats.
mod features;
/// The options of a find or a replace.
mod find;
/// The number pattern a user types, tried before it is written.
mod number_pattern;

/// The charts and the pictures over the cells.
mod floating;
/// The pivot tables: what a user asks of one, and what the panel shows.
mod pivot;
/// The cell of a collaborator, as the view reads it.
mod presence;
/// The cell styles, the filters and the number formats.
mod style;
/// The source, stored and display forms of a cell text.
mod text;
/// The duplicate rows and the split of a text.
mod tidy;

pub use ambre_bus::app::grid::{CellPos, CellRect, Col, MergeSpan, Row};
pub use ambre_client_core::number_pattern::{DateParts, DayOfMonth, PatternMarks};
pub use ambre_convert::picture::{DecodedPicture, MediaFailure, PictureShown, PrintedPicture};
pub use ambre_core::{Month, Year};
pub use clipboard::{ClipboardCell, ClipboardPayload, PayloadOrigin, turned_extent};
pub use command::{
    ChartPicture, CsvDelimiter, CsvImport, DefinedName, DelimiterByte, DocumentMember, EditSession,
    EndOf, Filled, Formulas, FreezeIntent, FrozenPane, GoTo, InvalidDefinedName, LineSize,
    MergeLines, NameEntry, NamePlace, PageMargins, PageOrientation, PageSetup, PageSetupPatch,
    PaperSize, PdfExport, PrintFit, PrintRange, ProtectionEntry, ProtectionHold, ProtectionTerms,
    ProtectionWrite, Selected, SelectionKind, SheetName, SheetNameKey, SheetNameRefusal,
    SheetProtections, SizeRefusal, TitleRow, Toward, TrameCommand, TrameExport, TrameImport,
    TrameInterop, WorkbookImport, export_stopped, inserted_lines,
};
pub use comments::{CellReply, CellThread, ReplyId, ReplyOwner};
pub use event::{
    CellBar, CellFloat, CellValueKind, Cells, CondFormatPriority, DisplayCell, FrozenView,
    LineLayout, LineMoves, LineNow, LineRun, ListArrow, Merge, NumericStats, Overwide, RowFilter,
    SheetTab, SheetVisibility, SpanNow, TabStrip, Told, TrameConstruct, TrameEvent, TrameRefusal,
    TrameReport, kept_cell,
};
pub use features::{
    CondFormatEntry, CondFormatKind, CondStyle, FillMode, FilterViewEntry, HeaderRow,
    InvalidNumberBounds, NumberBounds, Percent, RangeBounds, Ranks, RuleKind, RuleScope, RuleSide,
    SortKey, SortOrder, ValidationEntry, ValidationForm, ValidationKind, ValidationOnInvalid,
    ValidationTone, ViewCriterion,
};
pub use find::{CaseMatch, FindOptions, MatchExtent, SearchScope, SheetScope};
pub use number_pattern::{PatternRefusal, PatternShown, PatternTry};

pub use floating::{
    ChartHeads, ChartSource, ChartView, CornerTie, FLOATING_SIDES, FigureStyles, FloatingBody,
    FloatingPlace, FloatingSheet, FloatingView, FloatingWrite, LineNames, PictureSpot,
    SeriesChange, SeriesIn, SeriesShown, SeriesView, SourceView, StackEnd,
};
pub use pivot::{
    ColumnHolds, LabelKept, PivotArea, PivotBlocker, PivotColumnView, PivotField, PivotFieldView,
    PivotFigure, PivotLabel, PivotLabelView, PivotLabels, PivotOrigin, PivotPart, PivotPlace,
    PivotShare, PivotSheet, PivotSource, PivotStanding, PivotTotals, PivotUnread, PivotValueView,
    PivotView, PivotWrite, SourceGrows,
};
pub use presence::{PeerStep, RemoteCursor};
pub use style::{
    BorderEdit, BorderLine, BorderPen, BorderPreset, Borders, CELL_FONT_SIZE_MAX,
    CELL_FONT_SIZE_MIN, CellFormat, CellGround, CellHAlign, CellStyle, CellVAlign, Decimals,
    DecimalsStep, FilterKind, FilterOp, Grouping, Slant, Strikethrough, StylePatch, StyleToggle,
    Underline, Weight, Wrapping,
};
pub use text::{CellText, DisplayForm, SourceForm, StoredForm, TextForm, literal_of};
pub use tidy::{
    Compared, ComparedColumn, DuplicatesView, PartOver, Separator, SplitPart, SplitView, Tidied,
    TidyAsk, TidyTool, TidyView,
};
