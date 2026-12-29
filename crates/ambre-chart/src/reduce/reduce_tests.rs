//! The reductions, against the values they start from.

use ambre_client_core::CellFloat;
use ambre_core::index::{Len, Pos};
use ambre_core::{Bounded, Px, Size, Surface, Validated};

use super::{Blank, Crowding, Drawing, Mark, PLACES_OF_A_PIE, reduce};
use crate::look::{
    AxisSide, BarGap, ChartKind, ChartLook, ChartText, EmptyCells, SeriesLook, SeriesShape,
    Stacking,
};
use crate::summary::summary;
use crate::table::{Across, ChartCell, ChartSeries, ChartTable, Place, finite};

fn figure(value: f64) -> Bounded<CellFloat> {
    finite(value).expect("a finite number")
}

fn cells(values: &[f64]) -> Vec<ChartCell> {
    // NaN stands for an empty cell, and an infinity for a text.
    let cell = |value: &f64| match value {
        value if value.is_nan() => ChartCell::Empty,
        value => finite(*value).map_or(ChartCell::Unreadable, ChartCell::Number),
    };
    values.iter().map(cell).collect()
}

fn look(kind: ChartKind) -> ChartLook {
    ChartLook {
        kind,
        ..ChartLook::default()
    }
}

fn size() -> Size<Px<Surface>> {
    Size::new(Px::new(400.0), Px::new(270.0))
}

fn drawing(look: &ChartLook, across: Across<'_>, series: &[Vec<ChartCell>]) -> Drawing {
    let looks = vec![SeriesLook::default(); series.len()];
    drawing_of(look, across, series, &looks)
}

fn drawing_of(
    look: &ChartLook,
    across: Across<'_>,
    series: &[Vec<ChartCell>],
    looks: &[SeriesLook],
) -> Drawing {
    let series: Vec<ChartSeries<'_>> = series
        .iter()
        .zip(looks)
        .enumerate()
        .map(|(at, (cells, look))| ChartSeries {
            name: Validated::new(format!("Series {at}")),
            slot: Pos::from_usize(at),
            look: *look,
            cells,
            own_across: None,
        })
        .collect();
    let table = ChartTable {
        places: Len::of(series.first().map_or(0, |series| series.cells.len())),
        across,
        series,
    };
    reduce(&table, look, size(), |place| {
        Validated::<ChartText>::new(format!("L{}", place.get()))
    })
}

fn marks(drawing: &Drawing, series: usize) -> Vec<Mark> {
    drawing.series[series].runs.concat()
}

fn ends(drawing: &Drawing, series: usize) -> Vec<(f64, f64)> {
    let marks = marks(drawing, series);
    marks.iter().map(|m| (m.from.get(), m.to.get())).collect()
}

/// `CHART-008`: a stack of columns grows on each side of zero.
#[test]
fn a_stacked_column_starts_where_its_side_ends() {
    let mut look = look(ChartKind::Columns);
    look.stacking = Stacking::Stacked;
    let series = [
        cells(&[2.0, -1.0]),
        cells(&[3.0, 4.0]),
        cells(&[-5.0, -6.0]),
    ];
    let drawn = drawing(&look, Across::Labels, &series);
    assert_eq!(ends(&drawn, 0), [(0.0, 2.0), (0.0, -1.0)]);
    assert_eq!(ends(&drawn, 1), [(2.0, 5.0), (0.0, 4.0)]);
    assert_eq!(ends(&drawn, 2), [(0.0, -5.0), (-1.0, -7.0)]);
    let held = drawn.main.expect("an axis");
    assert_eq!((held.lowest().get(), held.highest().get()), (-7.0, 5.0));
}

/// `CHART-009`: a value takes its share of the sizes at its place.
#[test]
fn a_full_stack_draws_shares() {
    let mut look = look(ChartKind::Bars);
    look.stacking = Stacking::Full;
    let series = [cells(&[1.0, -2.0]), cells(&[3.0, 6.0])];
    let drawn = drawing(&look, Across::Labels, &series);
    assert_eq!(ends(&drawn, 0), [(0.0, 0.25), (0.0, -0.25)]);
    assert_eq!(ends(&drawn, 1), [(0.25, 1.0), (0.0, 0.75)]);
    assert_eq!(marks(&drawn, 1)[1].value.get(), 6.0);
}

