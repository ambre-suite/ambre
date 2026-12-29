//! What the panel shows of the selected chart of a board, and the write each
//! press of it becomes (`features/ambre-spec-toile-charts.md` section 4).

use std::sync::Arc;

use ambre_chart::{FileCell, LabelDays, SeriesIn};
use ambre_chart_panel::{ChartAct, ChartFacts, ChartIds, ChartParts, DayLabels, built, written};
use ambre_commands::trf;
use ambre_core::id::{ChartLine, Element, Id};
use ambre_core::{Flag as _, PanelSections, Properties, StaticKey, Validated};

use super::panel::PanelEdit;
use super::walk::BoardWords;
use crate::message::{
    ChartWrite, DisplayElement, DisplayGeom, LockState, SharedChart, TableSide, chart_cell_text,
};

/// The selected chart. Two frames that show the same drawing are equal.
#[derive(Clone, Debug)]
pub struct ShownChart {
    pub id: Id<Element>,
    pub chart: SharedChart,
}

impl PartialEq for ShownChart {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && Arc::ptr_eq(&self.chart, &other.chart)
    }
}

impl ShownChart {
    /// The one selected chart of `selection`, when no lock holds it.
    #[must_use]
    pub fn of(selection: &[Id<Element>], selected: &[DisplayElement]) -> Option<Self> {
        let [only] = selection else {
            return None;
        };
        let element = selected
            .iter()
            .find(|e| e.id == *only && e.locked == LockState::Unlocked)?;
        let DisplayGeom::Chart(chart) = &element.geom else {
            return None;
        };
        Some(Self {
            id: element.id.clone(),
            chart: Arc::clone(chart),
        })
    }

    /// What the shared controls read.
    #[must_use]
    pub fn facts(&self) -> ChartFacts {
        let chart = &*self.chart;
        ChartFacts {
            chart: Id::from(&self.id),
            choices: chart.choices.clone(),
            series: chart.series.clone(),
            description: chart.description.as_str().to_owned(),
            built: built(&chart.drawing, &BoardWords::new(chart)),
            forms: chart.forms,
            currency: chart.currency,
            days: DayLabels::from_bool(chart.days == LabelDays::Days),
            crowding: chart.drawing.crowding,
        }
    }

    /// The controls the kind of the chart offers.
    #[must_use]
    pub fn parts(&self) -> ChartParts {
        ChartParts::of(self.chart.choices.look.kind)
    }

    fn write(&self, write: ChartWrite) -> PanelEdit {
        PanelEdit::Chart(self.id.clone(), write)
    }

    /// The write of an act of the shared controls.
    #[must_use]
    pub fn act(&self, act: ChartAct) -> PanelEdit {
        self.write(match act {
            ChartAct::Set(settings) => ChartWrite::Set(settings),
            ChartAct::Describe(text) => ChartWrite::Describe(
                written(&text).unwrap_or_else(|| Validated::new(String::new())),
            ),
            ChartAct::Series { series, setting } => ChartWrite::Series { series, setting },
            ChartAct::Order(order) => ChartWrite::Order(order),
        })
    }

    /// The rows become the series, or the columns do.
    #[must_use]
    pub fn switched(&self) -> PanelEdit {
        self.write(ChartWrite::Switch)
    }

    /// The chart without the row or the column `line`.
    #[must_use]
    pub fn without(&self, line: &Id<ChartLine>) -> PanelEdit {
        self.write(ChartWrite::RemoveLine(line.clone()))
    }

    /// The side of the table the series stand on.
    #[must_use]
    pub fn series_side(&self) -> TableSide {
        match self.chart.series_in {
            SeriesIn::Columns => TableSide::Columns,
            SeriesIn::Rows => TableSide::Rows,
        }
    }

    /// The chart with a line more on `side`. A series takes a name, so its
    /// legend and its field say something at once.
    #[must_use]
    pub fn with_line(&self, side: TableSide) -> PanelEdit {
        let head = if side == self.series_side() {
            let number = self.chart.series.len() + 1;
            FileCell::Text(Validated::new(trf!("Series {number}", number = number)))
        } else {
            FileCell::Empty
        };
        self.write(ChartWrite::AddLine { side, head })
    }

    /// What the chart leaves out, for the line under its table.
    #[must_use]
    pub fn left_out(&self) -> Option<String> {
        let chart = &*self.chart;
        let at = chart.unread.as_ref()?;
        let row = chart.rows.iter().position(|row| *row == at.row)?;
        let column = chart.columns.iter().position(|one| *one == at.column)?;
        let cell = chart.cells.get(row)?.get(column)?;
        let text = chart_cell_text(cell, None, &chart.forms)?;
        Some(trf!(
            "\u{201c}{text}\u{201d} is no number, so its point is missing.",
            text = text.as_str()
        ))
    }
}

