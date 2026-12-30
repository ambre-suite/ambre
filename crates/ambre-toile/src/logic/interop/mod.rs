//! Toile interop -- import / export converters (`toile-import-export`, Phase 0).
//!
//! Pure, host-testable converters between foreign formats and the Toile element
//! model. Phase 0 covers **SVG import/export** (primitives + paths + text) and
//! **raster import** (PNG/JPG). It also covers the **safety limits** that make a
//! foreign file untrusted-input-safe, and the **media placeholder state machine**.
//! Everything here runs on the Logic thread and never emits plaintext to the
//! server. An import is turned into a batch of [`ToileCommand`]s the dispatcher
//! applies in one undo group (Phase 1 wiring). Media plaintext is handed up for
//! the Sync thread to encrypt: interop never hashes or encrypts.
//!
//! [`ToileCommand`]: crate::message::ToileCommand

/// What one import produces: commands, media and a report.
mod batch;
/// The import of a Figma or Miro board export.
mod board_import;
/// A chart of the board as an office file holds it, both ways.
mod chart_file;
/// The import of a PowerPoint deck.
mod deck_import;
/// The native `.ambre` container, lossless and apart from the converters.
pub mod docfile;
/// The view model of one element on the SVG export path.
mod export_element;
/// The safety limits that make a foreign file safe to read.
pub mod limits;
/// The media placeholder state machine and the media cache.
pub mod media;
/// The PDF export of a deck.
#[cfg(feature = "pdf")]
mod pdf_export;
/// The PNG files the board writes itself: a thumbnail and a WebP picture.
mod picture_png;
/// The PNG export of the board or of one frame.
#[cfg(feature = "pdf")]
mod png_export;
/// The PowerPoint export of a deck.
mod pptx_export;
/// The import of a PNG or JPEG picture.
mod raster;
/// The showcase page of the board.
mod showcase;
/// The drawing of a chart as SVG shapes.
mod svg_chart;
/// The SVG export of a list of elements.
mod svg_export;
/// The import of an SVG drawing.
mod svg_import;

/// The unit tests of the converters.
#[cfg(test)]
mod tests;

pub use batch::{
    ImportBatch, ImportConnector, ImportElement, ImportError, ImportFrame, ImportFrameRank,
    ImportGroup, ImportGroupRank, ImportRef, ImportReport, MediaBlob, place_batch_at,
};
pub use board_import::import_board;
pub use chart_file::ChartOnFile;
pub use deck_import::import_deck;
pub use export_element::ExportElement;
pub use limits::{CoordBound, ImportDepth, Limits};
pub use media::{
    CachedBlobs, ContentHash, MediaCache, MediaCacheCapacity, MediaState, RequestOutcome,
    SHARP_EDGE, SHARP_SLOTS,
};
#[cfg(feature = "pdf")]
pub(crate) use pdf_export::DeckPages;
#[cfg(all(test, feature = "pdf"))]
pub(crate) use pdf_export::paint_page;
#[cfg(feature = "pdf")]
pub use pdf_export::{
    DeckRecording, DeckStage, EXPORT_BYTES_CAP, PageSize, PdfExportError, PdfPage, PdfPagePlan,
    Thumbnails, export_pdf, record_pdf, stored_picture, write_pdf,
};
#[cfg(feature = "pdf")]
pub use png_export::{PNG_ZOOM, PngExportError, PngPage, PngRequest};
#[cfg(feature = "pdf")]
pub(crate) use png_export::{board_region, png_page};
pub use pptx_export::{PptxConnector, PptxElement, PptxExport, PptxSlideSource, export_pptx};
pub(crate) use raster::{
    clean_thumbnail, decode_request, decode_thumbnail, pasted_picture, stored_header,
};
pub use raster::{picture_blob, png_of, raster_batch};
pub use showcase::showcase_page;
pub use svg_chart::ChartDrawing;
pub use svg_export::{SvgExport, export_svg};
pub use svg_import::import_svg;