/// `CHART-010`: each axis holds the values of its own series.
#[test]
fn a_combined_chart_reads_each_series_against_its_axis() {
    let looks = [
        SeriesLook::default(),
        SeriesLook {
            shape: Some(SeriesShape::Line),
            side: AxisSide::Second,
            ..SeriesLook::default()
        },
    ];
    let series = [cells(&[100.0, 200.0]), cells(&[0.1, 0.3])];
    let combined = look(ChartKind::Combined);
    let drawn = drawing_of(&combined, Across::Labels, &series, &looks);
    assert_eq!(drawn.main.map(|e| e.highest().get()), Some(200.0));
    assert_eq!(drawn.second.map(|e| e.highest().get()), Some(0.3));
    assert_eq!(drawn.series[1].shape, SeriesShape::Line);
    // Another kind has one axis, whatever the document holds.
    let drawn = drawing_of(&look(ChartKind::Lines), Across::Labels, &series, &looks);
    assert_eq!(drawn.second, None);
    // With no shape named, the last series is the line.
    let drawn = drawing(&combined, Across::Labels, &series);
    let shapes: Vec<_> = drawn.series.iter().map(|s| s.shape).collect();
    assert_eq!(shapes, [SeriesShape::Columns, SeriesShape::Line]);
}

/// `CHART-014`: a text is a missing point under each choice for empty cells.
#[test]
fn a_text_is_a_missing_point() {
    for empty in [EmptyCells::Gap, EmptyCells::Zero, EmptyCells::Joined] {
        let mut look = look(ChartKind::Columns);
        look.empty = empty;
        let series = [cells(&[1.0, f64::INFINITY, 3.0])];
        let drawn = drawing(&look, Across::Labels, &series);
        let places: Vec<_> = marks(&drawn, 0).iter().map(|m| m.place.get()).collect();
        assert_eq!(places, [0, 2], "{empty:?}");
    }
}

/// `CHART-015`: a gap cuts the line, a zero drops it, a join crosses.
#[test]
fn an_empty_cell_draws_as_the_chart_says() {
    let runs = |empty| {
        let mut look = look(ChartKind::Lines);
        look.empty = empty;
        let series = [cells(&[1.0, f64::NAN, 3.0])];
        let drawn = drawing(&look, Across::Labels, &series);
        let runs = drawn.series[0].runs.iter();
        runs.map(|run| run.iter().map(|m| m.value.get()).collect())
            .collect::<Vec<Vec<f64>>>()
    };
    assert_eq!(runs(EmptyCells::default()), [[1.0], [3.0]]);
    assert_eq!(runs(EmptyCells::Zero), [[1.0, 0.0, 3.0]]);
    assert_eq!(runs(EmptyCells::Joined), [[1.0, 3.0]]);
}

/// `CHART-016`: a slice has no size below zero.
#[test]
fn a_pie_leaves_out_what_is_below_zero() {
    for kind in [ChartKind::Pie, ChartKind::Doughnut] {
        let series = [cells(&[3.0, -2.0, 0.0, 1.0]), cells(&[9.0; 4])];
        let drawn = drawing(&look(kind), Across::Labels, &series);
        let rings = if kind == ChartKind::Pie { 1 } else { 2 };
        assert_eq!(drawn.series.len(), rings);
        assert_eq!(ends(&drawn, 0), [(0.0, 0.75), (0.75, 1.0)]);
    }
}

/// `CHART-040`, `CHART-059`: the rings of a doughnut pool the same places, the
/// ones of the smallest shares over every ring.
#[test]
fn the_rings_pool_the_same_places() {
    let places = PLACES_OF_A_PIE + 5;
    let mut first = vec![1.0; places];
    let mut second = vec![1.0; places];
    // Small in one ring and large in the other, so it keeps its slice.
    first[3] = 0.5;
    second[3] = 50.0;
    first[7] = 0.1;
    second[7] = 0.1;
    let series = [cells(&first), cells(&second)];
    let drawn = drawing(&look(ChartKind::Doughnut), Across::Labels, &series);
    let kept = |at| -> Vec<usize> {
        let kept = marks(&drawn, at);
        kept.iter().map(|mark| mark.place.to_usize()).collect()
    };
    assert_eq!(kept(0), kept(1));
    assert_eq!(kept(0).len(), PLACES_OF_A_PIE - 1);
    assert!(kept(0).contains(&3) && !kept(0).contains(&7));
    assert!(matches!(drawn.crowding, Some(Crowding::Slices { .. })));
}

