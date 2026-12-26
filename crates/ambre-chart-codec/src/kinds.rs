//! The kinds the series of a file draw with, joined into one kind of Ambre.
//!
//! A file holds a kind per group of series: the columns, then the lines drawn
//! over them. Ambre holds one kind, and a shape per series in a combined
//! chart.

use ambre_chart::{BarGap, ChartKind, ChartLoss, SeriesShape, Stacking};
use ambre_core::Bounded;

use crate::losses::Losses;

/// The kind of one group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GroupKind {
    Columns,
    Bars,
    Lines,
    Area,
    Pie,
    Doughnut,
    Scatter,
}

impl GroupKind {
    /// The shape of its series in a combined chart.
    pub(crate) const fn shape(self) -> SeriesShape {
        match self {
            Self::Lines => SeriesShape::Line,
            Self::Area => SeriesShape::Area,
            _ => SeriesShape::Columns,
        }
    }

    const fn combines(self) -> bool {
        matches!(self, Self::Columns | Self::Lines | Self::Area)
    }
}

/// The kind that draws every group, or `None` when no kind of Ambre does.
pub(crate) fn join(
    groups: &[(GroupKind, Stacking)],
    losses: &mut Losses,
) -> Option<(ChartKind, Stacking)> {
    let (first, stacking) = *groups.first()?;
    let kind = match first {
        // Several scatters differ by their axis alone.
        GroupKind::Scatter if groups.iter().all(|(kind, _)| *kind == first) => ChartKind::Scatter,
        _ if groups.len() > 1 => {
            if !groups.iter().all(|(kind, _)| kind.combines()) {
                return None;
            }
            if groups.iter().any(|(_, of)| *of != Stacking::Apart) {
                losses.meet(ChartLoss::CombinedStack);
            }
            return Some((ChartKind::Combined, Stacking::Apart));
        }
        GroupKind::Columns => ChartKind::Columns,
        GroupKind::Bars => ChartKind::Bars,
        GroupKind::Lines if stacking == Stacking::Apart => ChartKind::Lines,
        GroupKind::Lines => {
            losses.meet(ChartLoss::StackedLines);
            ChartKind::Area
        }
        GroupKind::Area => ChartKind::Area,
        GroupKind::Pie => ChartKind::Pie,
        GroupKind::Doughnut => ChartKind::Doughnut,
        GroupKind::Scatter => ChartKind::Scatter,
    };
    Some((kind, stacking))
}

/// The bars that stand side by side at one place.
pub(crate) fn abreast(stacking: Stacking, series: usize) -> f64 {
    match stacking {
        Stacking::Apart => series.max(1) as f64,
        Stacking::Stacked | Stacking::Full => 1.0,
    }
}

/// The gap of a file, `wide` hundredths of one bar, as a share of the place
/// that holds `bars` of them. `None` is the 150 a file leaves unsaid.
pub(crate) fn gap_of(wide: Option<f64>, bars: f64) -> Bounded<BarGap> {
    let wide = wide.unwrap_or(150.0).clamp(0.0, 500.0);
    let share = 100.0 * wide / (wide + 100.0 * bars);
    // At most 90, since the format holds no gap past five bars.
    Bounded::new(share.round() as u8).unwrap_or_default()
}

/// The reverse of [`gap_of`].
pub(crate) fn wide_of(gap: Bounded<BarGap>, bars: f64) -> f64 {
    let share = f64::from(gap.get());
    (100.0 * bars * share / (100.0 - share)).min(500.0)
}
