//! A chart as a file holds it (`ambre-spec-charts.md` section 3, the files).
//!
//! The codec of Excel and PowerPoint, and that of OpenDocument, read a part
//! into this model and write one from it. Each application then maps the model
//! to its own keys, so no application reads a word of a file format.

use ambre_client_core::CellFloat;
use ambre_core::{Bounded, Bounds, Free, Refusal, Validated};
use serde::{Deserialize, Serialize};

use crate::look::{ChartLook, ChartText, SeriesLook};

/// A number format in the words of the file, as `0.0%`.
pub enum FormatCode {}

impl Free for FormatCode {}

/// A range of a sheet in the words of the file, as `Sheet1!$B$2:$B$9`. The
/// codec of the workbook parses it.
pub enum CitedRange {}

impl Free for CitedRange {}

/// One value a file keeps for a series.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FileCell {
    Empty,
    Number(Bounded<CellFloat>),
    /// A label, or a text among the numbers.
    Text(Validated<ChartText>),
}

/// The cells one part of a series reads: the range the file cites, and the
/// values it had when the file was saved. A deck cites no range.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FileCells {
    pub range: Option<Validated<CitedRange>>,
    pub cells: Vec<FileCell>,
}

impl FileCells {
    /// Whether the file names neither a range nor a value.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.range.is_none() && self.cells.is_empty()
    }
}

/// One series of the file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FileSeries {
    /// One cell, or none for a series with no name.
    pub name: FileCells,
    /// The labels, the days, or the X of a scatter.
    pub across: FileCells,
    pub values: FileCells,
    pub look: SeriesLook,
}

/// What places the points of a file from left to right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileAcross {
    #[default]
    Labels,
    /// An axis of dates at true intervals (`CHART-019`).
    Dates,
    Numbers,
}

/// The number format of each axis. `None` follows the cells.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AxisFormats {
    pub across: Option<Validated<FormatCode>>,
    pub main: Option<Validated<FormatCode>>,
    pub second: Option<Validated<FormatCode>>,
}

/// A chart of a file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FileChart {
    pub look: ChartLook,
    pub across: FileAcross,
    pub formats: AxisFormats,
    /// The settings of a 3D chart, which draws flat (`CHART-031`).
    pub solid: Option<Solid>,
    /// In the order the chart shows them.
    pub series: Vec<FileSeries>,
}

/// The 3D settings of a file. No painter reads them: they are kept so the
/// export writes the chart as 3D again (`CHART-033`). `None` is what the file
/// left unsaid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Solid {
    pub bars: SolidBar,
    pub tilt: Option<Bounded<Tilt>>,
    pub turn: Option<Bounded<Turn>>,
    pub perspective: Option<Bounded<Perspective>>,
    pub height: Option<Bounded<SolidHeight>>,
    pub depth: Option<Bounded<SolidDepth>>,
    pub gap: Option<Bounded<SolidGap>>,
    pub angles: SolidAngles,
}

/// The solid each bar of a 3D chart is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolidBar {
    #[default]
    Box,
    Cylinder,
    Cone,
    /// A cone cut where the longest one would end.
    ConeToMax,
    Pyramid,
    PyramidToMax,
}

/// Whether the axes of a 3D chart keep their right angles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolidAngles {
    #[default]
    Unsaid,
    Right,
    Free,
}

