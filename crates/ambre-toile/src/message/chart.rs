//! A chart on the board (`ambre-spec-charts.md`): the values it holds, what a
//! user changes, and what the view draws.
//!
//! The first row of its table names the series, and the first column names the
//! places. The user may switch them.

use std::sync::Arc;

use ambre_chart::{
    ChartChoices, ChartSetting, ChartText, Drawing, FileCell, FormatCode, LabelDays, SeriesIn,
    SeriesLook, SeriesSetting, SeriesSlot, SeriesView, Solid,
};
use ambre_client_core::number_pattern::format_custom;
use ambre_client_core::{CellFloat, Grouping, NumberForms};
use ambre_core::id::{ChartLine, Id};
use ambre_core::index::{Axis, Len, Pos};
use ambre_core::{Board, Bounded, Px, Size, Surface, Validated};
use serde::{Deserialize, Serialize};

/// The rows or the columns of the table of a chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableLine {}

impl Axis for TableLine {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("TableLine");
}

/// The most rows, and the most columns, the table of a chart reads. A peer
/// writes the lists, so each reader stops at one bound.
const LINES_MAX: usize = 5_000;

/// The most cells the table of a chart reads.
const CELLS_MAX: usize = 50_000;

/// How many lines a side of the table may hold when the other holds `across`.
#[must_use]
pub fn lines_beside(across: Len<TableLine>) -> Len<TableLine> {
    Len::of(LINES_MAX.min(CELLS_MAX / across.to_usize().max(1)))
}

/// The size of a chart that stands where the user clicked.
pub const NEW_CHART: Size<Px<Board>> = Size::new(Px::<Board>::new(480.0), Px::<Board>::new(320.0));

/// The look of one series, as a copy carries it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeriesContent {
    pub look: SeriesLook,
    /// The colour the theme gives it. `None` is the one of its place.
    pub slot: Option<Pos<SeriesSlot>>,
}

/// A whole chart free of any id: what a copy carries, an import writes and
/// the insert command makes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ChartContent {
    pub choices: ChartChoices,
    /// The settings of a 3D chart, which draws flat (`CHART-033`).
    pub solid: Option<Solid>,
    /// What a screen reader hears.
    pub description: Validated<ChartText>,
    pub series_in: SeriesIn,
    /// Row by row. A short row ends with empty cells.
    pub cells: Vec<Vec<FileCell>>,
    /// In the order of the series. One the list lacks has the default look.
    pub series: Vec<SeriesContent>,
}

/// A side of the table of a chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableSide {
    Rows,
    Columns,
}

/// One cell of the table, named by its lines.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TableCell {
    pub row: Id<ChartLine>,
    pub column: Id<ChartLine>,
}

/// What a user does to a chart. Each one is one step of the history.
#[derive(Clone, PartialEq)]
pub enum ChartWrite {
    Set(Vec<ChartSetting>),
    /// The text a screen reader hears. An empty one is none.
    Describe(Validated<ChartText>),
    /// One setting of each of `series`.
    Series {
        series: Vec<Id<ChartLine>>,
        setting: SeriesSetting,
    },
    /// The order of the series, every one of them named.
    Order(Vec<Id<ChartLine>>),
    /// The rows become the series, or the columns do.
    Switch,
    /// A block of values, its corner at `at`. The table grows where the block
    /// goes past its last row or its last column.
    Fill {
        at: TableCell,
        cells: Vec<Vec<FileCell>>,
    },
    /// A line after the last one, its first cell filled.
    AddLine {
        side: TableSide,
        head: FileCell,
    },
    /// A row or a column goes, with what it holds. The names stay.
    RemoveLine(Id<ChartLine>),
}

/// No text a user wrote reaches a log.
impl std::fmt::Debug for ChartWrite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Set(_) => "Set",
            Self::Describe(_) => "Describe",
            Self::Series { .. } => "Series",
            Self::Order(_) => "Order",
            Self::Switch => "Switch",
            Self::Fill { .. } => "Fill",
            Self::AddLine { .. } => "AddLine",
            Self::RemoveLine(_) => "RemoveLine",
        })
    }
}

/// A chart as the view draws it and the panel edits it. The frames of the
/// board share one copy.
#[derive(Clone, Debug, PartialEq)]
pub struct BoardChart {
    pub choices: ChartChoices,
    pub description: Validated<ChartText>,
    pub series_in: SeriesIn,
    pub rows: Vec<Id<ChartLine>>,
    pub columns: Vec<Id<ChartLine>>,
    /// Row by row, each as long as `columns`.
    pub cells: Vec<Vec<FileCell>>,
    /// In the order the chart shows them.
    pub series: Vec<SeriesView>,
    /// Reduced for [`sheet`](Self::sheet).
    pub drawing: Drawing,
    /// The size the chart is laid out in, before its box enlarges it.
    pub sheet: Size<Px<Surface>>,
    /// The decimal mark and the groups of the board.
    pub forms: NumberForms,
    /// The symbol the board writes an amount with.
    pub currency: &'static str,
    /// Whether the labels name days, which the table shows as dates.
    pub days: LabelDays,
    /// The first cell whose text is a missing point (`CHART-014`).
    pub unread: Option<TableCell>,
}

/// A chart, shared by the frames that show it.
pub type SharedChart = Arc<BoardChart>;

/// The size a chart is laid out in for a box of `size`.
///
/// A larger chart gets larger letters and more room, half of each. One that
/// fills a slide so reads from afar, and still shows more labels.
#[must_use]
pub fn chart_sheet(size: kurbo::Size) -> Size<Px<Surface>> {
    let room = (size.width / NEW_CHART.width.get()).min(size.height / NEW_CHART.height.get());
    let scale = room.max(0.0).sqrt().clamp(1.0, 3.0);
    let side = |v: f64| Px::<Surface>::new(v / scale);
    Size::new(side(size.width), side(size.height))
}

/// `value` through the pattern `code`, or as it is typed.
#[must_use]
pub fn chart_figure(
    value: Bounded<CellFloat>,
    code: Option<&Validated<FormatCode>>,
    forms: &NumberForms,
) -> Validated<ChartText> {
    Validated::new(match code {
        Some(code) => format_custom(value.get(), code.as_str(), forms),
        None => forms.localize(&value.get().to_string(), Grouping::Ungrouped),
    })
}

/// What a cell shows, `None` for an empty one.
#[must_use]
pub fn chart_cell_text(
    cell: &FileCell,
    code: Option<&Validated<FormatCode>>,
    forms: &NumberForms,
) -> Option<Validated<ChartText>> {
    match cell {
        FileCell::Empty => None,
        FileCell::Number(value) => Some(chart_figure(*value, code, forms)),
        FileCell::Text(text) => Some(text.clone()),
    }
}
