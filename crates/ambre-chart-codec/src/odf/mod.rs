//! The chart document of OpenDocument (OpenDocument 1.3, part 3, 11).
//!
//! A chart is a document of its own inside the workbook or the deck, with a
//! copy of its values in a table named `local-table`.

/// The document, read into the model.
mod read;
pub use read::read;

/// The styles a chart document names.
mod styles;

/// The copy of the values.
mod table;

/// The document, written from the model.
mod write;
pub use write::{Written, write};

/// The styles of a written document.
mod write_styles;

/// The tests of the codec.
#[cfg(test)]
#[path = "odf_tests.rs"]
mod tests;
