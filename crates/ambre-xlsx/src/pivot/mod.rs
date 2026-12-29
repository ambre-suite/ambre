//! The pivot tables of a workbook, in its two file formats
//! (`2-Trame/features/ambre-spec-trame-pivot-tables.md`, section 3).
//!
//! A file holds a table up to three times. Its figures stand in the cells, for
//! every reader. The table of the format lives on in Excel or LibreOffice, when
//! that program lays it out as Ambre does. A part of Ambre holds the settings
//! as they are, and an import reads it before the two others.

/// The rows and the labels a written table names.
#[cfg(feature = "codec")]
mod groups;
/// The tables of a file, on their sheets.
#[cfg(feature = "codec")]
mod land;
/// A pivot table as a file holds it.
mod model;
/// The part of Ambre.
#[cfg(feature = "codec")]
mod own;
/// The reader of the Excel form.
#[cfg(feature = "codec")]
mod read;
/// The writer of the Excel form.
#[cfg(feature = "codec")]
mod write;

#[cfg(feature = "codec")]
pub(crate) use groups::{Groups, Kept, Labels};
#[cfg(feature = "codec")]
pub(crate) use land::take_own;
pub use model::{
    Added, FileFigure, FilePivot, FileSource, Grown, LabelOrder, OwnStyle, PivotCol, PivotField,
    PivotLabel, PivotOrigin, PivotPart, PivotTotals, PivotValue, Shares,
};
#[cfg(feature = "codec")]
pub(crate) use own::{OWN_KIND, OWN_PART, OWN_REL, OWN_TYPE, own_part};
#[cfg(feature = "codec")]
pub(crate) use read::read_table;
#[cfg(feature = "codec")]
pub(crate) use write::{PivotParts, write_tables};

/// The tests of the tables of a file.
#[cfg(all(test, feature = "codec"))]
pub(crate) mod tests;
