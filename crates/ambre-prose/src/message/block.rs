//! A block: its identity, its type, its list style and the typed
//! initializer a new block takes (`ambre-spec-prose-schema.md sections 2 and 3`).
//!
//! **Why [`BlockId`] and not `loro::TreeID`.** A block's identity is the id the
//! tree mints (`PROSE-085`), and [`BlockId`] is that id's two numbers under a
//! name of this plane. The engine converts at its own boundary, so the plane
//! names no CRDT type and stays pure data. The value is the same pair on both
//! sides: it is one identity, not two.

use super::{CodeLang, HeadingLevel, OrderedStyle, TodoMark};
use ambre_core::{Redacted, Validated};
use serde::{Deserialize, Serialize};
use std::fmt;

// =============================================================================
// Block identity (`ambre-spec-prose-schema.md section 2`)
// =============================================================================

/// One block's identity: the peer that minted it and the counter it minted.
///
/// The two numbers of the `loro::TreeID` the tree mints, carried under a type
/// that pulls no CRDT into this crate. It survives a move, an indent and a
/// regroup, so every reference to a block holds (`PROSE-085`, `PROSE-086`).
///
/// It renders as `{counter}@{peer}`, which is the CRDT's own spelling. A body
/// key and a log line therefore read the same on both sides of the boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BlockId {
    pub peer: ambre_core::PeerId,
    pub counter: ambre_core::OpCounter,
}

impl BlockId {
    #[must_use]
    pub const fn new(peer: ambre_core::PeerId, counter: ambre_core::OpCounter) -> Self {
        Self { peer, counter }
    }
}

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}", self.counter.get(), self.peer)
    }
}

/// The name of a paragraph style a block carries, built-in or user-defined
/// (`ambre-spec-prose-schema.md`). The tree stores the name itself, so the
/// newtype exists only to keep it apart from the other strings of a command.
/// A user may have typed the name, so `Debug` prints its length alone.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StyleId(Redacted<String>);

impl StyleId {
    /// Wraps a raw value. The constructor checks nothing.
    pub const fn new(value: String) -> Self {
        Self(Redacted::new(value))
    }

    /// Returns the raw text.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

// =============================================================================
// Block model (`ambre-spec-prose-schema.md section 3`)
// =============================================================================

/// The block types a document tree carries, and the `t` discriminant each one
/// is stored under.
///
/// A closed enum rather than a bare number, so a reader that meets an unknown
/// discriminant says so instead of guessing a type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BlockType {
    Paragraph = 0,
    Heading = 1,
    ListItem = 2,
    Table = 3,
    TableRow = 4,
    TableCell = 5,
    CodeBlock = 6,
    Image = 7,
    PageBreak = 8,
    HRule = 9,
    Toc = 10,
}

impl BlockType {
    /// The stored discriminant.
    #[must_use]
    pub fn code(self) -> u8 {
        self as u8
    }

    /// The type a stored discriminant names, or `None` for a number no build
    /// knows.
    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Paragraph,
            1 => Self::Heading,
            2 => Self::ListItem,
            3 => Self::Table,
            4 => Self::TableRow,
            5 => Self::TableCell,
            6 => Self::CodeBlock,
            7 => Self::Image,
            8 => Self::PageBreak,
            9 => Self::HRule,
            10 => Self::Toc,
            _ => return None,
        })
    }

    /// Whether the type carries a body text container of its own
    /// (`ambre-spec-prose-schema.md section 3`). A leaf that holds no text, and
    /// every container type, answers `false`.
    #[must_use]
    pub fn has_body(self) -> bool {
        matches!(
            self,
            Self::Paragraph | Self::Heading | Self::ListItem | Self::CodeBlock
        )
    }

    /// Whether `child` may sit under this type, per the nesting table of
    /// `ambre-spec-prose-schema.md section 4` (`PROSE-095`).
    #[must_use]
    pub fn accepts(self, child: Self) -> bool {
        match self {
            Self::Table => child == Self::TableRow,
            Self::TableRow => child == Self::TableCell,
            Self::TableCell => {
                matches!(child, Self::Paragraph | Self::Heading | Self::ListItem)
            }
            Self::ListItem => matches!(child, Self::ListItem | Self::Paragraph),
            _ => false,
        }
    }

    /// Whether the type may sit at the root of the body tree, per the same
    /// table. `TableRow` and `TableCell` exist only under their own parent.
    #[must_use]
    pub fn accepted_at_root(self) -> bool {
        !matches!(self, Self::TableRow | Self::TableCell)
    }
}

/// How a list item is marked (`features/ambre-spec-prose-lists.md section 3`).
///
/// There is no list container: nesting is the block tree's own parent chain,
/// and the style is an attribute of the item. Two neighbours of different
/// styles are two runs, which is what breaks a numbering run
/// (`PROSE-FEAT-026`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListStyle {
    Bullet,
    Ordered(OrderedStyle),
    /// The checkbox, and whether it is ticked.
    Todo(TodoMark),
}

/// The characters that start a list when a person types them at the start of a
/// plain paragraph (`PROSE-FEAT-450`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypedMarker {
    /// A hyphen and a space: a bulleted item.
    Hyphen,
    /// An asterisk and a space: a bulleted item too.
    Asterisk,
    /// The number one, a full stop and a space: a numbered item.
    One,
}

impl TypedMarker {
    pub const ALL: [Self; 3] = [Self::Hyphen, Self::Asterisk, Self::One];

    /// What the person types, its space included.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Hyphen => "- ",
            Self::Asterisk => "* ",
            Self::One => "1. ",
        }
    }

    /// The style of the item it starts.
    #[must_use]
    pub const fn style(self) -> ListStyle {
        match self {
            Self::Hyphen | Self::Asterisk => ListStyle::Bullet,
            Self::One => ListStyle::Ordered(OrderedStyle::Decimal),
        }
    }
}

/// The text a block stores for `lang`: the tag, or the empty text of a plain
/// block.
pub fn stored_code_lang(lang: Option<&Validated<CodeLang>>) -> &str {
    lang.map_or("", Validated::as_str)
}

/// The typed initializer of `InsertBlock`.
///
/// Each variant carries exactly the creation attributes of its block type. The
/// handler therefore writes the node's attribute map with no stringly-typed
/// path, and no follow-up command corrects it. A type with a richer creation surface keeps
/// a command of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockInit {
    Paragraph,
    /// The level is mandatory at creation.
    Heading {
        level: HeadingLevel,
    },
    /// The style is mandatory at creation, the way a heading's level is: an
    /// item minted without one would need a default and a follow-up command.
    ListItem {
        style: ListStyle,
    },
    /// `None` reads as plain.
    CodeBlock {
        lang: Option<Validated<CodeLang>>,
    },
    HRule,
    PageBreak,
}

impl BlockInit {
    /// The block type this initializer creates.
    #[must_use]
    pub fn block_type(&self) -> BlockType {
        match self {
            Self::Paragraph => BlockType::Paragraph,
            Self::Heading { .. } => BlockType::Heading,
            Self::ListItem { .. } => BlockType::ListItem,
            Self::CodeBlock { .. } => BlockType::CodeBlock,
            Self::HRule => BlockType::HRule,
            Self::PageBreak => BlockType::PageBreak,
        }
    }
}
