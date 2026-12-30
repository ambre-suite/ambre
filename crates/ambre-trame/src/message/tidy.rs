//! The two tools that put a range in order (`trame-tidy`): the duplicate rows
//! and the split of a text. The sheet shows what each one would do, and a
//! press writes that and nothing else.

use ambre_core::id::{Id, Sheet};
use ambre_core::index::{Len, Pos};
use ambre_core::{Cells, Count};
use serde::{Deserialize, Serialize};

use super::{CellPos, CellRect, Col, HeaderRow, Row};

/// One of the two tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TidyTool {
    Duplicates,
    Split,
}

/// What a text is split on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Separator {
    #[default]
    Comma,
    Semicolon,
    Space,
    Tab,
}

impl Separator {
    /// Each one, in the order of the list.
    pub const ALL: [Self; 4] = [Self::Comma, Self::Semicolon, Self::Space, Self::Tab];

    /// The character it stands for.
    #[must_use]
    pub const fn as_char(self) -> char {
        match self {
            Self::Comma => ',',
            Self::Semicolon => ';',
            Self::Space => ' ',
            Self::Tab => '\t',
        }
    }
}

/// What the user asks a tool to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TidyAsk {
    /// The rows that repeat another one.
    Duplicates {
        /// `None` takes the selection, or the block of filled cells around a
        /// lone one.
        range: Option<CellRect>,
        header: HeaderRow,
        /// The columns left out of the comparison, counted from the first one
        /// of the range.
        left_out: Vec<Len<Col>>,
    },
    /// The parts of each text of the first column.
    Split {
        /// `None` takes the selection.
        range: Option<CellRect>,
        /// `None` takes the most frequent one.
        separator: Option<Separator>,
    },
    /// Show nothing of this tool any more.
    Leave(TidyTool),
}

/// What a tool would do to the sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TidyView {
    Duplicates(DuplicatesView),
    Split(SplitView),
}

impl TidyView {
    #[must_use]
    pub const fn tool(&self) -> TidyTool {
        match self {
            Self::Duplicates(_) => TidyTool::Duplicates,
            Self::Split(_) => TidyTool::Split,
        }
    }
}

/// Whether two rows must agree in a column to be one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compared {
    Yes,
    No,
}

/// One column of the range.
#[derive(Clone, PartialEq, Eq)]
pub struct ComparedColumn {
    /// The text of the first row, empty when that row is no title.
    pub title: String,
    pub compared: Compared,
}

/// The length of the title alone: it is document content.
impl std::fmt::Debug for ComparedColumn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComparedColumn")
            .field("title", &ambre_core::RedactedChars::of(&self.title))
            .field("compared", &self.compared)
            .finish()
    }
}

/// The rows that repeat another one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicatesView {
    pub sheet: Id<Sheet>,
    pub range: CellRect,
    pub header: HeaderRow,
    /// One entry per column of `range`, in order.
    pub columns: Vec<ComparedColumn>,
    /// The rows that go, in order.
    pub gone: Vec<Pos<Row>>,
}

impl DuplicatesView {
    /// The cells that change: the range from the first row that goes on.
    #[must_use]
    pub fn closing(&self) -> Option<CellRect> {
        let first = CellPos::new(*self.gone.first()?, self.range.top_left.col);
        Some(CellRect::spanning(first, self.range.bottom_right))
    }
}

/// The parts of each text.
#[derive(Clone, PartialEq, Eq)]
pub struct SplitView {
    pub sheet: Id<Sheet>,
    /// One column.
    pub range: CellRect,
    pub separator: Separator,
    /// Each part and its cell, row by row. A text the separator does not cut
    /// is not among them.
    pub parts: Vec<SplitPart>,
}

/// The counts alone: a part is document content.
impl std::fmt::Debug for SplitView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SplitView")
            .field("range", &self.range)
            .field("separator", &self.separator)
            .field("parts", &self.parts.len())
            .finish()
    }
}

impl SplitView {
    /// How many filled cells the split replaces.
    #[must_use]
    pub fn in_the_way(&self) -> Count<Cells> {
        let filled = self.parts.iter().filter(|p| p.over == PartOver::Filled);
        Count::of(filled.count())
    }
}

/// One part of a text.
#[derive(Clone, PartialEq, Eq)]
pub struct SplitPart {
    pub at: CellPos,
    pub text: String,
    pub over: PartOver,
}

/// What stands in the cell a part goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartOver {
    /// Nothing, or the text that is split.
    Free,
    /// A value of another cell, which the split replaces.
    Filled,
}

/// What a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tidied {
    /// The rows that went, and those the range still holds under its title.
    Duplicates {
        gone: Len<Row>,
        left: Len<Row>,
    },
    Split,
}