/// The bounds a file format sets on one 3D setting (ISO/IEC 29500-1, 21.2).
macro_rules! solid_bounds {
    ($(#[$doc:meta])* $name:ident, $repr:ty, $min:literal, $max:literal) => {
        $(#[$doc])*
        pub enum $name {}

        impl Bounds for $name {
            type Repr = $repr;
            const MIN: $repr = $min;
            const MAX: $repr = $max;
            const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
                ambre_core::StaticKey::new(stringify!($name));
            const REFUSAL: Refusal = Refusal::new("", " is outside what a 3D chart holds");
        }
    };
}

solid_bounds!(
    /// The turn around the horizontal axis, in degrees.
    Tilt,
    i16,
    -90,
    90
);
solid_bounds!(
    /// The turn around the vertical axis, in degrees.
    Turn,
    u16,
    0,
    360
);
solid_bounds!(
    /// The field of view, in half degrees.
    Perspective,
    u16,
    0,
    240
);
solid_bounds!(
    /// The height, in hundredths of the width.
    SolidHeight,
    u16,
    5,
    500
);
solid_bounds!(
    /// The depth, in hundredths of the width.
    SolidDepth,
    u16,
    20,
    2000
);
solid_bounds!(
    /// The space between two rows of bars, in hundredths of a bar.
    SolidGap,
    u16,
    0,
    500
);

/// A kind of chart Ambre does not draw, named in the report (`CHART-034`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ForeignKind {
    Bubble,
    Radar,
    Stock,
    Surface,
    /// Kinds that no chart of Ambre joins, as a pie over columns.
    Mixed,
    /// A kind Excel added in 2016 or later: histogram, waterfall, treemap.
    Later,
}

impl ForeignKind {
    /// The words the user reads for one of it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Bubble => "bubble chart",
            Self::Radar => "radar chart",
            Self::Stock => "stock chart",
            Self::Surface => "surface chart",
            Self::Mixed => "chart of mixed kinds",
            Self::Later => "chart of a newer kind",
        }
    }
}

/// A thing of a file chart that its Ambre chart lacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChartLoss {
    TrendLine,
    ErrorBars,
    /// Drop lines, high-low lines and up-down bars.
    DropLines,
    DataTable,
    LogScale,
    /// The colour of one point apart from its series.
    PointColour,
    /// A line stacked on another, drawn as a stacked area.
    StackedLines,
    /// The stack of a combined chart, whose series stand apart.
    CombinedStack,
    /// A pie of a pie, drawn as one pie.
    SplitPie,
    /// The rings of a doughnut past the first.
    OuterRings,
    /// The lines between the points of a scatter.
    ScatterLines,
    /// An axis that runs backwards.
    ReversedAxis,
    HiddenAxis,
    /// A legend on the left or at the top.
    LegendPlace,
    /// Labels on some series alone, or labels that hold a name.
    PartLabels,
    /// Labels on several levels. The innermost one stays.
    LabelLevels,
    /// A gradient, a pattern or a picture in a series.
    SeriesFill,
    /// Values past the bound of one series.
    LongSeries,
    /// The number format of an axis, which then follows its cells.
    AxisFormat,
    /// The angles a 3D chart is seen from.
    SolidView,
    /// Series that share no block of their sheet, drawn from the nearest one.
    Ranges,
}

impl ChartLoss {
    /// The words the user reads for one of it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::TrendLine => "trend line of a chart",
            Self::ErrorBars => "error bars of a chart",
            Self::DropLines => "drop lines of a chart",
            Self::DataTable => "data table of a chart",
            Self::LogScale => "logarithmic scale of a chart",
            Self::PointColour => "colour of one point of a chart",
            Self::StackedLines => "stacked lines of a chart",
            Self::CombinedStack => "stack of a combined chart",
            Self::SplitPie => "pie split in two",
            Self::OuterRings => "outer rings of a doughnut",
            Self::ScatterLines => "lines between the points of a scatter",
            Self::ReversedAxis => "reversed axis of a chart",
            Self::HiddenAxis => "hidden axis of a chart",
            Self::LegendPlace => "place of a chart legend",
            Self::PartLabels => "labels on a part of a chart",
            Self::LabelLevels => "labels of a chart on several levels",
            Self::SeriesFill => "pattern or gradient of a chart",
            Self::LongSeries => "values past the bound of a chart",
            Self::AxisFormat => "number format of a chart axis",
            Self::SolidView => "angles of a chart in three dimensions",
            Self::Ranges => "ranges of a chart",
        }
    }

    /// Whether the chart shows the nearest thing, rather than nothing.
    #[must_use]
    pub const fn is_approximated(self) -> bool {
        matches!(
            self,
            Self::StackedLines
                | Self::CombinedStack
                | Self::SplitPie
                | Self::ReversedAxis
                | Self::HiddenAxis
                | Self::Ranges
                | Self::LegendPlace
                | Self::PartLabels
                | Self::LabelLevels
                | Self::SeriesFill
        )
    }
}
