//! The converter modules: every file format Ambre reads or writes, one wasm
//! instance per format family. The Logic thread loads a family's module on
//! the first conversion of that family (`ambre-spec-architecture.md section
//! 2`, the converter modules).
//!
//! The crate has three halves, and each build takes the ones it needs:
//!
//! | Half | Built in | What it holds |
//! | :--- | :--- | :--- |
//! | The request types, [`Conversion`] and [`Converted`], and the trees in [`markup`], [`images`] and [`boards`] | every build | the one interface: bytes in, records, trees or bytes out |
//! | The engine, one feature per family | one family in its module build, every family on the host | the third-party readers and writers of that family |
//! | The loader, [`Converter`] | every build | a module instantiated on wasm, the engine called in place on the host |
//!
//! Beside them, [`picture`] holds the rules of a picture a document stores.
//!
//! A module parses, and the application maps. A reader in a module answers a
//! format-level tree, never an application's model. So a module links no
//! application crate, and holds no CRDT and no document. The application maps
//! the tree onto its model in the Main instance.
//!
//! A request and its answer cross as postcard bytes, on the host as in the
//! browser. The host tier therefore runs the same encoding the browser does.
//! A module imports no capability. The loader answers every import with a
//! trap, so a converter never reaches a key, the relay or the page
//! (`ARCH-079`).

/// The board a Figma or a Miro export reads into.
pub mod boards;
/// The drawing an SVG file reads into.
pub mod images;
/// The JPEG decode and its header read.
pub mod jpeg;
/// The Markdown events and the HTML tree a markup read answers.
pub mod markup;
/// The pictures a document stores: bounds, metadata and cache.
pub mod picture;
/// The PNG and GIF decodes and their header reads.
pub mod raster;
/// The flat records a CSV read keeps.
pub mod records;
/// The requests and answers of the spelling modules.
pub mod spelling;

/// The converters, one feature per family.
#[cfg(feature = "engine")]
pub mod engine;

/// The exports of a module build.
#[cfg(all(target_arch = "wasm32", feature = "engine"))]
mod exports;

/// The one way the Logic thread runs a conversion.
mod loader;

/// What a module answers.
mod answer;
/// The bytes a workbook and a deck cross as.
mod bytes;
/// The CSV delimiter and the CSV size bound.
mod delimiter;
/// Why a conversion produced nothing.
mod error;
/// The files of one import and their work.
mod jobs;
/// The one picture of a pasted page.
mod pasted;
/// The conversion a module is asked.
mod request;
/// The postcard bytes of a request and its answer.
mod wire;

pub use answer::{Answer, Converted};
pub use bytes::{
    DeckBytes, WorkbookBytes, decode_deck, decode_imported_deck, decode_workbook, encode_deck,
    encode_workbook, is_webp,
};
pub use delimiter::{CSV_MAX_SIZE, CsvDelimiter, DelimiterByte};
pub use error::{ConvertError, JobFailure};
pub use jobs::{FileJob, FileJobs, FileWork, UnreadableRecords};
pub use loader::Converter;
pub use pasted::{PastedPicture, first_picture};
pub use records::{CsvCut, CsvRecords, CsvRoom, FirstRecord};
pub use request::{Conversion, FILE_MAX_SIZE, RASTER_EDGE};
pub use wire::{EncodedAnswer, EncodedRequest, decode_answer, encode_request};

/// The tests of the request types and their encoding.
#[cfg(test)]
mod tests;
