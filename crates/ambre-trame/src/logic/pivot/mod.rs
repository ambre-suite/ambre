//! The pivot tables of a sheet: a table that sums a source by category.
//!
//! The document holds the settings of a pivot table and no figure of it. Each
//! device works out the figures from its own cells. So everything here depends
//! on the source and the settings alone. The language of the reader, the clock
//! and the order of the edits change nothing.

/// The corner and the source across an edit of the lines and a move.
mod carry;
/// What a user does to a table.
mod commands;
/// The tables of two peers under any program of edits.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod convergence_tests;
/// The cells of a table as a file holds them.
mod files;
/// What a cell of a table refuses.
mod gate;
/// Which cells of a source make one group, and the order of the groups.
mod label;
/// The tables of a workbook file, into the document.
mod landing;
/// The tables of the workbook, kept true between two commands.
mod live;
/// The walk over the source, a few rows at a time.
mod pass;
/// Which tables read which, and the order to work them out.
mod reach;
/// The table as the document holds it, and its read.
mod record;
/// What a pivot table is asked for.
mod settings;
/// The tables of a workbook, each kept true to its source.
mod settle;
/// The cells a table reads, and where they end.
mod source;
/// What a formula reads in a cell of a table.
mod spoken;
/// The table a pass gives, read cell by cell.
mod table;
/// The figures of one cell of the table.
mod total;
/// What the panel shows of the tables.
mod views;
/// What a person reads in a cell of a table.
mod words;
/// The writes of a table, uncommitted.
mod write;

pub(in crate::logic) use label::filter_key;
pub(in crate::logic) use landing::ImportedPivot;
/// The orders and the table the tests of the other modules read.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
pub(in crate::logic) use live::tests::{by_region, orders};
pub(in crate::logic) use live::{After, LivePivots};
#[cfg(test)]
pub(in crate::logic) use record::{Corner, FieldRecord, ValueRecord};
pub(in crate::logic) use words::Face;
