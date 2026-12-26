//! The charts whose series share their places: where each place stands, and
//! the marks of each series.

use ambre_client_core::CellFloat;
use ambre_core::index::{Axis, Len, Pos};
use ambre_core::{Bounded, Px, Surface};

use super::drawing::{Drawing, DrawnSeries, Mark};
use super::levels::{Level, Levels};
use super::{line, marks};
use crate::look::{
    AxisSide, ChartKind, ChartLook, EmptyCells, SeriesLook, SeriesShape, ShownSeries, Stacking,
    shape_of,
};
use crate::scale::Extent;
use crate::table::{Across, ChartCell, ChartTable, Place, finite};

/// The pixel columns a chart covers: the grid its points are kept on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum PixelColumn {}

impl Axis for PixelColumn {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PixelColumn");
}

/// The columns of a length of the screen, held between one pixel and a wide
/// wall.
pub(super) fn columns_over(length: Px<Surface>) -> Len<PixelColumn> {
    Len::of(length.get().clamp(1.0, 16_384.0) as usize)
}

/// The column of `columns` where `across` falls between the ends of `extent`.
pub(super) fn column_at(
    columns: Len<PixelColumn>,
    across: Bounded<CellFloat>,
    extent: Extent,
) -> Pos<PixelColumn> {
    let low = extent.lowest().get();
    let part = (across.get() - low) / (extent.highest().get() - low);
    if part.is_finite() {
        Pos::from_usize((part * f64::from(columns.get())) as usize).within(columns)
    } else {
        Pos::ZERO
    }
}

/// The places in the order they stand, each with where it stands.
pub(super) fn stands(table: &ChartTable<'_>) -> Vec<(Pos<Place>, Bounded<CellFloat>)> {
    let places = table.places.to_usize();
    match table.across {
        Across::Dates(days) => {
            let mut stands: Vec<_> = days
                .iter()
                .take(places)
                .enumerate()
                .filter_map(|(at, day)| Some((Pos::from_usize(at), (*day)?)))
                .collect();
            stands.sort_by(|a, b| a.1.get().total_cmp(&b.1.get()));
            stands
        }
        Across::Labels | Across::Numbers(_) => (0..places)
            .filter_map(|at| Some((Pos::from_usize(at), finite(at as f64)?)))
            .collect(),
    }
}

/// The charts whose series share their places: columns, bars, lines, areas
/// and the combined chart.
pub(super) fn along_places(
    table: &ChartTable<'_>,
    look: &ChartLook,
    width: Len<PixelColumn>,
    drawing: &mut Drawing,
) {
    let stands = stands(table);
    let (Some(first), Some(last)) = (stands.first(), stands.last()) else {
        return;
    };
    let ends = Extent::at(first.1).holding(last.1);
    if matches!(table.across, Across::Dates(_)) {
        drawing.across = Some(ends);
    }
    let looks: Vec<SeriesLook> = table.series.iter().map(|series| series.look).collect();
    let shape = |at: Pos<ShownSeries>| match look.kind {
        ChartKind::Lines => SeriesShape::Line,
        ChartKind::Area => SeriesShape::Area,
        ChartKind::Combined => shape_of(&looks, at),
        _ => SeriesShape::Columns,
    };
    let stacking = look.drawn_stacking();
    let levels = Levels::of(table, look.empty, stacking, shape(Pos::ZERO));
    for (at, series) in table.series.iter().enumerate() {
        let at = Pos::from_usize(at);
        let shape = shape(at);
        let side = if look.kind == ChartKind::Combined {
            series.look.side
        } else {
            AxisSide::Main
        };
        let runs = runs_of(&stands, look.empty, |place| levels.at(at, place));
        let held = Extent::of(runs.iter().flatten().flat_map(|mark| [mark.from, mark.to]));
        let axis = match side {
            AxisSide::Main => &mut drawing.main,
            AxisSide::Second => &mut drawing.second,
        };
        *axis = match (*axis, held) {
            (Some(axis), Some(held)) => Some(axis.holding(held.lowest()).holding(held.highest())),
            (axis, held) => axis.or(held),
        };
        let bucket = |mark: &Mark| column_at(width, mark.across, ends);
        let (runs, floor) = match shape {
            // The bars are reduced together, below.
            SeriesShape::Columns => (runs, Vec::new()),
            SeriesShape::Line => (line::thin(&runs, bucket, |mark| mark.to), Vec::new()),
            SeriesShape::Area => (
                line::thin(&runs, bucket, |mark| mark.to),
                if stacking == Stacking::Apart {
                    Vec::new()
                } else {
                    line::thin(&runs, bucket, |mark| mark.from)
                },
            ),
        };
        drawing.series.push(DrawnSeries {
            name: series.name.clone(),
            slot: series.slot,
            look: SeriesLook {
                side,
                ..series.look
            },
            shape,
            runs,
            floor,
        });
    }
    marks::bars(
        drawing,
        stacking,
        Len::of(stands.len()),
        |mark| column_at(width, mark.across, ends),
        width,
    );
}

/// The marks of one series, cut in runs at each gap.
fn runs_of(
    stands: &[(Pos<Place>, Bounded<CellFloat>)],
    empty: EmptyCells,
    level: impl Fn(Pos<Place>) -> Option<Level>,
) -> Vec<Vec<Mark>> {
    let mut runs = Vec::new();
    let mut run = Vec::new();
    for &(at, across) in stands {
        match level(at) {
            Some(level) => run.push(Mark {
                place: at,
                across,
                from: level.from,
                to: level.to,
                value: level.value,
                share: level.share,
            }),
            None if empty != EmptyCells::Joined && !run.is_empty() => {
                runs.push(std::mem::take(&mut run));
            }
            None => {}
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    runs
}

/// The number a cell draws, under the choice for an empty one.
pub(super) fn drawn(cell: Option<&ChartCell>, empty: EmptyCells) -> Option<Bounded<CellFloat>> {
    match cell? {
        ChartCell::Number(value) => Some(*value),
        ChartCell::Empty if empty == EmptyCells::Zero => finite(0.0),
        ChartCell::Empty | ChartCell::Unreadable => None,
    }
}