/// `CHART-040`: past the bound, the smallest slices are one.
#[test]
fn a_pie_pools_its_smallest_slices() {
    let mut values = vec![100.0; PLACES_OF_A_PIE - 1];
    values.insert(3, 1.0);
    values.push(2.0);
    let drawn = drawing(&look(ChartKind::Pie), Across::Labels, &[cells(&values)]);
    let kept = marks(&drawn, 0);
    assert_eq!(kept.len(), PLACES_OF_A_PIE - 1);
    assert!(kept.iter().all(|mark| mark.value.get() == 100.0));
    let whole = 100.0 * (PLACES_OF_A_PIE - 1) as f64 + 3.0;
    let Some(Crowding::Slices { share }) = drawn.crowding else {
        panic!("the slices were not pooled");
    };
    assert!((share.get() - 3.0 / whole).abs() < 1e-12);
    // One slice fewer, and each is drawn.
    values.pop();
    let drawn = drawing(&look(ChartKind::Pie), Across::Labels, &[cells(&values)]);
    assert_eq!(
        (marks(&drawn, 0).len(), drawn.crowding),
        (PLACES_OF_A_PIE, None)
    );
}

/// `CHART-019`: a day stands at its true distance, and the days in order.
#[test]
fn a_date_places_its_point() {
    let days = [
        Some(figure(10.0)),
        None,
        Some(figure(1.0)),
        Some(figure(2.0)),
    ];
    let series = [cells(&[5.0, 6.0, 7.0, 8.0])];
    let drawn = drawing(&look(ChartKind::Lines), Across::Dates(&days), &series);
    let points: Vec<_> = marks(&drawn, 0)
        .iter()
        .map(|m| (m.across.get(), m.value.get()))
        .collect();
    assert_eq!(points, [(1.0, 7.0), (2.0, 8.0), (10.0, 5.0)]);
    let ends = drawn.across.expect("the days");
    assert_eq!((ends.lowest().get(), ends.highest().get()), (1.0, 10.0));
}

/// `CHART-020`: a scatter shares one X, and counts from one when it has none.
#[test]
fn a_scatter_reads_its_x() {
    let shared = [Some(figure(4.0)), None, Some(figure(-1.0))];
    let series = [cells(&[1.0, 2.0, 3.0]), cells(&[9.0, 8.0, 7.0])];
    let scatter = look(ChartKind::Scatter);
    let drawn = drawing(&scatter, Across::Numbers(&shared), &series);
    let across = |drawn: &Drawing, at| -> Vec<f64> {
        marks(drawn, at).iter().map(|m| m.across.get()).collect()
    };
    assert_eq!(across(&drawn, 0), [4.0, -1.0]);
    assert_eq!(across(&drawn, 1), [4.0, -1.0]);
    let drawn = drawing(&scatter, Across::Labels, &series);
    assert_eq!(across(&drawn, 0), [1.0, 2.0, 3.0]);

    let own = [Some(figure(0.0)), Some(figure(5.0)), Some(figure(6.0))];
    let table = ChartTable {
        places: Len::of(3),
        across: Across::Numbers(&shared),
        series: vec![ChartSeries {
            name: Validated::new("own"),
            slot: Pos::ZERO,
            look: SeriesLook::default(),
            cells: &series[0],
            own_across: Some(&own),
        }],
    };
    let drawn = reduce(&table, &scatter, size(), |_| Validated::new(""));
    assert_eq!(across(&drawn, 0), [0.0, 5.0, 6.0]);
}

/// `CHART-039`: the first dot of each two pixels stays.
#[test]
fn a_scatter_keeps_one_dot_per_cell() {
    let xs: Vec<_> = (0..40_000).map(|n| finite(f64::from(n % 200))).collect();
    let ys: Vec<f64> = (0..40_000).map(|n| f64::from(n / 200 % 100)).collect();
    let drawn = drawing(
        &look(ChartKind::Scatter),
        Across::Numbers(&xs),
        &[cells(&ys)],
    );
    let kept = marks(&drawn, 0);
    assert!(kept.len() <= 200 * 135, "{}", kept.len());
    // The second half repeats the first, and none of it stays.
    assert!(kept.iter().all(|mark| mark.place.get() < 20_000));
    assert!(kept.len() > 15_000);
}

/// `CHART-038`: a pixel column keeps true bars, the farthest on each side.
#[test]
fn thin_bars_keep_the_farthest_on_each_side() {
    let values: Vec<f64> = (0..4_000)
        .map(|n| f64::from((n * 7_919) % 1_000) - 300.0)
        .collect();
    let drawn = drawing(&look(ChartKind::Columns), Across::Labels, &[cells(&values)]);
    assert_eq!(drawn.crowding, Some(Crowding::Bars));
    let kept = marks(&drawn, 0);
    assert!(kept.len() <= 800);
    for (column, chunk) in values.chunks(10).enumerate() {
        let here: Vec<f64> = kept
            .iter()
            .filter(|m| m.place.to_usize() / 10 == column)
            .map(|m| m.value.get())
            .collect();
        let above = chunk.iter().copied().fold(0.0, f64::max);
        let below = chunk.iter().copied().fold(0.0, f64::min);
        assert!(above == 0.0 || here.contains(&above), "{column}: {here:?}");
        assert!(below == 0.0 || here.contains(&below), "{column}: {here:?}");
    }
}

