//! Why a package produced no document.

#[cfg(feature = "codec")]
use crate::xml;

/// Why a package produced no document. No variant quotes the file: its
/// bytes and its part names are the user's content (`INTEROP-004`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OdtError {
    #[cfg(feature = "codec")]
    #[error(transparent)]
    Package(#[from] ambre_opc::OpcError),
    #[cfg(feature = "codec")]
    #[error(transparent)]
    Xml(#[from] xml::XmlError),
    #[error("the package holds no OpenDocument text")]
    NotText,
    #[error("a required part is missing: {0}")]
    MissingPart(&'static str),
    /// The walk of the document visits more nodes or writes more text than
    /// its bound: copies of a repeated row, cell or space mark.
    #[error("the document builds past its bound")]
    TooLarge,
}
