//! A pivot table as a file holds it, in the words both formats share.

use ambre_core::index::{Axis, Pos};
use serde::{Deserialize, Serialize};

use crate::cellref::{CellRange, CellRef};

/// The columns of the source of a pivot table, counted from its first one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PivotCol {}

impl Axis for PivotCol {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("XlsxPivotCol");
}

/// A pivot table over the cells of a sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilePivot {
    /// The cells that show its figures. A stopped table shows its corner alone.
    pub shown: CellRange,
    pub source: FileSource,
    /// The fields under Rows, the outer one first.
    pub rows: Vec<PivotField>,
    /// The fields under Columns, the outer one first.
    pub across: Vec<PivotField>,
    /// The figures, the first one on the left.
    pub values: Vec<PivotValue>,
    /// The labels whose rows count in no figure.
    pub left_out: Vec<(Pos<PivotCol>, PivotLabel)>,
    pub totals: PivotTotals,
    pub origin: PivotOrigin,
    /// The cells of the table the user gave a style of their own.
    pub styled: Vec<OwnStyle>,
}

/// The cells a pivot table reads, its titles in the first row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileSource {
    /// The name of their sheet.
    pub sheet: String,
    pub range: CellRange,
    /// The range with the rows that count under it.
    pub counted: CellRange,
    pub grown: Grown,
}

/// Whether the rows filled just under a source count too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Grown {
    #[default]
    No,
    Under,
}

/// One column of the source that groups the figures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PivotField {
    pub column: Pos<PivotCol>,
    pub part: PivotPart,
    pub order: LabelOrder,
}

/// What a field reads of its column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PivotPart {
    #[default]
    Whole,
    Year,
    Quarter,
    Month,
    Day,
}

/// The order of the labels of a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LabelOrder {
    #[default]
    Ascending,
    Descending,
}

/// One figure of each group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PivotValue {
    pub column: Pos<PivotCol>,
    pub figure: FileFigure,
    pub share: Shares,
    /// The title over it, in the language of the workbook.
    pub title: String,
}

/// How the cells of a group become one figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FileFigure {
    #[default]
    Sum,
    Count,
    Average,
    Smallest,
    Largest,
}

/// Whether a figure shows as its share of the one of the whole source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Shares {
    #[default]
    Off,
    OfTotal,
}

/// Whether the subtotals and the totals show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PivotTotals {
    #[default]
    Shown,
    Hidden,
}

/// Which program laid the table out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PivotOrigin {
    /// Ambre wrote it, so its settings say all of it.
    Ambre,
    /// Its layout may differ from the one Ambre gives it.
    #[default]
    Elsewhere,
}

/// What the cells of one group hold.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum PivotLabel {
    Number(f64),
    Text(String),
    Boolean(bool),
    /// The error, as a cell shows it.
    Error(String),
    Empty,
}

/// A label is document content: its kind alone prints.
impl std::fmt::Debug for PivotLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Number(_) => "Number",
            Self::Text(_) => "Text",
            Self::Boolean(_) => "Boolean",
            Self::Error(_) => "Error",
            Self::Empty => "Empty",
        })
    }
}

/// A cell of a table with a style of its own, and what the table added to it
/// in the file. An import takes that off again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnStyle {
    pub at: CellRef,
    pub added: Vec<Added>,
}

/// One part of the look of a cell that comes from the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Added {
    Bold,
    Fill,
    /// The number format of the source.
    Format,
    /// The right side, for the title of a figure.
    Align,
    /// The second line of a title.
    Wrap,
    /// The line over a total.
    Line,
}
