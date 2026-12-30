// ambre-trame/src/logic/document/mod.rs
// ============================================================================
// Trame document model layer (Logic thread side).
//
// This module owns the *stable-identity* layer between two address spaces. The
// formula engine addresses cells positionally, by grid `CellPos`. The CRDT
// keys them by our own move-invariant `Uid` pairs. A row insert is then a single
// Loro op, and a reorder never orphans a cell (`trame-rows-and-columns`).
//
// `axis` owns the line order of every sheet. It alone reads or writes the raw
// lists, and it alone builds a `SheetIndex` (`TRAME-275`).
// ============================================================================

/// The line order of every sheet, and the only reader and writer of its lists.
mod axis;
/// The column-label conversions, shared by the formula engine, the logic and the UI.
pub mod columns;
/// The keys of a comment thread and of its replies (`trame-cell-comments`).
mod comment_keys;
/// The grid sizes the Logic thread and the UI share.
pub(crate) mod dimensions;
/// The keys of the objects that float over a sheet.
mod floating_keys;
/// The `Line` trait that reads rows and columns the same way.
mod line;
/// The keys of the pivot tables of a sheet.
mod pivot_keys;
/// The container names, the style layout and the persisted schema version.
pub mod schema;
/// The schema reading belt (`SCHEMA-017`).
#[cfg(test)]
mod schema_reading;
/// The readings of the objects over the cells, for the same belt.
#[cfg(test)]
mod schema_reading_floating;
/// The frozen readings of a pivot table.
#[cfg(test)]
mod schema_reading_pivot;
/// The schema shape belt (`SCHEMA-018`).
#[cfg(test)]
pub(in crate::logic) mod schema_shape;
/// The step functions of the schema migration registry (`SCHEMA-010`).
mod schema_steps;
/// The uid of a line, the key of a cell, and the parse of both.
mod sheet_index;
/// The sheets of a workbook and the order of their tabs.
mod tabs;

#[cfg(test)]
pub(crate) use axis::generation_owner;
pub(crate) use axis::{
    Axes, AxisOrder, HiddenEdit, ListAxis, Removed, SweepLeft, Swept, UidLeft, axis_list,
    parse_register,
};
pub use axis::{
    AxisChange, AxisView, CellRank, Element, ElementId, HidingKey, Kept, LayoutChange,
    LineGeneration, Register, SheetIndex, Side, Slot, SlotEdit, slot_edits,
};
pub use line::Line;
pub use sheet_index::{CellKey, LineRead, Uid, parse_cell_key};
pub(in crate::logic) use tabs::{live_sheets, stored_sheets, tab_order};
