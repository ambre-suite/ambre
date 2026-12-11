//! The package itself: the archive, the names of its parts, the
//! relationships between them, and the readers and the writer over them.
//! The files share the private parts of the part name and of the
//! relationships, so they sit together below this module.

/// The archive under the bounds of a hostile package.
mod archive;
/// The OpenDocument package: its `mimetype` entry and its manifest.
pub mod odf;
/// The name of a part inside a package.
mod part;
/// The OPC package a reader opens and the kinds of its bytes.
mod reader;
/// The relationships between parts.
mod rel;
/// The package a codec writes.
mod writer;

pub use archive::Archive;
pub use part::{PartName, root};
pub use reader::{Package, PackageBytes, PartBytes};
pub use rel::{RelId, RelKind, RelTarget, RelType, Relationship};
pub use writer::PackageWriter;

/// The tests of the package reader and writer.
#[cfg(test)]
mod tests;
