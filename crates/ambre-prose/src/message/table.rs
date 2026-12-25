//! The values a table cell carries: its vertical alignment and its border
//! (`features/ambre-spec-prose-tables.md`).

use ambre_core::{BorderLine, PrintLength, Pt, Rgb};

use super::paragraph::Align;

/// The most rows the size picker takes (`PROSE-FEAT-440`).
pub const MOST_TABLE_ROWS: ambre_core::index::Len<ambre_bus::app::grid::Row> =
    ambre_core::index::Len::new(1_000);

/// The most columns the size picker takes (`PROSE-FEAT-440`).
pub const MOST_TABLE_COLS: ambre_core::index::Len<ambre_bus::app::grid::Col> =
    ambre_core::index::Len::new(64);

// =============================================================================
// Tables, the table of contents and the word count
// =============================================================================

/// Where a cell's content sits between its top and bottom edges
/// (`features/ambre-spec-prose-tables.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VAlign {
    Top = 0,
    Middle = 1,
    Bottom = 2,
}

impl VAlign {
    #[must_use]
    pub fn code(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Top,
            1 => Self::Middle,
            2 => Self::Bottom,
            _ => return None,
        })
    }
}

/// How a merge splits the rectangle it covers into regions
/// (`PROSE-FEAT-408`, `PROSE-FEAT-409`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeMode {
    /// One region over the whole rectangle.
    All,
    /// One region per row of the rectangle.
    Across,
    /// One region per column of the rectangle.
    Down,
}

/// One border, applied to the four edges of a cell at once.
///
/// The document stores `color` as the `"#rrggbb"` record the mark registry
/// uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellBorder {
    pub width: PrintLength<Pt>,
    pub color: Rgb,
}

/// One edge of a table cell: its width, its line and its colour
/// (`PROSE-FEAT-435`). The document stores the three in one value, so a
/// concurrent write wins whole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellEdge {
    pub width: PrintLength<Pt>,
    pub line: BorderLine,
    pub colour: Rgb,
}

impl CellEdge {
    /// The edge the borders row draws with `line` and `colour`. The line sets
    /// the width, as Word's three common weights. A thin line is half a
    /// point, Medium one and a half, Thick two and a quarter.
    #[must_use]
    pub fn of_pen(line: BorderLine, colour: Option<Rgb>) -> Self {
        let width = match line {
            BorderLine::Medium => 1.5,
            BorderLine::Thick => 2.25,
            BorderLine::Solid | BorderLine::Dashed | BorderLine::Dotted | BorderLine::Double => 0.5,
        };
        Self {
            width: PrintLength::<Pt>::new(width),
            line,
            colour: colour.unwrap_or(Rgb::from_bits(0)),
        }
    }
}

/// The four edges of a table cell. `None` is no edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CellEdges {
    pub top: Option<CellEdge>,
    pub bottom: Option<CellEdge>,
    pub left: Option<CellEdge>,
    pub right: Option<CellEdge>,
}

/// Where a table sits in the text column (`PROSE-FEAT-421`). The variant is
/// the stored byte; an absent one reads [`Left`](Self::Left).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TablePlace {
    #[default]
    Left = 0,
    Centre = 1,
    Right = 2,
}

impl TablePlace {
    #[must_use]
    pub fn code(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Left,
            1 => Self::Centre,
            2 => Self::Right,
            _ => return None,
        })
    }
}

/// One format of the cell section, written over a selection of cells
/// (`PROSE-FEAT-395`, `PROSE-FEAT-396`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CellFormat {
    /// The fill of each cell; `None` clears it.
    Fill(Option<Rgb>),
    /// The vertical alignment of each cell.
    VAlign(VAlign),
    /// The padding of each cell, on its four sides.
    Padding(PrintLength<Pt>),
    /// The alignment of each paragraph of each cell.
    HAlign(Align),
}

/// How the columns a selection spans are sized (`PROSE-FEAT-402`,
/// `PROSE-FEAT-405`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColSize {
    /// Each column takes this width.
    Width(PrintLength<Pt>),
    /// Each column takes the mean of their widths.
    Distribute,
}

/// Where an insert over a selection of cells puts its lines
/// (`PROSE-FEAT-412`, `PROSE-FEAT-413`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineSide {
    Above,
    Below,
    Left,
    Right,
}

/// Which lines a delete over a selection of cells removes
/// (`PROSE-FEAT-414`, `PROSE-FEAT-415`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineAxis {
    Rows,
    Cols,
}

/// A border preset over the rectangle between two cells of one table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableBorders {
    pub table_id: super::BlockId,
    pub start: ambre_bus::app::grid::CellPos,
    pub end: ambre_bus::app::grid::CellPos,
    pub preset: ambre_core::BorderPreset,
    pub pen: ambre_core::BorderPen,
}
