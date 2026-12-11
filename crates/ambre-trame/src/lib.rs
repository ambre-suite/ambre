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

/// The column-label conversions, shared by the formula engine, the logic and the UI.
pub mod columns;
/// The grid sizes the Logic thread and the UI share.
mod dimensions;
/// The formula stack: parser, compiler, dependency graph, VM and built-in functions.
pub mod formula;
/// The hash tables of the crate, under a key drawn once per process (`TRAME-292`).
pub mod hash;
/// The per-document model the Logic thread drives, and its command handlers.
pub mod logic;
/// The typed messages between the UI and the Logic thread, and their value types.
pub mod message;
/// The stable identity of rows, columns and cells, and the line order of a sheet.
pub mod model;
/// The grid drawing on any `DrawSurface`, shared by the screen and the PDF export.
pub mod render;
/// The UI-thread half: grid state, renderer, view and command registry.
pub mod ui;

/// The chrome of Trame on the `ambre-chrome` toolkit, built for the browser alone.
#[cfg(target_arch = "wasm32")]
pub mod chrome;

/// The test double of the Sync thread, which relays CRDT deltas between peers.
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
pub use dimensions::{
    BODY_LINE, CELL_PAD_Y, COL_WIDTH, HEADER_DIGIT, LAST_COL, LAST_ROW, MAX_COL_WIDTH,
    MAX_ROW_HEIGHT, MIN_COL_WIDTH, MIN_ROW_HEIGHT, ROW_HEIGHT, TOTAL_COLS, TOTAL_ROWS,
};
pub use logic::docfile::{export_ambre_plaintext, import_ambre_plaintext};
pub use logic::{
    CaseMatch, FindOptions, MatchExtent, PrintPace, SearchScope, SheetScope, TrameOutcome,
    TrameState,
};
