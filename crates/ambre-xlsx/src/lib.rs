//! The spreadsheet codecs: an Excel workbook or an OpenDocument
//! spreadsheet read into a plain [`Workbook`] and written back
//! (`2-Trame/features/ambre-spec-trame-import-export.md`).
//!
//! The crate holds pure functions over bytes. It links no browser binding and
//! no thread protocol, so the converter module and the host tests call the
//! same two entries: [`read`] and [`write`](fn@write). Each one answers what it did as
//! a [`Report`] in the words of the interop vocabulary.
//!
//! The model speaks Trame's style vocabulary, and the reader brings the file
//! to it. The reader approximates or drops each construct the model cannot
//! hold, and counts it. The formula keeps both dialects, as `formula` states.

/// The book: the workbook as Trame stores it, and its map.
pub mod book;
/// The cell references and ranges of a sheet.
pub mod cellref;
/// The formula dialects and the translation between them.
pub mod formula;
/// The workbook the readers build and the writers walk.
pub mod model;
/// The package layer the office codecs share: the OOXML package, and the
/// OpenDocument package in its `odf` module.
#[cfg(feature = "codec")]
pub use ambre_opc as opc;
/// What the report says of a chart read or written.
#[cfg(feature = "codec")]
mod chart_report;
/// The conditional formats of a sheet.
pub mod conditional;
/// The drawing part of a sheet, read and written.
#[cfg(feature = "codec")]
mod drawing;
/// The objects that float over the cells of a sheet.
pub mod floating;
/// The OpenDocument spreadsheet codec.
#[cfg(feature = "codec")]
mod ods;

/// The notes of a sheet: its comments part and its VML drawing.
#[cfg(feature = "codec")]
mod notes;
/// The pictures of a workbook: their files, each held once.
pub mod picture;
/// The pivot tables of a workbook, in both formats.
pub mod pivot;
/// The reader of an xlsx package.
#[cfg(feature = "codec")]
mod read;
/// The report each entry hands back beside its result.
pub mod report;
/// The data rules of a sheet: its data validations.
pub mod rules;
/// The styles part of an xlsx package.
#[cfg(feature = "codec")]
mod styles;
/// The writer of an xlsx package.
#[cfg(feature = "codec")]
mod write;
/// The writer of the conditional formats.
#[cfg(feature = "codec")]
mod write_conditional;
/// The XML reader and writer of the parts.
#[cfg(feature = "codec")]
mod xml;

/// The bounds a read holds a workbook to.
mod bounds;
/// The four entries over bytes.
#[cfg(feature = "codec")]
mod codec;
/// Why a read or a write produced nothing.
#[cfg(feature = "codec")]
mod error;

pub use bounds::{MAX_CELLS, MAX_SHEETS, MAX_TEXT_BYTES, WorkbookSheets};
#[cfg(feature = "codec")]
pub use codec::{Exported, Imported, read, read_ods, write, write_ods};
#[cfg(feature = "codec")]
pub use error::XlsxError;
pub use model::Workbook;
pub use report::Report;
