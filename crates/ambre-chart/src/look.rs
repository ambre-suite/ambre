//! What the user chose for a chart (`ambre-spec-charts.md` section 3).
//!
//! Each field answers its default when the document holds no key for it, so an
//! application stores one key per field that differs (`CHART-004`).

use ambre_client_core::CellFloat;
use ambre_core::index::Pos;
use ambre_core::{Bounded, Bounds, Defaulted, Free, Refusal, Rgb, Validated};
use serde::{Deserialize, Serialize};

/// A text of a chart: a title, a label, the name of a series. A person writes
/// it with no rule, so a log never prints it.
pub enum ChartText {}

impl Free for ChartText {}

/// How a chart draws its values (`CHART-007`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChartKind {
    #[default]
    Columns,
    Bars,
    Lines,
    Area,
    Pie,
    Doughnut,
    Scatter,
    Combined,
}

impl ChartKind {
    /// Every kind, in the order the panel shows them.
    pub const ALL: [Self; 8] = [
        Self::Columns,
        Self::Bars,
        Self::Lines,
        Self::Area,
        Self::Pie,
        Self::Doughnut,
        Self::Scatter,
        Self::Combined,
    ];

    /// Whether the kind draws one series as the slices of a disc.
    #[must_use]
    pub const fn is_round(self) -> bool {
        matches!(self, Self::Pie | Self::Doughnut)
    }

    /// Whether the kind can stack its series.
    #[must_use]
    pub const fn stacks(self) -> bool {
        matches!(self, Self::Columns | Self::Bars | Self::Area)
    }
}

/// How the series of a chart share a place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Stacking {
    #[default]
    Apart,
    /// Each series starts where the one before it ends (`CHART-008`).
    Stacked,
    /// Stacked, each value drawn as its share of the place (`CHART-009`).
    Full,
}

/// Where the legend stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LegendPlace {
    Hidden,
    #[default]
    Below,
    Right,
}

/// What stands beside each mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ValueLabels {
    Hidden,
    Value,
    Percentage,
}

/// How an empty cell draws (`CHART-015`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EmptyCells {
    #[default]
    Gap,
    Zero,
    Joined,
}

/// Whether an axis draws its grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GridLines {
    #[default]
    Shown,
    Hidden,
}

/// Whether a line marks each of its points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MarkerDots {
    #[default]
    Shown,
    Hidden,
}

/// Whether a line bends between its points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Smoothing {
    #[default]
    Straight,
    Smooth,
}

/// The axis a series reads against (`CHART-010`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AxisSide {
    #[default]
    Main,
    Second,
}

/// The kind of one series in a combined chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SeriesShape {
    Columns,
    Line,
    Area,
}

/// The share of a place its bars leave empty, in hundredths.
pub enum BarGap {}

impl Bounds for BarGap {
    type Repr = u8;
    const MIN: u8 = 0;
    const MAX: u8 = 90;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("BarGap");
    const REFUSAL: Refusal = Refusal::new("", " is not a gap from 0 to 90 %");
}

impl Defaulted for BarGap {
    const DEFAULT: Bounded<Self> = Bounded::<Self>::of_u8::<30>();
}

/// A line of the range as a series, counted with the hidden ones. Its colour
/// follows this slot, so it stays when another series goes (`CHART-023`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeriesSlot {}

impl ambre_core::index::Axis for SeriesSlot {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SeriesSlot");
}

/// The series a chart shows, in its order, the hidden ones left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShownSeries {}

impl ambre_core::index::Axis for ShownSeries {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ShownSeries");
}

/// The order of the labels of horizontal bars. Excel starts at the foot, and
/// an imported chart keeps that order (`CHART-052`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BarOrder {
    #[default]
    FromTop,
    FromFoot,
}

/// What the user set on one axis. `None` is the automatic choice.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AxisLook {
    pub title: Option<Validated<ChartText>>,
    pub lowest: Option<Bounded<CellFloat>>,
    pub highest: Option<Bounded<CellFloat>>,
    pub step: Option<Bounded<CellFloat>>,
    pub grid: GridLines,
}

/// What the user set on the whole chart.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ChartLook {
    pub kind: ChartKind,
    pub stacking: Stacking,
    pub title: Option<Validated<ChartText>>,
    pub legend: LegendPlace,
    /// `None` is the default of the kind: percentages in a pie, none elsewhere.
    pub labels: Option<ValueLabels>,
    pub empty: EmptyCells,
    pub gap: Bounded<BarGap>,
    /// Read in horizontal bars alone.
    pub order: BarOrder,
    /// The axis of the labels, or of the X of a scatter.
    pub across: AxisLook,
    pub main: AxisLook,
    pub second: AxisLook,
}

impl ChartLook {
    /// The stacking the kind can draw.
    #[must_use]
    pub const fn drawn_stacking(&self) -> Stacking {
        if self.kind.stacks() {
            self.stacking
        } else {
            Stacking::Apart
        }
    }

    /// The labels the chart shows.
    #[must_use]
    pub fn drawn_labels(&self) -> ValueLabels {
        self.labels.unwrap_or(if self.kind.is_round() {
            ValueLabels::Percentage
        } else {
            ValueLabels::Hidden
        })
    }

    /// The settings of the axis `side`.
    #[must_use]
    pub const fn axis(&self, side: AxisSide) -> &AxisLook {
        match side {
            AxisSide::Main => &self.main,
            AxisSide::Second => &self.second,
        }
    }
}

/// What the user set on one series.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeriesLook {
    /// `None` is a slot of the theme, resolved at the paint.
    pub colour: Option<Rgb>,
    /// Read in a combined chart alone. `None` follows [`shape_of`].
    pub shape: Option<SeriesShape>,
    pub side: AxisSide,
    pub markers: MarkerDots,
    pub smoothing: Smoothing,
}

/// The shape of the series at `at` in a combined chart.
///
/// A series that names none draws columns. When no series names one, the last
/// draws a line, so a combined chart is never plain columns.
#[must_use]
pub fn shape_of(looks: &[SeriesLook], at: Pos<ShownSeries>) -> SeriesShape {
    let named = looks.get(at.to_usize()).and_then(|look| look.shape);
    let last = looks.len() > 1 && at.to_usize() + 1 == looks.len();
    named.unwrap_or(if last && looks.iter().all(|look| look.shape.is_none()) {
        SeriesShape::Line
    } else {
        SeriesShape::Columns
    })
}
