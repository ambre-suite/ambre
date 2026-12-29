//! The pivot tables of a sheet: a table that sums a source by category.
//!
//! The document holds the settings of a pivot table and no figure of it. Each
//! device works out the figures from its own cells. So everything here depends
//! on the source and the settings alone. The language of the reader, the clock
//! and the order of the edits change nothing.

/// Which cells of a source make one group, and the order of the groups.
mod label;
/// The walk over the source, a few rows at a time.
mod pass;
/// What a pivot table is asked for.
mod settings;
/// The table a pass gives, read cell by cell.
mod table;
/// The figures of one cell of the table.
mod total;
