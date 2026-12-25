//! The number of a heading and the entries of a table of contents
//! (`features/ambre-spec-prose-table-of-contents.md`).

use super::HeadingLevel;
use super::axes::Page;
use super::block::BlockId;
use ambre_core::Ordinal;
use std::fmt;

/// The number drawn in front of a heading, one counter per level from the
/// first (`PROSE-FEAT-030`). The first second-level heading under the second
/// first-level one is `2.1`. It is derived, stored nowhere, and never empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeadingNumber(Vec<u32>);

impl HeadingNumber {
    /// The number made of `parts`, outermost level first. `None` for no part:
    /// a heading always has a counter at its own level.
    #[must_use]
    pub fn new(parts: Vec<u32>) -> Option<Self> {
        (!parts.is_empty()).then_some(Self(parts))
    }

    /// The counters, outermost level first.
    #[must_use]
    pub fn parts(&self) -> &[u32] {
        &self.0
    }
}

impl fmt::Display for HeadingNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, part) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(".")?;
            }
            write!(f, "{part}")?;
        }
        Ok(())
    }
}

/// One heading of the navigation list. Nothing here is persisted
/// (`features/ambre-spec-prose-headings.md section 3`).
#[derive(Clone, PartialEq, Eq)]
pub struct HeadingEntry {
    pub block_id: BlockId,
    /// The block a layout places for it: the table that holds the heading,
    /// else the heading itself.
    pub placed: BlockId,
    pub level: HeadingLevel,
    pub number: HeadingNumber,
    /// The heading's own text on one line, never empty.
    pub text: String,
}

// The heading's text is the author's: a log carries its length alone.
impl fmt::Debug for HeadingEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HeadingEntry")
            .field("block_id", &self.block_id)
            .field("placed", &self.placed)
            .field("level", &self.level)
            .field("number", &self.number)
            .field("text", &ambre_core::RedactedChars::of(&self.text))
            .finish()
    }
}

/// One line of a table of contents. Nothing here is persisted
/// (`features/ambre-spec-prose-table-of-contents.md`).
#[derive(Clone, PartialEq, Eq)]
pub struct TocEntry {
    pub block_id: BlockId,
    pub level: HeadingLevel,
    pub text: String,
    /// Present only while the block is configured as numbered
    /// (`PROSE-FEAT-062`).
    pub heading_number: Option<HeadingNumber>,
    /// The page the heading starts on (`PROSE-FEAT-060`). `None` while the
    /// layout places no block that holds the heading.
    pub page: Option<Ordinal<Page>>,
}

// The heading's text is the author's: a log carries its length alone.
impl fmt::Debug for TocEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TocEntry")
            .field("block_id", &self.block_id)
            .field("level", &self.level)
            .field("text", &ambre_core::RedactedChars::of(&self.text))
            .field("heading_number", &self.heading_number)
            .field("page", &self.page)
            .finish()
    }
}

/// The entries one table-of-contents block lists, built from the headings and
/// a layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableOfContents {
    pub entries: Vec<TocEntry>,
    pub max_level: HeadingLevel,
    pub numbered: TocNumbering,
}

/// Whether a table of contents prints the number of each heading
/// (`PROSE-FEAT-062`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TocNumbering {
    /// The entries show no heading number.
    #[default]
    Plain,
    /// Each entry shows the number of its heading.
    Numbered,
}

impl TocNumbering {
    /// [`TocNumbering::Numbered`] when the block's stored switch is on.
    #[must_use]
    pub fn numbered_if(numbered: bool) -> Self {
        if numbered {
            Self::Numbered
        } else {
            Self::Plain
        }
    }

    /// The switch as the block stores it.
    #[must_use]
    pub fn is_numbered(self) -> bool {
        self == Self::Numbered
    }
}
