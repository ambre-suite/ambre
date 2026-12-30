// ambre-trame/src/logic.rs
// ============================================================================
// Trame (spreadsheet) per-document model -- Logic thread side.
//
// `TrameState` owns everything the Logic thread needs for one open Trame
// document: CRDT, formula engine, formatting. The Logic dispatcher
// (`ambre-logic`) holds it inside `DocState::Trame` and calls the handlers
// below with **typed** `TrameCommand`s, getting back typed `TrameEvent`s.
// No trait object, no postcard, no `Vec<u8>` on this path.
//
// The shared IPC types (TrameCommand, TrameEvent, DisplayCell) live in
// `ambre-bus`; the grid dimensions shared with the UI live in the crate root
// (`crate::TOTAL_ROWS` / `crate::TOTAL_COLS`).
// ============================================================================

use crate::logic::hash::{HashMap, HashSet};
use ambre_core::Validated;
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Pos;
use ambre_core::{Bounded, Doc, Px};

use loro::{ExportMode, LoroDoc, LoroValue};

use crate::logic::document::{Line, SheetIndex, Uid, parse_cell_key};
use crate::logic::formula::parser::{parse_formula, resolve_refs};
use crate::logic::formula::text::{DisplayForm, SourceForm, StoredForm};
use crate::logic::formula::types::CellValue;
use crate::logic::formula::types::Expr;
use crate::logic::formula::{AxisId, CellId, EngineSheet, NameTarget, render};
use crate::message::{
    BorderPreset, CellFormat, CellStyle, CellValueKind, ClipboardCell, ClipboardPayload, Decimals,
    FilterKind, FilterOp, Merge, RowFilter, SheetName, SheetNameKey, SheetTab, SortKey, StylePatch,
    TabStrip,
};
pub(crate) use crate::message::{HeaderRow, SortOrder};
use crate::{DefinedName, DisplayCell, TrameCommand, TrameEvent};
use ambre_bus::{CellPos, CellRect, Col, MergeSpan, Row};
use ambre_core::{Slant, Weight};
pub use find::{CaseMatch, FindOptions, MatchExtent, SearchScope, SheetScope};

/// The height a row nobody sized takes from its text.
mod auto_height;
/// The write of a cell's text, one or a batch.
mod cell_writes;
/// The cell read, the materialization and the stable-id index.
mod cells;
/// The copy and the paste of a range (`trame-clipboard`).
mod clipboard;
/// The command dispatch and the undo and redo history.
mod commands;
/// The comment threads of a sheet (`trame-cell-comments`).
mod comments;
/// The conditional formats: the store, and the override a window draws.
mod cond_formats;
/// The scales, the bars and the rankings: one pass over a range.
mod cond_spread;
/// Where the content of a row or of a sheet ends.
mod content_end;
/// The cut and its paste, which move a block with its references.
mod cut;
/// What the panel lists of the data rules, and the values of a list.
mod data_rules;
/// The `.ambre` native container, Trame side (`ambre-spec-docfile.md`).
pub mod docfile;
/// The CRDT document: its layout, schema, stable line identities and the reads derived from them.
pub mod document;
/// The workbook as a copy of it carries it.
mod duplicate;
/// The cell of the open edit session, held by identity.
mod edit_anchor;
/// The fill handle: series and copies over a range (`trame-autofill`).
mod fill;
/// The filter views: saved in the workbook, and opened for one user alone.
mod filter_views;
/// The shared filter: apply, clear and recompute.
mod filters;
/// The find and the replace over the workbook (`trame-find-replace`).
mod find;
/// Trame's half of the fixture loader surface (`ambre-spec-fixtures.md`).
#[cfg(feature = "fixtures")]
pub mod fixtures;
/// The charts and the pictures that float over the cells.
pub(crate) mod floating;
/// The range that follows its cells.
mod following;
/// The walk that carries the rules of the sheets across an edit of the lines.
mod following_rules;
/// The formula stack: parser, compiler, dependency graph, VM and built-in functions.
pub mod formula;
/// The resolution context the formula engine reads.
mod formula_ctx;
/// The frozen pane a sheet stores.
mod frozen;
/// What the page sends for each edit a test, a bench or a fixture makes.
#[cfg(any(test, feature = "testing"))]
pub mod gestures;
/// The hash tables of the crate, under a key drawn once per process (`TRAME-292`).
pub mod hash;
/// The free helpers the `impl` slices share.
mod helpers;
/// Trame's side of the one undo history (`TRAME-288`).
mod history;
/// The CSV import and export.
mod interop;
/// The cells of each line, kept by a subscription to the document.
mod line_cells;
/// The link a cell stores, apart from its text.
mod links;
/// The locale of the workbook and the reader's half.
mod locale;
/// The merge, the unmerge and the merge rebuild.
mod merges;
/// The column widths and the row heights.
mod metrics;
/// The defined names as the panel lists them, and the way to their cells.
mod name_list;
/// The engine reseed and the named ranges.
mod named;
/// The date, time and custom number formats.
mod number_format;
/// The typed result of a command, for the UI and the Sync worker.
mod outcome;
/// The style merge of a patch, and the render of a number per its format.
pub(crate) mod packing;
/// The page setup a sheet stores.
mod page_setup;
/// The pivot tables of a sheet: a source summed by category.
mod pivot;
/// The presence sample of the active cell, outbound and inbound.
mod presence;
/// The PDF export of a sheet.
mod print;
/// The charts of a printed sheet.
mod print_objects;
/// What a protection refuses.
mod protection_gate;
/// The protections of a sheet.
mod protections;
/// The remote apply, carried by what the import changed (`TRAME-282`).
mod remote;
/// The rename of a defined name, with the formulas that use it.
mod rename_name;
/// What a cell write or a remote batch asks the view to repaint.
mod repaint;
/// The workbook scaffolding every peer writes on open.
mod scaffold;
/// The sheet lifecycle: create, rename, reorder, delete and activate.
mod sheets;
/// The lines the view shows, while a peer's change is on its way to it.
mod shown_lines;
/// The sort of a range or a sheet.
mod sort;
/// The per-document state the Logic thread drives.
mod state;
/// The row and column insert and delete, and the structural reseed.
mod structural;
/// The cell formatting.
mod styles;
/// The removal for good of the lines an ended session hid (`TRAME-305`).
mod sweep;
/// The delta flush, the remote apply and the snapshot import and export.
mod sync;
/// The test double of the Sync thread, which relays CRDT deltas between peers.
#[cfg(test)]
pub mod test_support;
/// The duplicate rows and the split of a text.
mod tidy;
/// A number pattern tried on the active cell.
mod try_pattern;
/// Why a write found no line to land on.
mod unwritten;
/// The data validations: the store, and the warning on a remote write.
mod validation_form;
/// The gate every local write path takes against the data validations.
mod validation_gate;
/// The data validations of a sheet, and the warning on a remote write.
mod validations;
/// The versions a workbook keeps: how one opens, and how one comes back.
mod versions;
/// The cells a window shows.
mod window;
/// The Excel import.
mod xlsx;
/// What a cell of an Excel file becomes, and back.
mod xlsx_cells;
/// The conditional formats across the Excel import and export.
mod xlsx_conditions;
/// The Excel export.
mod xlsx_export;
/// The data validations across the Excel import and export.
mod xlsx_rules;

