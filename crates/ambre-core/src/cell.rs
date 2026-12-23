//! The cell values Prose and Trame share (`CHROME-637`, `CHROME-638`).
//!
//! A Trame cell and a cell of a Prose table take the same border presets, the
//! same pens and the same alignments. Each application keeps its own store,
//! and both Logic threads read these values, so they live here and not in the
//! chrome toolkit. The variant order of each stored enum is its byte: Trame
//! stores them in its cell style record, and a reorder rewrites that record.

use serde::{Deserialize, Serialize};

use crate::{Flags, FlagsKind, Rgb};

/// A set of edges a border preset reaches, named over the selection. Every
/// preset but [`BorderPreset::None`] sets its own edges and leaves the others;
/// `None` clears all four.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BorderPreset {
    /// No border: the preset clears the four edges of each cell.
    #[default]
    None,
    /// The outside of the selection rectangle.
    Outline,
    /// Every edge of every cell.
    All,
    /// Every edge between two cells of the selection.
    Inner,
    /// The edges between two stacked rows.
    InnerHorizontal,
    /// The edges between two columns side by side.
    InnerVertical,
    /// The top edge of the selection.
    Top,
    /// The bottom edge of the selection.
    Bottom,
    /// The left edge of the selection.
    Left,
    /// The right edge of the selection.
    Right,
}

/// The line a border draws: a pattern and a weight in one choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BorderLine {
    /// A thin solid line.
    #[default]
    Solid,
    /// A dashed line.
    Dashed,
    /// A dotted line.
    Dotted,
    /// A solid line of medium weight.
    Medium,
    /// A thick solid line.
    Thick,
    /// Two thin lines.
    Double,
}

impl BorderLine {
    /// The word the stylesheet selects the preview of this line by, as the
    /// class `line-preview <word>`.
    pub const fn css_word(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Dashed => "dashed",
            Self::Dotted => "dotted",
            Self::Medium => "medium",
            Self::Thick => "thick",
            Self::Double => "double",
        }
    }

    /// The solid line a file draws at `width`, as Word weighs them. A
    /// point and a half is the medium line. Two and a quarter is the thick
    /// one, and any other width the thin one.
    #[must_use]
    pub fn solid_of(width: crate::PrintLength<crate::Pt>) -> Self {
        match width.get() {
            1.5 => Self::Medium,
            2.25 => Self::Thick,
            _ => Self::Solid,
        }
    }
}

/// The pen one edge of a cell is drawn with: its line and its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct BorderPen {
    /// The line of the edge.
    pub line: BorderLine,
    /// The colour of the edge. `None` is the grid line colour of the theme.
    pub colour: Option<Rgb>,
}

/// The horizontal alignment of the text of a cell.
///
/// No default: Trame starts a cell on [`Auto`](Self::Auto), and Prose starts a
/// paragraph on [`Left`](Self::Left).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellHAlign {
    /// By the value: a number to the right, other text to the left. Trame alone.
    Auto,
    /// To the left.
    Left,
    /// In the centre.
    Centre,
    /// To the right.
    Right,
    /// To both edges. Prose alone: a sheet cell does not justify.
    Justify,
}

/// The vertical alignment of the text of a cell.
///
/// No default: Trame starts a cell at the [`Bottom`](Self::Bottom), and Prose
/// at the [`Top`](Self::Top).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellVAlign {
    /// At the top.
    Top,
    /// In the middle.
    Middle,
    /// At the bottom.
    Bottom,
}

/// The marker of a set of the four edges of a cell: what a preset reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellEdges {}

impl FlagsKind for CellEdges {
    type Repr = u64;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("CellEdges");
    const ALL: u64 = 0b1111;
}

impl CellEdges {
    /// No edge.
    pub const NONE: Flags<Self> = Flags::EMPTY;
    /// The top edge.
    pub const TOP: Flags<Self> = Flags::of::<1>();
    /// The right edge.
    pub const RIGHT: Flags<Self> = Flags::of::<{ 1 << 1 }>();
    /// The bottom edge.
    pub const BOTTOM: Flags<Self> = Flags::of::<{ 1 << 2 }>();
    /// The left edge.
    pub const LEFT: Flags<Self> = Flags::of::<{ 1 << 3 }>();
    /// The four edges.
    pub const ALL: Flags<Self> = Flags::ALL;
}

#[cfg(test)]
#[path = "cell_tests.rs"]
mod tests;
