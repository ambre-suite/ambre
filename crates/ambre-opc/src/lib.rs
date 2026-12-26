//! The Open Packaging Conventions layer: a ZIP archive of parts, their
//! content types and the relationships between them (ISO/IEC 29500-2).
//!
//! The DOCX, xlsx and PPTX codecs share this one crate. It knows no part of
//! WordprocessingML, SpreadsheetML or PresentationML: a codec names its own
//! relationship types as [`RelKind`] constants. It opens a package, reads a
//! part, lists the relationships of a part, and writes a package back.
//!
//! Every bound a hostile archive could pass is checked while the bytes
//! inflate, never read off a header the archive wrote. The three bounds are
//! one set for the three formats, under the client memory budget
//! (`ambre-spec-budgets.md section 6`, the OOXML package row).
//!
//! The crate wraps `zip` alone, and `deny.toml` keeps that crate here. A
//! codec reads the XML of its own parts with its own parser.
//!
//! The OpenDocument package is no OPC package. It shares the [`Archive`]
//! alone, the zip and its bounds. Its own index, a `mimetype` entry and a
//! manifest, is the [`odf`] module's.

/// The tree of one part, each name with its namespace.
pub mod dom;
/// The bound on the XML tree a reader builds from one part.
pub mod tree;
/// The XML reader and writer of the package's own parts.
mod xml;

/// The three bounds of a package.
mod bounds;
/// Why a package does not open or does not write.
mod error;
/// The archive, the part names, the relationships, the readers and the writer.
mod package;

pub use bounds::{MAX_INFLATED, MAX_PART_SIZE, MAX_PARTS, PackageParts};
pub use error::OpcError;
pub use package::{
    Archive, Package, PackageBytes, PackageWriter, PartBytes, PartName, RelId, RelKind, RelTarget,
    RelType, Relationship, odf, root,
};
pub use tree::{MAX_ATTR_BYTES, MAX_TREE_NODES, TreeBudget, TreeTooLarge};
pub use xml::XmlWriter;
