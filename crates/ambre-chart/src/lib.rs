//! The charts Ambre draws, in a sheet and on a board
//! (`1-Foundations/ambre-spec-charts.md`).
//!
//! The Logic thread hands a [`ChartTable`] to [`reduce`], which answers a
//! [`Drawing`] the size of the screen. The UI thread lays it out once with
//! [`Laid::of`], then paints it at each frame. A PDF takes the same two steps.
//!
//! This crate reaches no CRDT, no GPU and no application (`CHART-001`).

#![forbid(unsafe_code)]

/// What the user chose: the kind, the axes, the legend and each series.
mod look;
pub use look::{
    AxisLook, AxisSide, BarGap, BarOrder, ChartKind, ChartLook, ChartText, EmptyCells, GridLines,
    LegendPlace, MarkerDots, SeriesLook, SeriesShape, SeriesSlot, ShownSeries, Smoothing, Stacking,
    ValueLabels, shape_of,
};

/// The values a chart reads, before the reduction.
mod table;
pub use table::{Across, ChartCell, ChartSeries, ChartTable, Place};

/// What places the points from left to right.
mod across;
pub use across::{AcrossValues, LabelDays, across_values, placing};

/// The series, as the panel lists and changes them.
mod series;
pub use series::{SeriesChange, SeriesIn, SeriesShown, SeriesView};

/// The scale of an axis and its ticks.
mod scale;
pub use scale::{Baseline, Extent, ValueScale};

/// The kind Ambre proposes for a range.
mod propose;
pub use propose::{FigureUnit, FirstColumn, Proposal, RangeShape, propose};

/// The values of a chart brought down to what its pixels can show.
mod reduce;
pub use reduce::{
    Blank, Crowding, Drawing, DrawnSeries, Mark, PLACES_OF_A_PIE, PeakAt, PlaceLabel, reduce,
};

/// What a screen reader says of a chart.
mod summary;
pub use summary::{Peak, Summary, summary};

/// A chart as an office file holds it.
mod file;
pub use file::{
    AxisFormats, ChartLoss, CitedRange, FileAcross, FileCell, FileCells, FileChart, FileSeries,
    ForeignKind, FormatCode, Perspective, Solid, SolidAngles, SolidBar, SolidDepth, SolidGap,
    SolidHeight, Tilt, Turn,
};

/// The settings of a chart, each with its key and its stored value.
mod setting;
pub use setting::{
    AxisRole, AxisSetting, ChartChoices, ChartKey, ChartSetting, SeriesKey, SeriesSetting, Stored,
};

/// The one painter of a chart, for the screen and for the PDF.
#[cfg(feature = "paint")]
mod paint;
#[cfg(feature = "paint")]
pub use paint::{
    ChartInks, ChartPage, ChartWords, FigureOf, Hit, Laid, MarkTip, MarkWords, Shaper,
};
