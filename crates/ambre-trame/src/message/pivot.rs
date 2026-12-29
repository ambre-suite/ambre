//! The pivot tables of a sheet (`trame-pivot-tables`): what the user asks of
//! one, and what the panel shows of it.

use ambre_core::id::{Id, Pivot, PivotColumn, PivotValue, Sheet};
use ambre_core::{Cells, Count};
use serde::{Deserialize, Serialize};

use super::{CellPos, CellRect, SheetName, SortOrder};

/// Where a column of the source groups the figures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PivotArea {
    /// One line for each label.
    Rows,
    /// One column for each label.
    Columns,
}

/// What a field reads of its column. A cell that holds no date gives its
/// whole value under each of them.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
pub enum PivotPart {
    #[default]
    Whole,
    Year,
    Quarter,
    Month,
    Day,
}

/// How the cells of a group become one figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PivotFigure {
    #[default]
    Sum,
    /// The filled cells, whatever they hold.
    Count,
    Average,
    Smallest,
    Largest,
}

/// Whether a figure shows as itself or as its share of the one of the whole
/// source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PivotShare {
    #[default]
    Off,
    OfTotal,
}

/// Whether the subtotals and the totals show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PivotTotals {
    #[default]
    Shown,
    Hidden,
}

/// Whether the rows filled just under a source count too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceGrows {
    #[default]
    No,
    Under,
}

/// Whether a table shows the rows of a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LabelKept {
    Kept,
    LeftOut,
}

/// What two cells of one group share.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PivotLabel {
    /// The bits of the number, on fifteen digits.
    Number(u64),
    /// The text, its case folded.
    Text(String),
    Boolean(bool),
    /// The error as a cell shows it.
    Error(String),
    Empty,
}

/// A label is document content: the length of a text alone prints.
impl std::fmt::Debug for PivotLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(_) => write!(f, "Number"),
            Self::Text(text) => write!(f, "Text({} chars)", text.chars().count()),
            Self::Boolean(_) => write!(f, "Boolean"),
            Self::Error(_) => write!(f, "Error"),
            Self::Empty => write!(f, "Empty"),
        }
    }
}

/// The range a pivot table reads, its titles in the first row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PivotSource {
    pub sheet: Id<Sheet>,
    pub range: CellRect,
    pub grows: SourceGrows,
}

/// The cells a figure comes from, as a refusal names them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PivotOrigin {
    pub sheet: SheetName,
    pub range: CellRect,
}

/// Where a new pivot table goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PivotPlace {
    /// On a sheet of its own, under this name or the next free one.
    NewSheet(SheetName),
    /// With its first cell here.
    At(Id<Sheet>, CellPos),
}

/// One field: a column of the source, and what it reads of it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PivotField {
    pub column: Id<PivotColumn>,
    pub part: PivotPart,
}

/// What a user asks of a pivot table. Each one is one step of the history.
#[derive(Clone, PartialEq)]
pub enum PivotWrite {
    Make {
        source: PivotSource,
        place: PivotPlace,
    },
    Remove {
        id: Id<Pivot>,
    },
    Source {
        id: Id<Pivot>,
        source: PivotSource,
    },
    /// Group by `column`, after the other fields of `area`.
    AddField {
        id: Id<Pivot>,
        column: Id<PivotColumn>,
        area: PivotArea,
    },
    /// Put a field in `area`, before `before` or after the last one.
    MoveField {
        id: Id<Pivot>,
        field: PivotField,
        area: PivotArea,
        before: Option<PivotField>,
    },
    /// Read another part of the dates of a field.
    PartOf {
        id: Id<Pivot>,
        field: PivotField,
        part: PivotPart,
    },
    OrderField {
        id: Id<Pivot>,
        field: PivotField,
        order: SortOrder,
    },
    RemoveField {
        id: Id<Pivot>,
        field: PivotField,
    },
    /// Work out a figure of `column`: a sum, or a count of a column of texts.
    AddValue {
        id: Id<Pivot>,
        column: Id<PivotColumn>,
    },
    MoveValue {
        id: Id<Pivot>,
        value: Id<PivotValue>,
        before: Option<Id<PivotValue>>,
    },
    SetValue {
        id: Id<Pivot>,
        value: Id<PivotValue>,
        figure: PivotFigure,
        share: PivotShare,
    },
    RemoveValue {
        id: Id<Pivot>,
        value: Id<PivotValue>,
    },
    /// Keep or leave out the rows of each label of `column`.
    Keep {
        id: Id<Pivot>,
        column: Id<PivotColumn>,
        labels: Vec<PivotLabel>,
        kept: LabelKept,
    },
    /// Show every label of `column` again.
    KeepAll {
        id: Id<Pivot>,
        column: Id<PivotColumn>,
    },
    Totals {
        id: Id<Pivot>,
        totals: PivotTotals,
    },
    /// Empty the cell that stops the table.
    MakeRoom {
        id: Id<Pivot>,
    },
}

