//! Why the writer produced no file.

#[cfg(feature = "codec")]
use crate::opc;

/// Why the writer produced no file.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PptxError {
    /// The deck holds no slide, or the file names none.
    #[error("the deck holds no slide")]
    NoSlide,
    /// A picture named as PNG holds bytes that are no PNG file.
    #[error("a picture is no PNG file")]
    NotPng,
    /// A picture named as JPEG holds bytes that are no JPEG file.
    #[error("a picture is no JPEG file")]
    NotJpeg,
    /// The file is no presentation: its package names no presentation
    /// part, or a part it names is missing.
    #[error("the file holds no presentation")]
    NoPresentation,
    /// A part of the file is no well-formed XML.
    #[error("a part of the file does not read")]
    Unreadable,
    /// The deck, its masters flattened onto every slide, passes a bound of
    /// the reader.
    #[error("the deck is larger than the reader accepts")]
    TooLarge,
    /// The values of a chart make no workbook a deck can embed.
    #[error("the values of a chart could not be written")]
    ChartValues,
    /// An XML part could not be written, in the writer's words.
    #[error("a part could not be written: {0}")]
    Xml(String),
    /// A part name the writer builds breaks the grammar of a package.
    #[error("a part name is malformed")]
    PartName,
    /// The package layer refused, in its own words.
    #[cfg(feature = "codec")]
    #[error(transparent)]
    Package(#[from] opc::OpcError),
}
