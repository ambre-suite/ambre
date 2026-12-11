//! Why a package produced no document.

#[cfg(feature = "codec")]
use crate::{XmlError, opc};

/// Why a package produced no document. No variant quotes the file: its
/// bytes and its part names are the user's content (`INTEROP-004`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DocxError {
    #[cfg(feature = "codec")]
    #[error(transparent)]
    Package(#[from] opc::OpcError),
    #[cfg(feature = "codec")]
    #[error(transparent)]
    Xml(#[from] XmlError),
    #[error("the package names no main document")]
    NoMainPart,
    #[error("the package holds no Word document")]
    NotWord,
    #[error("a required part is missing: {0}")]
    MissingPart(&'static str),
}
