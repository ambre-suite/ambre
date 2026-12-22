//! The OpenDocument text codec (`ambre-spec-prose-import-export.md
//! section 3`).
//!
//! Two pure functions over the Word model of `ambre-docx`. [`read`](fn@read) turns
//! the bytes of an `.odt` package into a [`WordDocument`] and a report. The
//! report names what the reader approximated or dropped, in the words of the
//! Word reader. [`write`](fn@write) turns a [`WordDocument`] back into bytes. Neither
//! reads a clock, a file or the network, and neither knows an application.
//!
//! The model is Word's on purpose. An OpenDocument text and its Word twin
//! meet one mapping onto Prose's form and one report. So the second format
//! cannot drift from the first.
//!
//! The `codec` feature carries the reader, the writer and their ZIP and XML
//! dependencies. Without it the crate is its error alone.

/// The reader of the parts into the Word model.
#[cfg(feature = "codec")]
pub mod read;
/// The writer of the Word model into the parts.
#[cfg(feature = "codec")]
pub mod write;
/// The XML tree of one part, and its writer.
#[cfg(feature = "codec")]
pub mod xml;

/// Why a package produced no document.
mod error;
/// The reader and the writer over the bytes of a package.
#[cfg(feature = "codec")]
mod package;

#[cfg(feature = "codec")]
pub use ambre_docx::model::WordDocument;
pub use error::OdtError;
#[cfg(feature = "codec")]
pub use package::{Decoded, Encoded, read, write, write_reported};