/// The round trips of the Excel import and export.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod xlsx_tests;

/// The unit tests of the command handlers, in groups.
#[cfg(test)]
mod tests;

// Host-only: built on `proptest`, which is a host-target dev-dependency (its
// `wait-timeout` transitive dep does not compile on wasm32). The wasm tier runs
// the chrome UI tests instead (`tests/chrome_ui.rs`).
/// The convergence properties of two peers.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod convergence_tests;

// Host-only, on `proptest` like the convergence tests.
/// A recorded line delete against the undo manager (`TRAME-286`).
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod history_tests;

// Host-only, on `proptest` like the structural tests.
/// A local write that adds lines against a full reseed (`TRAME-289`).
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod growth_tests;

// Host-only, on `proptest` like the convergence tests.
/// The incremental structural path against a full rebuild (`TRAME-280`).
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod structural_tests;

// Host-only, beside the structural tests whose program it reuses.
/// The formulas a line delete parks for its undo (`TRAME-300`).
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod parked_tests;

// Host-only, on `proptest` like the structural tests.
/// A formula under a line another peer removed (`TRAME-382`).
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod unplaced_tests;

/// A local write, read by its author as a reopen reads it (`TRAME-383`).
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod write_tests;

// Host-only, on `proptest` like the structural tests.
/// The carried remote apply against a full rebuild (`TRAME-282`).
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod remote_tests;
/// The unit tests of the rename of a defined name.
#[cfg(test)]
mod rename_name_tests;

// Host-only, on `proptest` like the structural tests.
/// Three peers that move blocks, and the undo of each move.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "cut/convergence_tests.rs"]
mod cut_convergence_tests;

#[cfg(test)]
pub(super) use document::schema::SCHEMA_VERSION;
pub(super) use document::schema::{
    Axis, COL_WIDTH, FieldValues, Fields, FilterKey, FilterRecord, FilterViewRecord,
    MATERIALIZE_COLS, MATERIALIZE_ROWS, MAX_COL_WIDTH, MAX_ROW_HEIGHT, MIN_COL_WIDTH,
    MIN_ROW_HEIGHT, ROW_HEIGHT, Root, SheetContainer, SheetLine, SheetRoot, default_sheet,
};
use formula_ctx::TrameCtx;
#[cfg(test)]
pub(super) use helpers::condition_pass;
pub(super) use helpers::{
    clear_loro_map, compare_cases, compare_cell_values, expr_to_name_target, filter_pass,
};
pub use outcome::TrameOutcome;
#[cfg(test)]
pub(super) use packing::col_to_alpha;
pub(super) use packing::{apply_patch_to_style, promote_general, shown_text};
pub use print::PrintPace;
use scaffold::{scaffold_identity, write_scaffold};
pub use state::TrameState;
use state::{TrackedSelection, WriteRefusal};
use unwritten::Unmaterialized;
