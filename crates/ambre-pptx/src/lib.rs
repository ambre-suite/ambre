//! The PowerPoint codec: a deck model, and a writer and a reader of it. The
//! writer turns a deck into a `.pptx` file
//! (`3-Toile/features/ambre-spec-toile-pptx-export.md`). The reader turns a
//! file back into a deck (`3-Toile/features/ambre-spec-toile-pptx-import.md`).
//! The OpenDocument reader turns an `.odp` file into the same deck, with the
//! same report.
//!
//! The crate has two halves, and each build takes the ones it needs:
//!
//! | Half | Built in | What it holds |
//! | :--- | :--- | :--- |
//! | The model, [`model`] and [`report`] | every build | the slides, their items and their notes, in points, and what a reader lost |
//! | The codec, `codec` feature | the converter module and the host | the package layer [`opc`], the writer [`write`] and the reader [`read`] |
//!
//! An application maps its document onto the model, and reports what the
//! model could not hold. The writer is a pure function: bytes out, no state,
//! no clock, no network. The same deck gives the same bytes.

/// The deck the writer reads and the readers build.
pub mod model;
/// What a reader approximated and dropped.
pub mod report;

/// The package layer the three OOXML codecs share.
#[cfg(feature = "codec")]
pub use ambre_opc as opc;
/// The writer of a deck into a PresentationML package.
#[cfg(feature = "codec")]
mod pml;
/// The readers of a PowerPoint file and an OpenDocument presentation.
#[cfg(feature = "codec")]
mod read;
/// The XML writer of the parts.
#[cfg(feature = "codec")]
mod xml;

/// Why the writer produced no file.
mod error;

pub use error::PptxError;
#[cfg(feature = "codec")]
pub use pml::write;
#[cfg(feature = "codec")]
pub use read::{read, read_odp};

/// The writer's output read back, part by part, for the tests.
#[cfg(test)]
#[cfg(feature = "codec")]
mod read_back;
/// The tests of the writer and its package.
#[cfg(test)]
#[cfg(feature = "codec")]
mod tests;
