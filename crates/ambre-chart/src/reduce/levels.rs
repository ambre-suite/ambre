//! Where each value of a stack starts and ends, added point by point over
//! every point, before any is left out (`CHART-037`).

use super::places::drawn;
use crate::look::{EmptyCells, SeriesShape, ShownSeries, Stacking};
use crate::table::{ChartTable, Place, finite};
use ambre_client_core::CellFloat;
use ambre_core::Bounded;
use ambre_core::index::Pos;

/// One value and its place on the axis.
#[derive(Clone, Copy)]
pub(super) struct Level {
    pub(super) from: Bounded<CellFloat>,
    pub(super) to: Bounded<CellFloat>,
    pub(super) value: Bounded<CellFloat>,
    pub(super) share: Bounded<CellFloat>,
}

/// The levels of every series, one line per series.
pub(super) struct Levels(Vec<Vec<Option<Level>>>);

/// The ends of the stack so far at one place.
#[derive(Clone, Copy, Default)]
struct Ends {
    above: f64,
    below: f64,
    /// The sum of the sizes at the place, signs left out.
    sizes: f64,
}

impl Levels {
    pub(super) fn of(
        table: &ChartTable<'_>,
        empty: EmptyCells,
        stacking: Stacking,
        shape: SeriesShape,
    ) -> Self {
        let mut ends = vec![Ends::default(); table.places.to_usize()];
        for series in &table.series {
            for (end, cell) in ends.iter_mut().zip(series.cells) {
                end.sizes += drawn(Some(cell), empty).map_or(0.0, |value| value.get().abs());
            }
        }
        Self(
            table
                .series
                .iter()
                .map(|series| {
                    ends.iter_mut()
                        .enumerate()
                        .map(|(at, end)| {
                            let value = drawn(series.cells.get(at), empty)?;
                            level(value, end, stacking, shape)
                        })
                        .collect()
                })
                .collect(),
        )
    }

    pub(super) fn at(&self, series: Pos<ShownSeries>, place: Pos<Place>) -> Option<Level> {
        *self.0.get(series.to_usize())?.get(place.to_usize())?
    }
}

/// The level of `value`, which moves the ends of its place when the chart
/// stacks. Bars add up on each side of zero (`CHART-008`). The edge of an area
/// is one line, so its values add up with their sign.
fn level(
    value: Bounded<CellFloat>,
    end: &mut Ends,
    stacking: Stacking,
    shape: SeriesShape,
) -> Option<Level> {
    let size = value.get();
    let share = if end.sizes > 0.0 {
        size / end.sizes
    } else {
        0.0
    };
    let (from, to) = match stacking {
        Stacking::Apart => (0.0, size),
        Stacking::Stacked | Stacking::Full => {
            let grown = if stacking == Stacking::Full {
                share
            } else {
                size
            };
            let side = if grown < 0.0 && shape == SeriesShape::Columns {
                &mut end.below
            } else {
                &mut end.above
            };
            let from = *side;
            *side += grown;
            (from, *side)
        }
    };
    Some(Level {
        from: finite(from)?,
        to: finite(to)?,
        value,
        share: finite(share)?,
    })
}
