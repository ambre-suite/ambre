//! The workbook in the form Trame stores it: what the Office module answers
//! an import with, and what Trame hands it for an export.
//!
//! The Main instance decodes this form and nothing of the model above it.
//! The map between the model and Trame's terms runs in the converter module.
//! It maps the cell style, the text of a value, the name of a sheet and the
//! width of a column. Main links the serde code of this form alone
//! (`2-Trame/features/ambre-spec-trame-import-export.md section 3`).

/// The chart of a file as one block of cells, and back.
#[cfg(feature = "codec")]
mod block;
/// A chart as the book holds it.
mod chart;
/// The map between the book and the workbook.
#[cfg(feature = "codec")]
mod map;
/// The book and its sheets, cells and styles.
mod model;
/// The pivot tables taken off the cells that show them.
#[cfg(feature = "codec")]
mod pivot;

pub use chart::{BlockEnd, BookBody, BookChart, BookObject, BookSeries, ChartBlock, SeriesAlong};
#[cfg(feature = "codec")]
pub use map::{book_of, workbook_of};
pub use model::{
    Book, BookCell, BookContent, BookPivot, BookSheet, QUOTE_PREFIX, StyleBytes, TrameCellStyle,
    TrameFormat, TrameStyle,
};
