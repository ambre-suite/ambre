//! Why a package does not open or does not write.

use ambre_core::{Count, Octets};

use crate::MAX_PARTS;

/// Why a package does not open, or does not write. No variant quotes a part
/// name: a name is the user's content (`INTEROP-004`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OpcError {
    /// The bytes are an OLE compound file: a legacy binary document, or an
    /// OOXML package sealed by a password, which no codec can open.
    #[error("the file is a legacy or password-protected document")]
    CompoundFile,
    #[error("the file is not a ZIP package")]
    NotAZip,
    #[error("the package holds more than {} parts", MAX_PARTS.get())]
    TooManyParts,
    /// A part, or all the parts read together, inflate past their bound.
    #[error("the package inflates past {} bytes", .0.get())]
    TooLarge(Count<Octets>),
    /// A part is stored encrypted or with a compression method the layer
    /// does not link.
    #[error("a part is stored in a way the reader cannot read")]
    UnreadablePart,
    #[error("a required part is missing: {0}")]
    MissingPart(&'static str),
    /// The content types part or a relationships part is not well-formed
    /// XML, or declares a document type.
    #[error("a package part does not read: {0}")]
    Malformed(&'static str),
    /// The writer could not write the archive.
    #[error("the package could not be written")]
    WriteFailed,
    /// A relationship hangs from a part, or reaches a part, the package does
    /// not hold: a reader would follow it to nothing.
    #[error("a relationship names a part the package does not hold")]
    DanglingRelationship,
    /// An OpenDocument package of another type than the codec reads: a text
    /// opened as a spreadsheet.
    #[error("the package holds another kind of document")]
    OtherDocument,
}
