//! The tables of a Word document, as the format holds them
//! (`ambre-spec-prose-import-export.md section 3`).
//!
//! A table is a grid of rows and cells. A cell may span grid columns, and
//! may join the cell above it. Each cell holds blocks, as the body does.

use ambre_core::{BorderLine, Bounded, Bounds, PrintLength, Pt, Refusal, Rgb, Saturates};
use serde::{Deserialize, Serialize};

use crate::model::Block;

/// A table: its column widths and its rows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Table {
    /// The width of each grid column. Empty when the file gives none.
    pub columns: Vec<PrintLength<Pt>>,
    pub rows: Vec<TableRow>,
    /// Whether the table draws lines between its cells.
    pub rules: TableRules,
    /// Where the table sits between the margins, from `w:jc` on `w:tblPr`.
    #[serde(default)]
    pub place: TablePlace,
}

/// Where a table sits between the margins of its page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TablePlace {
    #[default]
    Left,
    Centre,
    Right,
}

/// Whether a table draws lines between its cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableRules {
    /// The file gives the table a border, or a style that may draw one.
    #[default]
    Drawn,
    /// The file gives the table no border and no style: Word draws none.
    Hidden,
}

ambre_core::define_flag! {
    /// Whether a row may break across two pages, from `w:cantSplit`.
    pub enum RowSplit {
        /// The row may break across two pages.
        Splits,
        /// The row moves to the next page whole.
        Whole,
    }
}

/// One row of a table.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TableRow {
    pub role: RowRole,
    /// The height the row keeps at least, from `w:trHeight`; the text of a
    /// taller cell grows it (`ambre-spec-prose-import-export.md section 3`).
    #[serde(default)]
    pub min_height: Option<PrintLength<Pt>>,
    /// The row moves to the next page whole rather than break across two,
    /// from `w:cantSplit` (`ambre-spec-prose-import-export.md section 3`).
    #[serde(default)]
    pub cant_split: RowSplit,
    pub cells: Vec<TableCell>,
}

/// One edge of a cell: its width, its line and its colour, `None` for the
/// automatic one (`ambre-spec-prose-table-configuration.md section 3`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CellEdge {
    pub width: PrintLength<Pt>,
    pub line: BorderLine,
    pub color: Option<Rgb>,
}

/// The four edges a cell names, from `w:tcBorders`. `None` is an edge the
/// cell names as drawing nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CellBorder {
    pub top: Option<CellEdge>,
    pub left: Option<CellEdge>,
    pub bottom: Option<CellEdge>,
    pub right: Option<CellEdge>,
}

impl CellBorder {
    /// The four edges drawn alike with `edge`.
    #[must_use]
    pub const fn uniform(edge: CellEdge) -> Self {
        Self {
            top: Some(edge),
            left: Some(edge),
            bottom: Some(edge),
            right: Some(edge),
        }
    }

    /// The edges in the order Word writes them: top, left, bottom, right.
    #[must_use]
    pub const fn edges(&self) -> [Option<CellEdge>; 4] {
        [self.top, self.left, self.bottom, self.right]
    }
}

/// Whether a row repeats as the table's header.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RowRole {
    #[default]
    Body,
    Header,
}

/// One cell of a row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TableCell {
    /// The grid columns the cell spans, 1 for a plain cell.
    pub span: Bounded<GridSpan>,
    pub merge: VerticalMerge,
    pub fill: Option<Rgb>,
    /// The cell's own border, from `w:tcBorders`.
    #[serde(default)]
    pub border: Option<CellBorder>,
    pub blocks: Vec<Block>,
}

impl Default for TableCell {
    fn default() -> Self {
        Self {
            // The lowest span is one column, a plain cell.
            span: Bounded::<GridSpan>::MIN,
            merge: VerticalMerge::default(),
            fill: None,
            border: None,
            blocks: Vec::new(),
        }
    }
}

/// The grid columns one cell spans: 1 to 63, the columns of a Word table.
pub enum GridSpan {}

impl Bounds for GridSpan {
    type Repr = u8;
    const MIN: u8 = 1;
    const MAX: u8 = 63;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("GridSpan");
    const REFUSAL: Refusal = Refusal::new("a cell span of ", " is outside 1 to 63");
}

// A span past the grid reads as the widest one, as Word clamps it.
impl Saturates for GridSpan {}

/// How a cell joins the cell above it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerticalMerge {
    /// The cell stands alone.
    #[default]
    None,
    /// The cell starts a merge the cells below continue.
    Restart,
    /// The cell continues the merge of the cell above.
    Continue,
}