/// The kind of the selected chart, which heads its panel.
pub const CHART: StaticKey<PanelSections> = StaticKey::new("toile.chart");
/// The table of values of the chart.
pub const CHART_VALUES: StaticKey<PanelSections> = StaticKey::new("toile.chart_values");
/// The title, the legend, the labels and the marks of the chart.
pub const CHART_LOOK: StaticKey<PanelSections> = StaticKey::new("toile.chart_look");
/// The axes of the chart.
pub const CHART_AXES: StaticKey<PanelSections> = StaticKey::new("toile.chart_axes");
/// What a screen reader says of the chart.
pub const CHART_SAID: StaticKey<PanelSections> = StaticKey::new("toile.chart_said");

/// The sections over a chart, in their order.
pub const CHART_SECTIONS: [StaticKey<PanelSections>; 5] =
    [CHART, CHART_VALUES, CHART_LOOK, CHART_AXES, CHART_SAID];

/// The kind of a chart.
pub const CHART_KIND: StaticKey<Properties> = StaticKey::new("toile.chart.kind");
/// Whether the series stand apart or on top of each other.
pub const CHART_STACKING: StaticKey<Properties> = StaticKey::new("toile.chart.stacking");
/// The table of values.
pub const CHART_TABLE: StaticKey<Properties> = StaticKey::new("toile.chart.table");
/// Which side of the table the series stand on.
pub const CHART_SWITCH: StaticKey<Properties> = StaticKey::new("toile.chart.switch");
/// The series of a chart: their colours and their order.
pub const CHART_SERIES: StaticKey<Properties> = StaticKey::new("toile.chart.series");
/// How a line crosses an empty cell.
pub const CHART_EMPTY: StaticKey<Properties> = StaticKey::new("toile.chart.empty");
/// The title of a chart.
pub const CHART_TITLE: StaticKey<Properties> = StaticKey::new("toile.chart.title");
/// Where the legend of a chart stands.
pub const CHART_LEGEND: StaticKey<Properties> = StaticKey::new("toile.chart.legend");
/// The figure each mark of a chart shows.
pub const CHART_LABELS: StaticKey<Properties> = StaticKey::new("toile.chart.labels");
/// The gap between the bars.
pub const CHART_GAP: StaticKey<Properties> = StaticKey::new("toile.chart.gap");
/// The dots on the points of each line.
pub const CHART_MARKERS: StaticKey<Properties> = StaticKey::new("toile.chart.markers");
/// Lines drawn as curves.
pub const CHART_SMOOTH: StaticKey<Properties> = StaticKey::new("toile.chart.smooth");
/// The title, the ends and the step of an axis.
pub const CHART_AXIS: StaticKey<Properties> = StaticKey::new("toile.chart.axis");
/// The number format of the figures of an axis.
pub const CHART_AXIS_FORMAT: StaticKey<Properties> = StaticKey::new("toile.chart.axis_format");
/// The lines behind the marks.
pub const CHART_GRID: StaticKey<Properties> = StaticKey::new("toile.chart.grid");
/// Days that stand at their true intervals.
pub const CHART_DAYS: StaticKey<Properties> = StaticKey::new("toile.chart.days");
/// The end horizontal bars start from.
pub const CHART_ORDER: StaticKey<Properties> = StaticKey::new("toile.chart.order");
/// The words a screen reader says in place of the ones Ambre builds.
pub const CHART_DESCRIPTION: StaticKey<Properties> = StaticKey::new("toile.chart.description");

/// The controls every chart shares, under the ids of Toile.
pub const CHART_IDS: ChartIds = ChartIds {
    kind_section: CHART,
    data_section: CHART_VALUES,
    look_section: CHART_LOOK,
    axes_section: CHART_AXES,
    said_section: CHART_SAID,
    kind: CHART_KIND,
    stacking: CHART_STACKING,
    series: CHART_SERIES,
    empty: CHART_EMPTY,
    title: CHART_TITLE,
    legend: CHART_LEGEND,
    labels: CHART_LABELS,
    gap: CHART_GAP,
    markers: CHART_MARKERS,
    smooth: CHART_SMOOTH,
    axis: CHART_AXIS,
    axis_format: CHART_AXIS_FORMAT,
    grid: CHART_GRID,
    days: CHART_DAYS,
    order: CHART_ORDER,
    description: CHART_DESCRIPTION,
    properties: super::panel::PROPERTIES,
};

/// The unit tests of this module.
#[cfg(test)]
#[path = "chart_panel_tests.rs"]
mod tests;
