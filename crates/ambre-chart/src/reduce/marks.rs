//! The bars, the slices and the dots a chart keeps.

use ambre_client_core::CellFloat;
use std::collections::HashSet;

use ambre_core::index::{Len, Pos};
use ambre_core::{Bounded, Px, Size, Surface};

use super::drawing::{Crowding, Drawing, DrawnSeries, Mark};
use super::places::{PixelColumn, column_at, columns_over, drawn};
use crate::look::{AxisSide, ChartKind, SeriesShape, Stacking};
use crate::scale::Extent;
use crate::table::{Across, ChartSeries, ChartTable, Place, finite};

/// The slices a pie draws, at most: past it, the smallest are one slice
/// (`CHART-040`). A thirtieth of a turn is still ten pixels wide on the rim of
/// a chart of the default size.
pub const PLACES_OF_A_PIE: usize = 30;

/// The side of the square that keeps one dot of a scatter (`CHART-039`).
const DOT_GRAIN: f64 = 2.0;

/// Leave out the bars that are thinner than a pixel (`CHART-038`).
///
/// Apart, a pixel column keeps the true bar farthest above zero and the one
/// farthest below, on each axis. Stacked, it keeps one whole stack, the one of
/// the largest sum: half a stack would be a sum no place holds.
pub(super) fn bars(
    drawing: &mut Drawing,
    stacking: Stacking,
    places: Len<Place>,
    column: impl Fn(&Mark) -> Pos<PixelColumn>,
    width: Len<PixelColumn>,
) {
    let is_bars = |series: &DrawnSeries| series.shape == SeriesShape::Columns;
    let beside = match stacking {
        Stacking::Apart => drawing.series.iter().filter(|s| is_bars(s)).count(),
        Stacking::Stacked | Stacking::Full => 1,
    };
    let room = 1.0 - f64::from(drawing.look.gap.get()) / 100.0;
    if beside == 0 || f64::from(width.get()) * room >= f64::from(places.get()) * beside as f64 {
        return;
    }
    drawing.crowding = Some(Crowding::Bars);
    let marks = drawing
        .series
        .iter()
        .enumerate()
        .filter(|(_, s)| is_bars(s));
    let marks = marks.flat_map(|(at, series)| {
        series
            .runs
            .iter()
            .flatten()
            .map(move |mark| (at, series.look.side, mark))
    });
    let mut kept: HashSet<(usize, Pos<Place>)> = HashSet::new();
    if stacking == Stacking::Apart {
        let mut best = vec![[None::<(usize, Mark)>; 4]; width.to_usize()];
        for (at, side, mark) in marks {
            let below = usize::from(mark.to.get() < 0.0);
            let side = usize::from(side == AxisSide::Second);
            let held = best
                .get_mut(column(mark).to_usize())
                .and_then(|column| column.get_mut(2 * side + below));
            if let Some(held) = held
                && held.is_none_or(|(_, held)| mark.to.get().abs() > held.to.get().abs())
            {
                *held = Some((at, *mark));
            }
        }
        kept.extend(
            best.iter()
                .flatten()
                .flatten()
                .map(|(at, mark)| (*at, mark.place)),
        );
    } else {
        let mut sums = std::collections::HashMap::new();
        for (_, _, mark) in marks {
            let sum = sums.entry(mark.place).or_insert((column(mark), 0.0));
            sum.1 += (mark.to.get() - mark.from.get()).abs();
        }
        let mut best = vec![None::<(Pos<Place>, f64)>; width.to_usize()];
        for (place, (column, sum)) in sums {
            // The first place wins a tie, whatever the order of the map.
            if let Some(held) = best.get_mut(column.to_usize())
                && held.is_none_or(|(first, held)| sum > held || (sum == held && place < first))
            {
                *held = Some((place, sum));
            }
        }
        let series = 0..drawing.series.len();
        kept.extend(
            best.iter()
                .flatten()
                .flat_map(|(place, _)| series.clone().map(move |at| (at, *place))),
        );
    }
    for (at, series) in drawing.series.iter_mut().enumerate() {
        if series.shape == SeriesShape::Columns {
            for run in &mut series.runs {
                run.retain(|mark| kept.contains(&(at, mark.place)));
            }
            series.runs.retain(|run| !run.is_empty());
        }
    }
}

