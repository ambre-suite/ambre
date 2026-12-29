//! The one door of the reduction, and what every kind shares: the labels and
//! the peaks.

use ambre_client_core::CellFloat;
use ambre_core::index::{Len, Pos};
use ambre_core::{Bounded, Px, Size, Surface, Validated};

use super::drawing::{Drawing, PeakAt, PlaceLabel};
use super::marks;
use super::places::{along_places, columns_over, drawn, stands};
use crate::look::{ChartKind, ChartLook, ChartText};
use crate::table::{Across, ChartTable, Place};

/// The labels a chart can use per hundred pixels, with room to spare.
const LABELS_PER_HUNDRED: usize = 10;

/// Reduce `table` for a chart of `size` pixels. `label` reads the label of one
/// place, and is called for the places the painter may name.
pub fn reduce(
    table: &ChartTable<'_>,
    look: &ChartLook,
    size: Size<Px<Surface>>,
    mut label: impl FnMut(Pos<Place>) -> Validated<ChartText>,
) -> Drawing {
    let width = columns_over(size.width);
    let mut drawing = Drawing {
        look: look.clone(),
        places: table.places,
        labels: Vec::new(),
        across: None,
        main: None,
        second: None,
        series: Vec::new(),
        crowding: None,
        spacing: Len::ONE,
        highest: None,
        lowest: None,
    };
    (drawing.highest, drawing.lowest) = peaks(table, look);
    if look.kind.is_round() {
        marks::slices(table, &mut drawing);
    } else if look.kind == ChartKind::Scatter {
        marks::dots(table, size, &mut drawing);
    } else {
        along_places(table, look, width, &mut drawing);
    }
    if !matches!(table.across, Across::Numbers(_)) {
        let stands = stands(table);
        let most = (width.to_usize() * LABELS_PER_HUNDRED / 100).max(LABELS_PER_HUNDRED);
        drawing.spacing = Len::of(stands.len().div_ceil(most).max(1));
        drawing.labels = labels_of(&drawing, stands, &mut label);
    }
    drawing
}

/// The highest and the lowest value the chart reads, the first of equals.
fn peaks(table: &ChartTable<'_>, look: &ChartLook) -> (Option<PeakAt>, Option<PeakAt>) {
    let read = match look.kind {
        ChartKind::Pie => 1,
        _ => usize::MAX,
    };
    let mut ends: Option<[(usize, usize, Bounded<CellFloat>); 2]> = None;
    for (of, series) in table.series.iter().enumerate().take(read) {
        let cells = series.cells.iter().take(table.places.to_usize());
        for (at, cell) in cells.enumerate() {
            let Some(value) = drawn(Some(cell), look.empty) else {
                continue;
            };
            let here = (of, at, value);
            let [high, low] = ends.get_or_insert([here; 2]);
            if value.get() > high.2.get() {
                *high = here;
            }
            if value.get() < low.2.get() {
                *low = here;
            }
        }
    }
    let peak = |(of, at, value): (usize, usize, Bounded<CellFloat>)| {
        table.series.get(of).map(|series| PeakAt {
            series: series.name.clone(),
            place: Pos::from_usize(at),
            value,
        })
    };
    ends.map_or((None, None), |[high, low]| (peak(high), peak(low)))
}

/// The labels of the marks kept, of the peaks, and of places at equal
/// distances, in order.
fn labels_of(
    drawing: &Drawing,
    stands: Vec<(Pos<Place>, Bounded<CellFloat>)>,
    label: &mut impl FnMut(Pos<Place>) -> Validated<ChartText>,
) -> Vec<PlaceLabel> {
    let mut named = vec![false; drawing.places.to_usize()];
    let kept = drawing.series.iter().flat_map(|series| &series.runs);
    let kept = kept.flatten().map(|mark| mark.place);
    let peaks = drawing.highest.iter().chain(&drawing.lowest);
    for place in kept.chain(peaks.map(|peak| peak.place)) {
        if let Some(named) = named.get_mut(place.to_usize()) {
            *named = true;
        }
    }
    let every = drawing.spacing.to_usize().max(1);
    stands
        .into_iter()
        .filter(|(at, _)| {
            at.to_usize() % every == 0 || named.get(at.to_usize()).copied().unwrap_or(false)
        })
        .map(|(place, across)| PlaceLabel {
            place,
            across,
            text: label(place),
        })
        .collect()
}
