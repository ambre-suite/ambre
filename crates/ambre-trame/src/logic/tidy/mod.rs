//! The two tools that put a range in order (`trame-tidy`).
//!
//! A tool stays open while its section shows. The state keeps what it was
//! asked, works its answer out again when a cell changes, and tells the view.
//! A press names the answer the user saw, and writes that one only.

/// The rows that repeat another one, and their removal.
mod duplicates;
/// The open tool: its range, its last answer, and the press.
mod live;
/// The split of the texts of a column.
mod split;

pub(super) use live::OpenTool;