/// The slices of a pie, or of each ring of a doughnut: the values that lie
/// above zero (`CHART-016`). A pie draws its first series alone, and a
/// doughnut one ring per series, the first inside (`CHART-059`).
pub(super) fn slices(table: &ChartTable<'_>, drawing: &mut Drawing) {
    let rings = match drawing.look.kind {
        ChartKind::Doughnut => table.series.len(),
        _ => 1,
    };
    let empty = drawing.look.empty;
    let read = table.series.iter().take(rings).filter_map(|series| {
        let slices: Vec<_> = series
            .cells
            .iter()
            .take(table.places.to_usize())
            .enumerate()
            .filter_map(|(at, cell)| Some((Pos::from_usize(at), drawn(Some(cell), empty)?)))
            .filter(|(_, value)| value.get() > 0.0)
            .collect();
        // Halved, as the scale is: a sum of doubles may pass the largest one.
        let whole: f64 = slices.iter().map(|(_, value)| value.get() / 2.0).sum();
        let whole = finite(whole).filter(|whole| whole.get() > 0.0)?;
        Some(Ring {
            series,
            slices,
            whole,
        })
    });
    let rings: Vec<Ring<'_>> = read.collect();
    let named = named_places(&rings);
    let mut most_pooled = 0.0_f64;
    for ring in &rings {
        let share = |value: Bounded<CellFloat>| value.get() / 2.0 / ring.whole.get();
        let (kept, pooled): (Vec<_>, Vec<_>) =
            ring.slices.iter().partition(|(at, _)| named.contains(at));
        let mut from = 0.0;
        let run = kept
            .into_iter()
            .filter_map(|(at, value)| {
                let start = from;
                from += share(value);
                Some(Mark {
                    place: at,
                    across: finite(at.to_usize() as f64)?,
                    from: finite(start)?,
                    to: finite(from)?,
                    value,
                    share: finite(share(value))?,
                })
            })
            .collect();
        let pooled: f64 = pooled.iter().map(|(_, value)| share(*value)).sum();
        most_pooled = most_pooled.max(pooled);
        drawing.series.push(DrawnSeries {
            name: ring.series.name.clone(),
            slot: ring.series.slot,
            look: ring.series.look,
            shape: SeriesShape::Area,
            runs: vec![run],
            floor: Vec::new(),
        });
    }
    drawing.crowding = finite(most_pooled)
        .filter(|share| share.get() > 0.0)
        .map(|share| Crowding::Slices { share });
}

/// The values above zero of one ring, and half their sum.
struct Ring<'t> {
    series: &'t ChartSeries<'t>,
    slices: Vec<(Pos<Place>, Bounded<CellFloat>)>,
    whole: Bounded<CellFloat>,
}

/// The places each ring draws with a slice of their own. Past the bound, the
/// ones of the largest shares over every ring keep theirs (`CHART-040`). A
/// place then has a slice in each ring or in none.
fn named_places(rings: &[Ring<'_>]) -> HashSet<Pos<Place>> {
    let mut shares: std::collections::HashMap<Pos<Place>, f64> = std::collections::HashMap::new();
    for ring in rings {
        for (at, value) in &ring.slices {
            *shares.entry(*at).or_default() += value.get() / 2.0 / ring.whole.get();
        }
    }
    let mut places: Vec<_> = shares.into_iter().collect();
    if places.len() > PLACES_OF_A_PIE {
        // One slice stands for the pooled ones.
        places.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        places.truncate(PLACES_OF_A_PIE - 1);
    }
    places.into_iter().map(|(at, _)| at).collect()
}

/// The dots of a scatter: per series, the first of the range in each cell of
/// two pixels (`CHART-039`).
pub(super) fn dots(table: &ChartTable<'_>, size: Size<Px<Surface>>, drawing: &mut Drawing) {
    let empty = drawing.look.empty;
    let mut all: Vec<Vec<Mark>> = Vec::new();
    for series in &table.series {
        let points = series.cells.iter().take(table.places.to_usize());
        let points = points.enumerate().filter_map(|(at, cell)| {
            let value = drawn(Some(cell), empty)?;
            let across = match (series.own_across, table.across) {
                (Some(own), _) => (*own.get(at)?)?,
                (None, Across::Numbers(shared) | Across::Dates(shared)) => (*shared.get(at)?)?,
                // One column alone counts its points from one (`CHART-020`).
                (None, Across::Labels) => finite(at as f64 + 1.0)?,
            };
            Some(Mark {
                place: Pos::from_usize(at),
                across,
                from: value,
                to: value,
                value,
                share: finite(0.0)?,
            })
        });
        all.push(points.collect());
    }
    drawing.across = Extent::of(all.iter().flatten().map(|mark| mark.across));
    drawing.main = Extent::of(all.iter().flatten().map(|mark| mark.to));
    let (Some(wide), Some(tall)) = (drawing.across, drawing.main) else {
        return;
    };
    let columns = columns_over(Px::new(size.width.get() / DOT_GRAIN));
    let rows = columns_over(Px::new(size.height.get() / DOT_GRAIN));
    for (series, mut marks) in table.series.iter().zip(all) {
        let mut met = HashSet::new();
        marks.retain(|mark| {
            met.insert((
                column_at(columns, mark.across, wide),
                column_at(rows, mark.to, tall),
            ))
        });
        drawing.series.push(DrawnSeries {
            name: series.name.clone(),
            slot: series.slot,
            look: series.look,
            shape: SeriesShape::Line,
            runs: vec![marks],
            floor: Vec::new(),
        });
    }
}
