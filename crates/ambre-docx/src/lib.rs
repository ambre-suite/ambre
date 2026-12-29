//! The Word codec (`ambre-spec-prose-import-export.md section 3`).
//!
//! Two pure functions over a model of the format. [`read`] turns the bytes
//! of a `.docx` package into a [`WordDocument`] and a report of what it
//! approximated or dropped. [`write`](fn@write) turns a [`WordDocument`] back into
//! bytes. Neither reads a clock, a file or the network, and neither knows an
//! application: the mapping to Prose's form lives with Prose.
//!
//! The package layer is `ambre-opc`, which the spreadsheet and presentation
//! codecs share, re-exported as [`opc`]. The relationship types Word follows
//! are [`rel`].
//!
//! The `codec` feature carries the reader, the writer and their ZIP and XML
//! dependencies. Without it the crate is the model alone.

/// The constructs a reader names in its report.
pub mod construct;
/// The drop cap of a paragraph, its letter and the paragraphs Word holds it in.
pub mod drop_cap;
/// The text beside a floating picture.
pub mod floating;
/// The marker and the step of a list level, which the model re-exports.
mod marker;
/// The document the reader builds and the writer walks.
pub mod model;
#[cfg(feature = "codec")]
pub use ambre_opc as opc;
/// The reader of a package into the model.
#[cfg(feature = "codec")]
mod read;
/// The relationship types Word follows.
#[cfg(feature = "codec")]
pub mod rel;
/// The report a reading hands back beside its document.
pub mod report;
/// The dates of comments and tracked changes.
pub mod time;
/// The writer of the model into a package.
#[cfg(feature = "codec")]
mod write;
/// The parser and the writer of the XML of each part.
#[cfg(feature = "codec")]
mod xml;

/// How far a header or a footer reaches into the page.
pub mod bands;
/// Why a package produced no document.
mod error;
/// The ids of a document numbered again.
mod renumber;
/// The sections past the first, and how each numbers its pages.
pub mod section;
/// The document without the styles of its file.
mod unstyle;
/// The ids that pair comments, notes, tracked changes and lists, which the model re-exports.
mod word_id;
/// The named styles of `styles.xml`, which the model re-exports.
mod word_style;
/// The tables of a document, which the model re-exports.
mod word_table;

pub use construct::WordConstruct;
pub use error::DocxError;
pub use model::WordDocument;
#[cfg(feature = "codec")]
pub use read::{Decoded, read};
pub use report::{Outcome, WordReport};
#[cfg(feature = "codec")]
pub use write::write;
#[cfg(feature = "codec")]
pub use xml::XmlError;
