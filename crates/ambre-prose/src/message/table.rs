//! The values a table cell carries: its vertical alignment and its border
//! (`features/ambre-spec-prose-tables.md`).

use ambre_core::{PrintLength, Pt, Rgb};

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
