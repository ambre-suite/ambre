//! The PDF back end: a `DrawSurface` that writes a krilla page, and the writer
//! of a whole document. The surface runs on the Logic thread at export time.

/// The writer of a whole PDF document from its pages.
mod document;
/// The `DrawSurface` that translates each primitive to its krilla call.
mod surface;

pub use document::{PdfWriteError, write_document};
pub use surface::KrillaSurface;

/// The headless tests of the surface: draw, serialize, check the PDF.
#[cfg(test)]
mod tests;
