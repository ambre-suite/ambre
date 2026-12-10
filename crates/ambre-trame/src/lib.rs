//! Trame (spreadsheet) application crate.
//!
//! Holds **everything** specific to Trame:
//!
//! - [`logic`] -- [`TrameState`], the per-document model driven by the Logic
//!   thread (CRDT / formula engine), plus its command/event handlers.
//! - [`ui`] -- `TrameUiState` + the `DrawSurface` renderer driven by the UI
//!   Thread (wgpu / text layout).
//! - [`TOTAL_ROWS`] / [`TOTAL_COLS`] -- grid dimensions shared by the logic
//!   (bounds clamping) and the UI (virtual-scroll math).
//!
//! - [`message`] -- the IPC message types ([`TrameCommand`], [`TrameEvent`],
//!   [`DisplayCell`]) and their value types. It is Trame's own vocabulary,
//!   which the envelopes of `ambre-bus` carry as a type parameter (`BUS-032`).
//!
//! The UI half is consumed by `ambre-app` and the logic half by `ambre-logic`;
//! both link into the single WASM binary.

/// Canonical spreadsheet column-label conversions (`col_to_alpha` /
/// `alpha_to_col`), shared by the formula engine, logic, and UI/chrome.
pub mod columns;
pub mod formula;
/// The hash tables of the crate, under a key drawn once per process
/// (`TRAME-292`).
pub mod hash;
pub mod logic;
pub mod message;
pub mod model;
/// Shared, `DrawSurface`-generic grid rendering primitives (`GridLayout`,
/// `draw_cells_on`, `draw_grid_lines_on`, `draw_col_headers_on`, ...). Composed
/// by `ui::renderer` for the screen and by the future PDF path for export.
pub mod render;
pub mod ui;

/// Trame-specific chrome (format toolbar, selection toolbar, command wiring),
/// built on the `ambre-chrome` toolkit. Wasm-only (leptos CSR + DOM): the
/// launcher mounts it; host logic tests never compile it.
#[cfg(target_arch = "wasm32")]
pub mod chrome;

/// Test double for the Sync thread (`MockSyncHandle`), used by controller tests
/// to capture emitted `SyncCommand`s and relay CRDT deltas between peers. Built
/// only for the crate's own test runs.
#[cfg(test)]
pub mod test_support;

pub use crate::message::{
    BorderEdit, BorderPreset, BorderStyle, Borders, CellBorder, CellFormat, CellStyle,
    ClipboardCell, ClipboardPayload, CondFormatKind, CondStyle, CsvDelimiter, Decimals,
    DecimalsStep, DefinedName, DisplayCell, EditSession, FillMode, FilterKind, FilterOp, HAlign,
    HeaderRow, SelectionKind, SortKey, SortOrder, StylePatch, TabStrip, TrameCommand, TrameEvent,
    VAlign, ValidationKind, ValidationOnInvalid,
};
pub use ambre_bus::{CellPos, CellRect, Col, MergeSpan, Row};
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Px};
pub use logic::docfile::{export_ambre_plaintext, import_ambre_plaintext};
pub use logic::{
    CaseMatch, FindOptions, MatchExtent, PrintPace, SearchScope, SheetScope, TrameOutcome,
    TrameState,
};

/// The width of a column never resized, before the zoom. The Logic thread fills
/// the viewport slice with it, and the UI lays out the columns past the slice.
pub const COL_WIDTH: Px<Doc> = Px::<Doc>::new(92.0);
/// The line the default body font takes, before the zoom: Noto Sans sets its
/// ascent and descent on 2789 units of a 2048-unit em (`TRAME-UI-197`).
pub const BODY_LINE: Px<Doc> = Px::<Doc>::new(render::BODY_SIZE.get() * 2789.0 / 2048.0);
/// The advance of one digit of the header face before the zoom: every digit
/// of Noto Sans takes 1171 units of a 2048-unit em (`TRAME-UI-198`).
pub const HEADER_DIGIT: Px<Doc> = Px::<Doc>::new(render::HEADER_SIZE.get() * 1171.0 / 2048.0);
/// The padding above and below the line of a row never resized. 3 px keeps
/// the 26 px row of the mockup at the 11 point default (`TRAME-UI-197`).
pub const CELL_PAD_Y: Px<Doc> = Px::<Doc>::new(3.0);
/// The height of a row never resized, before the zoom: the line of the default
/// font and its padding, rounded to a whole pixel (`TRAME-UI-197`). A change
/// of the default font moves the row with it.
pub const ROW_HEIGHT: Px<Doc> = Px::<Doc>::new((BODY_LINE.get() + 2.0 * CELL_PAD_Y.get()).round());
/// The narrowest a resize leaves a column. The UI preview and the stored width
/// clamp to the same value.
pub const MIN_COL_WIDTH: Px<Doc> = Px::<Doc>::new(24.0);
/// The shortest a resize leaves a row.
pub const MIN_ROW_HEIGHT: Px<Doc> = Px::<Doc>::new(12.0);
/// The widest a column gets, from a local resize or from a peer. The bound
/// keeps the sum of every width finite.
pub const MAX_COL_WIDTH: Px<Doc> = Px::<Doc>::new(4096.0);
/// The tallest a row gets, from a local resize or from a peer.
pub const MAX_ROW_HEIGHT: Px<Doc> = Px::<Doc>::new(2048.0);

/// Total number of rows in a Trame grid (0-based indices `0..TOTAL_ROWS`).
pub const TOTAL_ROWS: Len<Row> = Len::<Row>::new(100_000);
/// Total number of columns in a Trame grid (0-based indices `0..TOTAL_COLS`).
pub const TOTAL_COLS: Len<Col> = Len::<Col>::new(1_000);
/// The last row of a Trame grid.
pub const LAST_ROW: Pos<Row> = Pos::<Row>::new(TOTAL_ROWS.get() - 1);
/// The last column of a Trame grid.
pub const LAST_COL: Pos<Col> = Pos::<Col>::new(TOTAL_COLS.get() - 1);
