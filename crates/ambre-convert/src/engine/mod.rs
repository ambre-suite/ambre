//! The converters themselves, one Cargo feature per family. A module build
//! turns one family on, the host turns every family on, and the Main
//! instance none (`ARCH-078`).
//!
//! [`run`] is the one entry. It reads a [`Conversion`](crate::Conversion) from postcard bytes and
//! writes an [`Answer`](crate::Answer) back. The modules and the host thus share one path
//! from the bytes in to the bytes out. A conversion of a family this build
//! does not carry answers a refusal that names the family.

/// The one entry: a conversion decoded, run and answered.
mod dispatch;

/// The Figma and Miro readers.
#[cfg(feature = "boards")]
mod board;
/// The reader of an HTML document into its tree.
#[cfg(feature = "markup")]
mod html;
/// The arena the HTML parser builds its tree in.
#[cfg(feature = "markup")]
mod html_sink;
/// The JSON reader the board readers walk.
#[cfg(feature = "boards")]
mod json;
/// The reader of a Markdown text into its events.
#[cfg(feature = "markup")]
mod markdown;
/// The picture decoders and the pixel work they share.
#[cfg(any(feature = "images", feature = "office"))]
mod picture;
/// The rasterizer and PNG encoder of a recorded page.
#[cfg(feature = "pdf")]
mod png;
/// Prose's mappings of Markdown and HTML.
#[cfg(feature = "markup")]
mod prose;
/// The map from a codec error to its refusal.
#[cfg(any(feature = "office", feature = "pdf", feature = "images"))]
mod refusal;
/// The spell checker over an embedded dictionary.
#[cfg(any(feature = "spell_en", feature = "spell_fr"))]
mod spell;
/// The reader of an SVG file into its drawing.
#[cfg(feature = "images")]
mod svg;
/// The reader of an earlier version of a document.
#[cfg(feature = "versions")]
mod version;
/// The WebP decoder.
#[cfg(feature = "images")]
mod webp;

/// The tests of the dispatch across the tables and PDF families.
#[cfg(all(test, feature = "tables", feature = "pdf"))]
mod tests;

/// The tests of the dispatch of the office family.
#[cfg(all(test, feature = "office"))]
mod office_tests;

pub use dispatch::{convert, run};
