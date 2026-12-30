// ambre-trame/src/logic/tests.rs
// Unit tests for `TrameState` (moved verbatim out of logic.rs).

use super::{TrameOutcome, TrameState, col_to_alpha, default_sheet};
use crate::logic::document::Uid;
use crate::message::TrameConstruct;
use crate::message::{FilterKind, FilterOp};
use crate::{CellPos, Col, Row};
use crate::{HeaderRow, SortKey, SortOrder, TrameCommand, TrameEvent};
use ambre_bus::interop::{Direction, InteropAnswer, InteropError, InteropFailure, Outcome};
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Pos;

use crate::logic::test_support::{at, span};

// The suite is split into groups. The shared helpers and imports reach each
// group through `use super::*`.
/// The styles, the snapshot round trip, the formulas and the named ranges.
mod group1;
/// The fill, the paste and the replace held by what they refuse.
mod group10;
/// The merges, lines, sizes and sheets held by what they leave alone.
mod group11;
/// The function library, the named ranges and the CSV import.
mod group12;
/// The sort, the shared filter, the cell styles and the number formats.
mod group13;
/// The line a write adds: its derived uid and its generation record.
mod group14;
/// The workbook locale and the reader's convention.
mod group15;
/// The block delete under one register, and the sweep after its session.
mod group16;
/// The grouping of a number's whole part, and the decimal steps in General.
mod group17;
/// The data tools: totals of shown rows, validations, conditional formats.
mod group18;
/// The validation gate on every write path, the date and list-range rules.
mod group19;
/// The undo history and the structural edits it records.
mod group2;
/// The size a user types for the lines of the selection.
mod group20;
/// The filter views a user opens, saves and leaves.
mod group21;
/// The data rules of the selection, and the values of a list cell.
mod group22;
/// The saved filter views of the workbook, across members.
mod group23;
/// The validation form of the panel, and the undo of a rule change.
mod group24;
/// The absolute references: what a copy, a fill and an edit do to an anchor.
mod group25;
/// The date series of a fill.
mod group26;
/// What a cell too narrow for its value shows, and what a copy of it gives.
mod group27;
/// One rounding for the display, the functions and the exports.
mod group28;
/// What a typed, a filled, a pasted and an imported text store.
mod group29;
/// The merges, and two peers through the Sync test double.
mod group3;
/// The duplicate rows, and the split of a text.
mod group30;
/// The sort of a range or a sheet, by one key or several.
mod group4;
/// The shared filter: apply, clear, recompute and converge.
mod group5;
/// The fill over merges, and the find and the replace.
mod group6;
/// The CSV export and the deltas a remote batch replays.
mod group7;
/// The references stored by identity, through each structural edit.
mod group8;
/// The edit sessions held by identity across a peer's edit.
mod group9;

/// The helpers every group shares.
mod support;

use support::{
    bold_patch, export_bytes, find_query, find_result, import_report, import_result, is_filtered,
    read_cell, read_col, read_display, read_raw, rect_tuple, replaced_count, second_sheet_id,
    seed_col_a, seed_find, viewport_metrics,
};
