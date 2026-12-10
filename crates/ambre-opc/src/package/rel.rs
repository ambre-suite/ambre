//! The relationships between parts: their types, their ids and their targets.

use crate::PartName;

/// A relationship type, as the URI the transitional namespace gives it. A
/// codec declares the types it follows as constants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RelKind(&'static str);

impl RelKind {
    /// The main part of a package: a document, a workbook or a presentation.
    pub const OFFICE_DOCUMENT: Self =
        Self("http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument");
    /// The core properties: the title, the author, the dates.
    pub const CORE_PROPERTIES: Self = Self(
        "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties",
    );
    /// The extended properties: the application that wrote the package.
    pub const EXTENDED_PROPERTIES: Self = Self(
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties",
    );

    /// The relationship type `uri` names.
    #[must_use]
    pub const fn new(uri: &'static str) -> Self {
        Self(uri)
    }

    /// The URI the writer gives the type.
    #[must_use]
    pub const fn uri(self) -> &'static str {
        self.0
    }

    /// The last segment of the URI. The transitional and the strict
    /// namespaces end alike, so it names the type under both.
    fn last_segment(self) -> &'static str {
        last_segment(self.0)
    }
}

/// The last segment of a relationship type URI.
fn last_segment(uri: &str) -> &str {
    uri.rsplit('/').next().unwrap_or_default()
}

/// A relationship type as the package spells it. It may name a type no
/// codec follows, so it stays text, and [`RelType::is`] matches it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelType(String);

impl RelType {
    /// The type the package spells as `uri`.
    pub(super) fn spelled(uri: &str) -> Self {
        Self(uri.to_owned())
    }

    /// Whether the type is `kind`, under the transitional or the strict
    /// namespace.
    #[must_use]
    pub fn is(&self, kind: RelKind) -> bool {
        last_segment(&self.0) == kind.last_segment()
    }

    /// The URI as the package spells it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The id a part gives one of its relationships, `rId7`: the key an
/// attribute such as `r:embed` names it by.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RelId(String);

impl RelId {
    /// The id the writer gives the relationship numbered `index`: `rId1`,
    /// `rId2` and so on.
    pub(super) fn numbered(index: usize) -> Self {
        Self(format!("rId{index}"))
    }

    /// The id the file spells as `id`.
    #[must_use]
    pub fn new(id: &str) -> Self {
        Self(id.to_owned())
    }

    /// The id as the file spells it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Where a relationship points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelTarget {
    /// A part of the package.
    Part(PartName),
    /// An address outside the package. The layer fetches nothing.
    External(String),
}

/// One relationship of a part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relationship {
    pub id: RelId,
    pub kind: RelType,
    pub target: RelTarget,
}

impl Relationship {
    /// Whether the relationship is of `kind`.
    #[must_use]
    pub fn is(&self, kind: RelKind) -> bool {
        self.kind.is(kind)
    }
}