/// `CHART-038`: a stack too thin to draw goes whole or stays whole.
#[test]
fn thin_stacks_stay_whole() {
    let mut look = look(ChartKind::Columns);
    look.stacking = Stacking::Stacked;
    let one: Vec<f64> = (0..4_000).map(|n| f64::from(n % 10)).collect();
    let two: Vec<f64> = (0..4_000).map(|n| f64::from(9 - n % 10) * 2.0).collect();
    let drawn = drawing(&look, Across::Labels, &[cells(&one), cells(&two)]);
    let places = |at| -> Vec<_> { marks(&drawn, at).iter().map(|m| m.place).collect() };
    assert_eq!(places(0), places(1));
    assert_eq!(places(0).len(), 400);
    assert!(places(0).iter().all(|place| place.get() % 10 == 0));
}

/// `CHART-037`: the sums come first, so two peaks that never met add nothing.
#[test]
fn a_stacked_area_adds_before_it_is_reduced() {
    let mut look = look(ChartKind::Area);
    look.stacking = Stacking::Stacked;
    let even: Vec<f64> = (0..8_000).map(|n| f64::from(1 - n % 2) * 10.0).collect();
    let odd: Vec<f64> = (0..8_000).map(|n| f64::from(n % 2) * 10.0).collect();
    let drawn = drawing(&look, Across::Labels, &[cells(&even), cells(&odd)]);
    let top = marks(&drawn, 1);
    assert!(top.len() <= 800);
    assert!(top.iter().all(|mark| mark.to.get() == 10.0));
    // The floor of the second series is the edge of the first one.
    let edge = |run: &[Mark], read: fn(&Mark) -> Bounded<CellFloat>| -> Vec<(u32, f64)> {
        run.iter().map(|m| (m.place.get(), read(m).get())).collect()
    };
    assert_eq!(
        edge(&drawn.series[1].floor[0], |m| m.from),
        edge(&drawn.series[0].runs[0], |m| m.to)
    );
}

/// The peaks are read over every value, those left out included.
#[test]
fn the_summary_names_the_true_peaks() {
    let mut values = vec![5.0; 50];
    values[7] = 9.0;
    values[30] = 0.5;
    let drawn = drawing(&look(ChartKind::Pie), Across::Labels, &[cells(&values)]);
    assert!(marks(&drawn, 0).iter().all(|mark| mark.value.get() != 0.5));
    let said = summary(&drawn);
    let named = |peak: Option<crate::summary::Peak>| {
        let peak = peak.expect("a peak");
        let label = peak.label.expect("a label");
        (label.as_str().to_owned(), peak.value.get())
    };
    assert_eq!(named(said.highest), ("L7".to_owned(), 9.0));
    assert_eq!(named(said.lowest), ("L30".to_owned(), 0.5));
    assert_eq!((said.series.get(), said.places.get()), (1, 50));
}

#[test]
fn a_range_with_no_number_draws_nothing() {
    for kind in ChartKind::ALL {
        let series = [cells(&[f64::INFINITY, f64::NAN])];
        let drawn = drawing(&look(kind), Across::Labels, &series);
        assert_eq!(drawn.main, None, "{kind:?}");
        assert_eq!(summary(&drawn).highest, None);
        assert_eq!(drawing(&look(kind), Across::Labels, &[]).series, []);
    }
}

/// Every label a mark names is there, and few besides.
#[test]
fn the_labels_follow_the_marks() {
    let values: Vec<f64> = (0..10_000).map(|n| f64::from(n * 31 % 977)).collect();
    let drawn = drawing(&look(ChartKind::Lines), Across::Labels, &[cells(&values)]);
    let named: Vec<Pos<Place>> = drawn.labels.iter().map(|label| label.place).collect();
    assert!(named.is_sorted());
    assert!(marks(&drawn, 0).iter().all(|m| named.contains(&m.place)));
    assert!(named.len() <= 2 * 400 + 42, "{}", named.len());
}

#[cfg(not(target_arch = "wasm32"))]
mod properties {
    use super::*;
    use proptest::prelude::*;

