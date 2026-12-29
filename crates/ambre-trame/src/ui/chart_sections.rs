//! The sections of the panel over a selected chart, and what each control sets
//! (`features/ambre-spec-trame-sheet-charts.md` section 4).

use ambre_chart_panel::ChartIds;
use ambre_core::{PanelSections, Properties, StaticKey};

/// The kind of the selected chart, which heads its panel (`TRAME-UI-332`).
pub const CHART: StaticKey<PanelSections> = StaticKey::new("trame.chart");
/// The cells and the series of the chart.
pub const CHART_DATA: StaticKey<PanelSections> = StaticKey::new("trame.chart_data");
/// The title, the legend, the labels and the marks of the chart.
pub const CHART_LOOK: StaticKey<PanelSections> = StaticKey::new("trame.chart_look");
/// The axes of the chart.
pub const CHART_AXES: StaticKey<PanelSections> = StaticKey::new("trame.chart_axes");
/// What a screen reader says of the chart.
pub const CHART_SAID: StaticKey<PanelSections> = StaticKey::new("trame.chart_said");

/// The kind of a chart.
pub const CHART_KIND: StaticKey<Properties> = StaticKey::new("trame.chart.kind");
/// Whether the series stand apart or on top of each other.
pub const CHART_STACKING: StaticKey<Properties> = StaticKey::new("trame.chart.stacking");
/// The cells a chart reads.
pub const CHART_RANGE: StaticKey<Properties> = StaticKey::new("trame.chart.range");
/// The series of a chart: their colours, their order and which ones show.
pub const CHART_SERIES: StaticKey<Properties> = StaticKey::new("trame.chart.series");
/// How a line crosses an empty cell.
pub const CHART_EMPTY: StaticKey<Properties> = StaticKey::new("trame.chart.empty");
/// The title of a chart.
pub const CHART_TITLE: StaticKey<Properties> = StaticKey::new("trame.chart.title");
/// Where the legend of a chart stands.
pub const CHART_LEGEND: StaticKey<Properties> = StaticKey::new("trame.chart.legend");
/// The figure each mark of a chart shows.
pub const CHART_LABELS: StaticKey<Properties> = StaticKey::new("trame.chart.labels");
/// The gap between the bars.
pub const CHART_GAP: StaticKey<Properties> = StaticKey::new("trame.chart.gap");
/// The dots on the points of each line.
pub const CHART_MARKERS: StaticKey<Properties> = StaticKey::new("trame.chart.markers");
/// Lines drawn as curves.
pub const CHART_SMOOTH: StaticKey<Properties> = StaticKey::new("trame.chart.smooth");
/// The title, the ends and the step of an axis.
pub const CHART_AXIS: StaticKey<Properties> = StaticKey::new("trame.chart.axis");
/// The number format of the figures of an axis.
pub const CHART_AXIS_FORMAT: StaticKey<Properties> = StaticKey::new("trame.chart.axis_format");
/// The lines behind the marks.
pub const CHART_GRID: StaticKey<Properties> = StaticKey::new("trame.chart.grid");
/// Days that stand at their true intervals.
pub const CHART_DAYS: StaticKey<Properties> = StaticKey::new("trame.chart.days");
/// The end horizontal bars start from.
pub const CHART_ORDER: StaticKey<Properties> = StaticKey::new("trame.chart.order");
/// The words a screen reader says in place of the ones Ambre builds.
pub const CHART_DESCRIPTION: StaticKey<Properties> = StaticKey::new("trame.chart.description");

/// The controls every chart shares, under the ids of Trame.
pub const CHART_IDS: ChartIds = ChartIds {
    kind_section: CHART,
    data_section: CHART_DATA,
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
