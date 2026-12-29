//! Trame (spreadsheet) event surface (Logic thread -> UI Thread).
//!
//! The `TrameEvent` family plus its display value type [`DisplayCell`], carried
//! by move inside `AppEvent::Trame` of the Logic runtime. The command-side
//! value types it reuses (`CellStyle`, `CellHAlign`, `CellVAlign`, `Borders`, ...) arrive
//! by glob from the sibling command modules of `crate::message`.

pub use ambre_client_core::CellFloat;
pub use ambre_core::Cells;
pub use construct::{TrameConstruct, TrameReport};
pub use moves::{LineLayout, LineMoves, LineNow, LineRun, SpanNow, Told, kept_cell};
pub use refusal::TrameRefusal;
pub use stats::NumericStats;

/// The words of the parts of a chart a conversion loses.
mod chart_words;
/// The constructs a conversion report counts, and their words.
mod construct;
/// The `Debug` form of an event, with the document content redacted.
mod debug;
/// Where the lines of the sheet on screen went.
mod moves;
/// The refusals the Logic thread answers a command with.
mod refusal;
/// The numeric statistics of a selection.
mod stats;
/// The event vocabulary of Trame and its display types.
mod vocabulary;

pub use vocabulary::{CellBar, CellValueKind, ListArrow, Merge, RowFilter};
pub use vocabulary::{
    CondFormatPriority, DisplayCell, FrozenView, Overwide, SheetTab, SheetVisibility, TabStrip,
    TrameEvent,
};