/// No label a user wrote reaches a log.
impl std::fmt::Debug for PivotWrite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (name, id) = match self {
            Self::Make { source, .. } => return f.debug_tuple("Make").field(source).finish(),
            Self::Remove { id } => ("Remove", id),
            Self::Source { id, .. } => ("Source", id),
            Self::AddField { id, .. } => ("AddField", id),
            Self::MoveField { id, .. } => ("MoveField", id),
            Self::PartOf { id, .. } => ("PartOf", id),
            Self::OrderField { id, .. } => ("OrderField", id),
            Self::RemoveField { id, .. } => ("RemoveField", id),
            Self::AddValue { id, .. } => ("AddValue", id),
            Self::MoveValue { id, .. } => ("MoveValue", id),
            Self::SetValue { id, .. } => ("SetValue", id),
            Self::RemoveValue { id, .. } => ("RemoveValue", id),
            Self::Keep { id, .. } => ("Keep", id),
            Self::KeepAll { id, .. } => ("KeepAll", id),
            Self::Totals { id, .. } => ("Totals", id),
            Self::MakeRoom { id } => ("MakeRoom", id),
        };
        f.debug_tuple(name).field(id).finish()
    }
}

/// What can stop a pivot table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PivotBlocker {
    FilledCell,
    MergedCells,
    OtherPivot,
}

/// Where a pivot table stands, or why it does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PivotStanding {
    /// Nothing is asked for yet, or the first pass still runs.
    Nowhere,
    Over(CellRect),
    /// What stands at `at` is in the way.
    Blocked {
        at: CellPos,
        by: PivotBlocker,
        needs: CellRect,
    },
    /// It asks for more cells than a sheet or a table may have.
    TooLarge,
    /// It reads itself.
    Circular,
    /// The range it reads is gone.
    NoSource,
}

/// What the cells of a column hold, by the first one filled under its title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnHolds {
    Texts,
    Numbers,
    Dates,
}

/// One column of the source, as the panel offers it.
#[derive(Clone, PartialEq)]
pub struct PivotColumnView {
    pub id: Id<PivotColumn>,
    pub title: String,
    pub holds: ColumnHolds,
}

/// A title is document content.
impl std::fmt::Debug for PivotColumnView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("PivotColumnView").field(&self.id).finish()
    }
}

/// One field of the table, as the panel lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PivotFieldView {
    pub field: PivotField,
    pub order: SortOrder,
}

/// One figure of the table, as the panel lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PivotValueView {
    pub id: Id<PivotValue>,
    pub column: Id<PivotColumn>,
    pub figure: PivotFigure,
    pub share: PivotShare,
}

/// The first cell no figure could count, and how many come after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PivotUnread {
    pub at: CellPos,
    pub more: Count<Cells>,
}

/// A pivot table as the panel shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct PivotView {
    pub id: Id<Pivot>,
    pub corner: CellPos,
    pub standing: PivotStanding,
    /// The range with the rows that count under it. `None` once it is gone.
    pub source: Option<PivotSource>,
    pub columns: Vec<PivotColumnView>,
    pub rows: Vec<PivotFieldView>,
    pub across: Vec<PivotFieldView>,
    pub values: Vec<PivotValueView>,
    /// The columns with a label left out.
    pub filtered: Vec<Id<PivotColumn>>,
    pub totals: PivotTotals,
    pub unread: Option<PivotUnread>,
}

/// The pivot tables of the sheet on screen.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PivotSheet {
    pub tables: Vec<PivotView>,
    /// The table the command just made, for the view to open.
    pub made: Option<Id<Pivot>>,
}

/// One label of a column, as a filter offers it.
#[derive(Clone, PartialEq)]
pub struct PivotLabelView {
    pub label: PivotLabel,
    /// The text its cells show.
    pub text: String,
    pub kept: LabelKept,
}

impl std::fmt::Debug for PivotLabelView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("PivotLabelView")
            .field(&self.label)
            .field(&self.kept)
            .finish()
    }
}

/// The labels of one column of a source, in the order of the table.
#[derive(Debug, Clone, PartialEq)]
pub struct PivotLabels {
    pub pivot: Id<Pivot>,
    pub column: Id<PivotColumn>,
    pub labels: Vec<PivotLabelView>,
}
