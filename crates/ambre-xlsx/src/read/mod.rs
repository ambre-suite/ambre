//! The reader: a package's bytes into a [`Workbook`](crate::Workbook) and its [`Report`](crate::Report).
//!
//! The small parts -- the workbook, the styles, the theme, the relationships
//! -- read as a tree. The worksheets and the shared strings stream, so a large
//! sheet costs its cells and never a tree of its XML.

/// The conditional formats of a sheet.
mod conditional;
/// The frozen pane, the columns, the rows and the drawings of a sheet.
mod layout;
/// The package and its workbook part.
mod package;
/// The walk of one worksheet part.
mod sheet;
/// The shared strings part.
mod strings;
/// The data validations of a sheet.
mod validation;

pub(crate) use layout::{column_width_attr, row_height_attr, row_height_px};
pub(crate) use package::{is_kind, malformed, part, read, tree};
pub(crate) use sheet::iso_to_serial;

/// The tests of the xlsx reader.
#[cfg(test)]
mod tests;