    fn value() -> impl Strategy<Value = f64> {
        prop_oneof![
            6 => -1e6..1e6,
            1 => Just(f64::NAN),
            1 => Just(f64::INFINITY),
            1 => prop_oneof![Just(f64::MAX), Just(f64::MIN)],
        ]
    }

    fn a_look() -> impl Strategy<Value = ChartLook> {
        (
            0..ChartKind::ALL.len(),
            prop_oneof![
                Just(Stacking::Apart),
                Just(Stacking::Stacked),
                Just(Stacking::Full)
            ],
            prop_oneof![
                Just(EmptyCells::Gap),
                Just(EmptyCells::Zero),
                Just(EmptyCells::Joined)
            ],
            0..=90u8,
        )
            .prop_map(|(kind, stacking, empty, gap)| ChartLook {
                kind: ChartKind::ALL[kind],
                stacking,
                empty,
                gap: Bounded::<BarGap>::new(gap).expect("a gap"),
                ..ChartLook::default()
            })
    }

    proptest! {
        /// `CHART-036`: a line keeps its lowest and its highest value, and at
        /// most two points per column besides the ends of its runs.
        #[test]
        fn a_line_keeps_the_ends_of_each_column(
            values in prop::collection::vec(value(), 1..6_000),
        ) {
            let drawn = drawing(&look(ChartKind::Lines), Across::Labels, &[cells(&values)]);
            let kept = marks(&drawn, 0);
            prop_assert!(kept.len() <= values.len().min(6 * 400));
            let read: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
            let peak = |of: &mut dyn Iterator<Item = f64>| of.fold(f64::NEG_INFINITY, f64::max);
            let kept_peak = peak(&mut kept.iter().map(|m| m.value.get()));
            prop_assert_eq!(peak(&mut read.iter().copied()), kept_peak);
            let kept_low = peak(&mut kept.iter().map(|m| -m.value.get()));
            prop_assert_eq!(peak(&mut read.iter().map(|v| -v)), kept_low);
        }

        /// `CHART-041`: a mark is a cell of the range at its place, and no run
        /// crosses a gap.
        #[test]
        fn no_reduction_joins_two_runs_nor_adds_a_point(
            look in a_look(),
            one in prop::collection::vec(value(), 1..2_500),
            two in prop::collection::vec(value(), 2_500),
        ) {
            let two = two[..one.len()].to_vec();
            let series = [cells(&one), cells(&two)];
            let drawn = drawing(&look, Across::Labels, &series);
            // A ring with nothing above zero is not drawn, so the rank would
            // name the wrong source.
            for series in &drawn.series {
                let source = if series.slot == Pos::ZERO { &one } else { &two };
                for run in &series.runs {
                    for mark in run {
                        let cell = source[mark.place.to_usize()];
                        let cell = if cell.is_nan() { 0.0 } else { cell };
                        prop_assert_eq!(cell, mark.value.get());
                    }
                    let apart = look.empty == EmptyCells::Gap && look.kind == ChartKind::Lines;
                    for pair in run.windows(2) {
                        prop_assert!(pair[0].across.get() < pair[1].across.get());
                        let between = pair[0].place.to_usize()..pair[1].place.to_usize();
                        prop_assert!(!apart || source[between].iter().all(|v| v.is_finite()));
                    }
                }
            }
        }
    }
}

/// `CHART-057`: a chart with no mark says which of its values are missing, and
/// one with a mark says nothing.
#[test]
fn a_chart_with_no_mark_says_why() {
    let texts = [cells(&[f64::INFINITY, f64::INFINITY])];
    let below = [cells(&[-1.0, 0.0])];
    let blank = |kind, across, series: &[_]| drawing(&look(kind), across, series).blank();
    for kind in [ChartKind::Columns, ChartKind::Pie, ChartKind::Scatter] {
        let why = blank(kind, Across::Labels, &texts);
        assert_eq!(why, Some(Blank::NoNumber), "{kind:?}");
    }
    for kind in [ChartKind::Pie, ChartKind::Doughnut] {
        let why = blank(kind, Across::Labels, &below);
        assert_eq!(why, Some(Blank::NothingAboveZero), "{kind:?}");
    }
    // The one X stands beside the empty cell.
    let shared = [Some(figure(1.0)), None];
    let apart = [cells(&[f64::NAN, 4.0])];
    let why = blank(ChartKind::Scatter, Across::Numbers(&shared), &apart);
    assert_eq!(why, Some(Blank::NoPoint));
    for kind in [ChartKind::Columns, ChartKind::Lines, ChartKind::Area] {
        assert_eq!(blank(kind, Across::Labels, &below), None, "{kind:?}");
    }
}
