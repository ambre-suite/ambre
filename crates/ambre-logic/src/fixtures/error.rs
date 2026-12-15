//! The failures of the corpus, distinct from the failures of the container.

use super::{DocFileError, DocType, FixtureName, PathBuf, Refused};

/// Failures of the *corpus*, distinct from failures of the *container*.
///
/// [`DocFileError`] (`docfile`) stays the authority on malformed bytes; this
/// wraps it and adds the conditions only a corpus has.
#[derive(Debug, thiserror::Error)]
pub enum FixtureError {
    /// No such artifact under the corpus root.
    #[error("no fixture at `{}` in the corpus", path.display())]
    NotFound { path: PathBuf },

    /// A generator or a command line names a fixture with a text the rule of
    /// [`FixtureName`] refuses. The error echoes the text.
    #[error("{0}")]
    Name(#[from] Refused<FixtureName>),

    /// A file of the corpus tree carries a stem that no fixture name, or no
    /// frozen stem, reads as. No generator writes such a file.
    #[error("`{}` is no artifact stem: {reason}", path.display())]
    Stem { path: PathBuf, reason: String },

    /// Unreadable corpus root, permissions, IO.
    #[error("fixture corpus IO error: {0}")]
    Io(#[from] std::io::Error),

    /// The bytes are not a valid `.ambre`. Carried verbatim, never
    /// reinterpreted. A caller that separates a bad magic from an unsupported
    /// version matches on the inner error, not on a flattened string.
    #[error("fixture is not a valid .ambre container: {0}")]
    Container(#[from] DocFileError),

    /// No engine could be built for `doc_type`: `Murmure` has none yet, and
    /// Prose's constructor answers `None` when it cannot seed a document.
    /// Unreachable for any fixture this spec produces, and present so the
    /// loader degrades cleanly.
    #[error("no engine for document type {doc_type:?}")]
    NoEngine { doc_type: DocType },

    /// The sidecar next to an artifact is missing or is not the JSON the
    /// manifest schema describes.
    #[error("unreadable fixture manifest `{}`: {reason}", path.display())]
    Manifest { path: PathBuf, reason: String },
}
