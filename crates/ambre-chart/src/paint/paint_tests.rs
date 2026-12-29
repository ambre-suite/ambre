//! The painter, on the recording surface and on the faces a user sees.

use ambre_client_core::CellFloat;
use ambre_core::index::{Len, Pos};
use ambre_core::{Bounded, Px, Rgb, Size, Surface, Validated};
use ambre_draw::testing::{DrawOp, RecordingSurface, shipped_font_context};
use ambre_draw::{BezPath, Color, LayoutContext, Point, Rect};

use super::inks::{ChartInks, Ink};
use super::laid::{Laid, Reach};
use super::shapes::Shaped;
use super::text::Shaper;
use super::words::{ChartWords, FigureOf};
use crate::look::{
    AxisLook, AxisSide, BarOrder, ChartKind, ChartLook, ChartText, LegendPlace, SeriesLook,
    SeriesShape, Smoothing, Stacking, ValueLabels,
};
use crate::reduce::{Drawing, reduce};
use crate::table::{Across, ChartCell, ChartSeries, ChartTable, finite};

struct Words;

impl ChartWords for Words {
    fn figure(&self, value: Bounded<CellFloat>, of: FigureOf) -> Validated<ChartText> {
        Validated::new(match of {
            FigureOf::Share => format!("{:.0}%", value.get() * 100.0),
            _ => format!("{}", value.get()),
        })
    }

    fn pooled(&self) -> Validated<ChartText> {
        Validated::new("Other")
    }
}

fn figure(value: f64) -> Bounded<CellFloat> {
    finite(value).expect("a finite number")
}

struct Chart {
    look: ChartLook,
    series: Vec<(Vec<f64>, SeriesLook)>,
    days: Option<Vec<f64>>,
    size: (f64, f64),
}

impl Chart {
    fn of(kind: ChartKind, series: &[&[f64]]) -> Self {
        Self {
            look: ChartLook {
                kind,
                ..ChartLook::default()
            },
            series: series
                .iter()
                .map(|values| (values.to_vec(), SeriesLook::default()))
                .collect(),
            days: None,
            size: (400.0, 270.0),
        }
    }

    fn size(&self) -> Size<Px<Surface>> {
        Size::new(Px::new(self.size.0), Px::new(self.size.1))
    }

    fn drawing(&self) -> Drawing {
        let cells: Vec<Vec<ChartCell>> = self
            .series
            .iter()
            .map(|(values, _)| {
                let cell = |v: &f64| finite(*v).map_or(ChartCell::Empty, ChartCell::Number);
                values.iter().map(cell).collect()
            })
            .collect();
        let days: Vec<_> = self.days.iter().flatten().map(|day| finite(*day)).collect();
        let series = cells.iter().zip(&self.series).enumerate();
        let table = ChartTable {
            places: Len::of(cells.first().map_or(0, Vec::len)),
            across: match (self.look.kind, self.days.is_some()) {
                (_, false) => Across::Labels,
                (ChartKind::Scatter, true) => Across::Numbers(&days),
                (_, true) => Across::Dates(&days),
            },
            series: series
                .map(|(at, (cells, (_, look)))| ChartSeries {
                    name: Validated::new(format!("Series {at}")),
                    slot: Pos::from_usize(at),
                    look: *look,
                    cells,
                    own_across: None,
                })
                .collect(),
        };
        reduce(&table, &self.look, self.size(), |place| {
            Validated::new(format!("Label {}", place.get()))
        })
    }

    fn laid(&self) -> Laid {
        let mut font_cx = shipped_font_context();
        let mut layout_cx = LayoutContext::new();
        let mut shaper = Shaper {
            font_cx: &mut font_cx,
            layout_cx: &mut layout_cx,
        };
        Laid::of(&self.drawing(), self.size(), &Words, &mut shaper)
    }
}

fn bars(laid: &Laid) -> Vec<Rect> {
    let bar = |reach: &Reach| match reach {
        Reach::Bar(rect) => Some(*rect),
        _ => None,
    };
    laid.targets.iter().filter_map(|t| bar(&t.reach)).collect()
}

fn texts(laid: &Laid) -> Vec<&str> {
    laid.texts.iter().map(|text| text.text.as_str()).collect()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

/// `CHART-007`: each kind draws its own marks, and each clip is closed.
#[test]
fn each_kind_draws_its_marks() {
    for kind in ChartKind::ALL {
        let laid = Chart::of(kind, &[&[3.0, 5.0, 4.0], &[1.0, 2.0, 6.0]]).laid();
        let reach =
            |reach: fn(&Reach) -> bool| laid.targets.iter().filter(|t| reach(&t.reach)).count();
        let met = (
            reach(|r| matches!(r, Reach::Bar(_))),
            reach(|r| matches!(r, Reach::Dot)),
            reach(|r| matches!(r, Reach::Slice(_))),
        );
        let wanted = match kind {
            ChartKind::Columns | ChartKind::Bars => (6, 0, 0),
            ChartKind::Lines | ChartKind::Area | ChartKind::Scatter => (0, 6, 0),
            ChartKind::Pie => (0, 0, 3),
            // One ring per series.
            ChartKind::Doughnut => (0, 0, 6),
            ChartKind::Combined => (3, 3, 0),
        };
        assert_eq!(met, wanted, "{kind:?}");
        let mut surface = RecordingSurface::new();
        laid.paint(&ChartInks::LIGHT, &mut surface);
        assert!(surface.clips_balanced() && surface.transforms_balanced());
    }
}

#[test]
fn a_column_is_as_tall_as_its_value() {
    let laid = Chart::of(ChartKind::Columns, &[&[2.0, 4.0, -2.0]]).laid();
    let bars = bars(&laid);
    let base = laid.base.expect("the line at zero").p0.y;
    assert!(near(bars[1].height(), 2.0 * bars[0].height()));
    assert!(near(bars[0].y1, base) && near(bars[2].y0, base));
    let laid = Chart::of(ChartKind::Bars, &[&[2.0, 4.0]]).laid();
    let bars = self::bars(&laid);
    assert!(near(bars[1].width(), 2.0 * bars[0].width()));
    assert!(bars[0].y0 < bars[1].y0, "the first label stands on top");
}

/// `CHART-052`: bars set to start at the foot turn their labels and their
/// series over, and each bar keeps its label.
#[test]
fn bars_from_the_foot_turn_the_labels_and_the_series_over() {
    let mut chart = Chart::of(ChartKind::Bars, &[&[2.0, 4.0], &[3.0, 5.0]]);
    let height = |laid: &Laid, words: &str| {
        let label = laid.texts.iter().find(|text| text.text.as_str() == words);
        label.expect("a label").bounds().center().y
    };
    let top = chart.laid();
    assert!(height(&top, "Label 0") < height(&top, "Label 1"));
    assert!(
        bars(&top)[0].y0 < bars(&top)[2].y0,
        "the first series on top"
    );
    chart.look.order = BarOrder::FromFoot;
    let foot = chart.laid();
    assert!(height(&foot, "Label 0") > height(&foot, "Label 1"));
    let bars = bars(&foot);
    assert!(bars[0].y0 > bars[2].y0, "the first series at the foot");
    let middle = f64::midpoint(bars[0].y1, bars[2].y0);
    assert!((middle - height(&foot, "Label 0")).abs() < 1.0);
}

/// `CHART-008`: the segments of a stack stand one over the other.
#[test]
fn a_stack_draws_its_segments_end_to_end() {
    let mut chart = Chart::of(ChartKind::Columns, &[&[2.0], &[3.0]]);
    chart.look.stacking = Stacking::Stacked;
    let bars = bars(&chart.laid());
    assert!(near(bars[0].x0, bars[1].x0));
    assert!(near(bars[0].y0, bars[1].y1 + 1.0), "one pixel parts them");
}

/// `CHART-050`: the axis counts shares, and the values keep their figures.
#[test]
fn the_axis_of_a_full_stack_reads_in_percent() {
    let mut chart = Chart::of(ChartKind::Columns, &[&[2.0], &[6.0]]);
    chart.look.stacking = Stacking::Full;
    let laid = chart.laid();
    assert!(texts(&laid).contains(&"100%") && !texts(&laid).contains(&"1"));
    chart.look.stacking = Stacking::Stacked;
    let laid = chart.laid();
    assert!(!texts(&laid).iter().any(|text| text.ends_with('%')));
}

/// `CHART-051`: past 300 dots of one series, each is smaller and alone.
#[test]
fn a_dense_scatter_draws_small_dots() {
    let dots = |count: u32| {
        let values: Vec<f64> = (0..count).map(|n| f64::from(n * 37 % 101)).collect();
        let mut chart = Chart::of(ChartKind::Scatter, &[&values]);
        chart.size = (900.0, 270.0);
        chart.days = Some((0..count).map(f64::from).collect());
        chart.laid()
    };
    let width = |shape: &Shaped| kurbo::Shape::bounding_box(&shape.path).width();
    let (sparse, dense) = (dots(20), dots(301));
    assert_eq!(dense.targets.len(), 301, "no dot shares its cell");
    assert_eq!(
        sparse.above.len(),
        2 * sparse.targets.len(),
        "a dot and its ring"
    );
    assert_eq!(dense.above.len(), dense.targets.len());
    assert!(width(&dense.above[0]) < width(&sparse.above[1]));
}

/// `CHART-010`: a value reads against the axis of its series.
#[test]
fn the_second_axis_has_its_own_height() {
    let mut chart = Chart::of(ChartKind::Combined, &[&[100.0, 50.0], &[0.5, 0.25]]);
    chart.series[1].1 = SeriesLook {
        shape: Some(SeriesShape::Line),
        side: AxisSide::Second,
        ..SeriesLook::default()
    };
    let laid = chart.laid();
    let line: Vec<f64> = laid
        .targets
        .iter()
        .filter(|t| matches!(t.reach, Reach::Dot))
        .map(|t| t.hit.at.y)
        .collect();
    assert!(
        near(line[0], bars(&laid)[0].y0),
        "0.5 stands as high as 100"
    );
    assert!(texts(&laid).contains(&"0.5") && texts(&laid).contains(&"100"));
}

/// `CHART-013`: no bar and no dot leaves the plot, and the lines are cut.
#[test]
fn a_mark_past_a_bound_stops_at_the_edge() {
    for kind in ChartKind::ALL.into_iter().filter(|kind| !kind.is_round()) {
        let mut chart = Chart::of(kind, &[&[2.0, 90.0, -40.0, 8.0]]);
        chart.look.main = AxisLook {
            lowest: Some(figure(0.0)),
            highest: Some(figure(10.0)),
            ..AxisLook::default()
        };
        let laid = chart.laid();
        let plot = laid.plot.inflate(0.5, 0.5);
        assert!(!laid.targets.is_empty(), "{kind:?}");
        for target in &laid.targets {
            assert!(plot.contains(target.hit.at), "{kind:?}");
        }
        for bar in bars(&laid) {
            assert!(plot.union(bar) == plot, "{kind:?}");
        }
        let mut surface = RecordingSurface::new();
        laid.paint(&ChartInks::LIGHT, &mut surface);
        let cut = if kind == ChartKind::Scatter {
            vec![]
        } else {
            vec![laid.plot]
        };
        assert_eq!(surface.clip_rects(), cut, "{kind:?}");
    }
}

/// `CHART-018`: a smooth line passes through each value and stays between
/// its neighbours.
#[test]
fn a_smooth_line_stays_between_its_points() {
    let points = [
        (0.0, 5.0),
        (10.0, 0.0),
        (20.0, 0.0),
        (30.0, 40.0),
        (40.0, 41.0),
    ];
    let points = points.map(Point::from);
    let path = super::plot::curve_through(&points, Smoothing::Smooth);
    let segments: Vec<_> = path.segments().collect();
    assert_eq!(segments.len(), points.len() - 1);
    for (segment, pair) in segments.iter().zip(points.windows(2)) {
        for step in 0..=20 {
            let at = kurbo::ParamCurve::eval(segment, f64::from(step) / 20.0);
            let (low, high) = (pair[0].y.min(pair[1].y), pair[0].y.max(pair[1].y));
            assert!(at.y >= low - 1e-9 && at.y <= high + 1e-9, "{at:?}");
        }
        assert_eq!(kurbo::ParamCurve::end(segment), pair[1]);
    }
}

/// `CHART-019`: ten days are ten times one day.
#[test]
fn a_day_stands_at_its_distance() {
    let mut chart = Chart::of(ChartKind::Lines, &[&[1.0, 2.0, 3.0]]);
    chart.days = Some(vec![100.0, 101.0, 111.0]);
    let laid = chart.laid();
    let x: Vec<f64> = laid.targets.iter().map(|t| t.hit.at.x).collect();
    assert!(near(x[2] - x[1], 10.0 * (x[1] - x[0])));
}

/// `CHART-022`: the seventh series takes the first colour and a dash.
#[test]
fn a_repeated_colour_takes_a_dash() {
    let values: Vec<&[f64]> = vec![&[1.0, 2.0]; 7];
    for (kind, plain) in [(ChartKind::Lines, 1), (ChartKind::Columns, 2)] {
        let laid = Chart::of(kind, &values).laid();
        let of = |slot: usize| -> Vec<&Shaped> {
            let is = |shape: &&Shaped| matches!(shape.ink, Ink::Series(tint) if tint.slot.to_usize() == slot);
            laid.marks.iter().filter(is).collect()
        };
        let subpaths = |shapes: &[&Shaped]| -> usize {
            let moves = |s: &&Shaped| {
                let moves = s
                    .path
                    .iter()
                    .filter(|e| matches!(e, kurbo::PathEl::MoveTo(_)));
                moves.count()
            };
            shapes.iter().map(moves).sum()
        };
        assert_eq!(subpaths(&of(5)), plain, "{kind:?}");
        assert!(subpaths(&of(6)) > 5 * plain, "{kind:?}");
        let inks = ChartInks::LIGHT;
        assert_eq!(of(6)[0].ink.color(&inks), of(0)[0].ink.color(&inks));
    }
    // A colour the user chose is no repeat.
    let mut chart = Chart::of(ChartKind::Lines, &values);
    chart.series[6].1.colour = Some(Rgb::from_channels(1, 2, 3));
    let laid = chart.laid();
    assert_eq!(laid.marks.len(), 7);
    assert_eq!(
        laid.marks[6].ink.color(&ChartInks::DARK),
        Color::from_rgb8(1, 2, 3)
    );
}

/// `CHART-023`: the colour follows the line of the range.
#[test]
fn a_series_keeps_its_colour_when_another_goes() {
    let chart = Chart::of(ChartKind::Lines, &[&[1.0], &[2.0], &[3.0]]);
    let mut drawing = chart.drawing();
    drawing.series.remove(0);
    let mut font_cx = shipped_font_context();
    let mut layout_cx = LayoutContext::new();
    let mut shaper = Shaper {
        font_cx: &mut font_cx,
        layout_cx: &mut layout_cx,
    };
    let laid = Laid::of(&drawing, chart.size(), &Words, &mut shaper);
    let slots: Vec<usize> = laid
        .above
        .iter()
        .filter_map(|shape| match shape.ink {
            Ink::Series(tint) => Some(tint.slot.to_usize()),
            _ => None,
        })
        .collect();
    assert!(!slots.is_empty() && slots.iter().all(|slot| [1, 2].contains(slot)));
}

/// `CHART-024`: whatever the size, no text leaves the chart and no two axis
/// texts meet.
#[test]
fn a_text_that_does_not_fit_is_left_out() {
    let values: Vec<f64> = (0..60).map(|n| f64::from(n * 37 % 101) - 20.0).collect();
    for kind in ChartKind::ALL {
        for size in [
            (400.0, 270.0),
            (160.0, 90.0),
            (60.0, 40.0),
            (8.0, 8.0),
            (900.0, 60.0),
        ] {
            for legend in [LegendPlace::Below, LegendPlace::Right] {
                let mut chart = Chart::of(kind, &[&values, &values]);
                chart.size = size;
                chart.look.legend = legend;
                chart.look.labels = Some(ValueLabels::Value);
                chart.look.title = Some(Validated::new("A title of some length"));
                chart.look.main.title = Some(Validated::new("Euros"));
                let laid = chart.laid();
                let bounds = laid.bounds().inflate(0.01, 0.01);
                for text in &laid.texts {
                    let held = text.bounds();
                    assert!(bounds.union(held) == bounds, "{kind:?} {size:?} {held:?}");
                }
            }
        }
    }
    // Sixty labels do not hold under a chart, so one in so many stays.
    let laid = Chart::of(ChartKind::Columns, &[&values]).laid();
    let named = texts(&laid)
        .iter()
        .filter(|t| t.starts_with("Label"))
        .count();
    assert!((3..12).contains(&named), "{named}");
}

/// The inks alone hold the colours, so a PDF asks for the light ones.
#[test]
fn a_theme_changes_the_colours_and_nothing_else() {
    let laid = Chart::of(ChartKind::Columns, &[&[1.0, 2.0], &[2.0, 1.0]]).laid();
    let ops = |inks| {
        let mut surface = RecordingSurface::new();
        laid.paint(inks, &mut surface);
        surface.ops().to_vec()
    };
    let (light, dark) = (ops(&ChartInks::LIGHT), ops(&ChartInks::DARK));
    assert_eq!(light.len(), dark.len());
    let paper = |ops: &[DrawOp]| match ops.first() {
        Some(DrawOp::FillRect { color, .. }) => *color,
        other => panic!("{other:?}"),
    };
    assert_eq!(paper(&light), ChartInks::LIGHT.surface);
    assert_eq!(paper(&dark), ChartInks::DARK.surface);
}

#[test]
fn the_pointer_meets_the_mark_under_it() {
    let laid = Chart::of(ChartKind::Columns, &[&[1.0, 5.0]]).laid();
    let bar = bars(&laid)[1];
    let hit = laid.hit(bar.center()).expect("the second bar");
    assert_eq!(hit.mark.map(|m| m.value.get()), Some(5.0));
    assert!(laid.hit(Point::new(1.0, 1.0)).is_none());

    let laid = Chart::of(ChartKind::Pie, &[&[3.0, 1.0]]).laid();
    let first = laid.targets[0].hit.at;
    assert_eq!(laid.hit(first).map(|hit| hit.at), Some(first));

    // The nearest dot answers, a few pixels away.
    let laid = Chart::of(ChartKind::Lines, &[&[1.0, 5.0]]).laid();
    let dot = laid.targets[1].hit.at;
    let hit = laid.hit(dot + (4.0, 4.0)).expect("the second dot");
    assert_eq!(hit.at, dot);
}

#[test]
fn a_pooled_slice_answers_with_no_mark() {
    let values: Vec<f64> = (1..=40).map(f64::from).collect();
    let laid = Chart::of(ChartKind::Pie, &[&values]).laid();
    let last = laid.targets.last().expect("the pooled slice");
    assert_eq!(last.hit.mark, None);
}

/// The three channels of `color` in linear light, as a dichromat reads them.
/// The matrices are those of Machado, Oliveira and Fernandes (2009) at full
/// severity: no red cones, then no green ones.
fn seen_by_a_dichromat(color: Color, matrix: [[f64; 3]; 3]) -> [f64; 3] {
    let [r, g, b, _] = color.to_rgba8().to_u8_array();
    let linear = [r, g, b].map(|channel| {
        let c = f64::from(channel) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    matrix.map(|row| {
        let sum: f64 = row.iter().zip(linear).map(|(m, c)| m * c).sum();
        sum.clamp(0.0, 1.0)
    })
}

/// A colour in linear light, in the coordinates of OKLab.
fn oklab([r, g, b]: [f64; 3]) -> [f64; 3] {
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

/// `CHART-021`: two neighbours stand eight hundredths of OKLab apart for a
/// reader with no red or no green cones, in both themes.
#[test]
fn the_six_colours_stay_apart_for_a_colour_blind_reader() {
    const NO_RED: [[f64; 3]; 3] = [
        [0.152_286, 1.052_583, -0.204_868],
        [0.114_503, 0.786_281, 0.099_216],
        [-0.003_882, -0.048_116, 1.051_998],
    ];
    const NO_GREEN: [[f64; 3]; 3] = [
        [0.367_322, 0.860_646, -0.227_968],
        [0.280_085, 0.672_501, 0.047_413],
        [-0.011_820, 0.042_940, 0.968_881],
    ];
    for inks in [ChartInks::LIGHT, ChartInks::DARK] {
        for matrix in [NO_RED, NO_GREEN] {
            let seen = inks
                .series
                .map(|color| oklab(seen_by_a_dichromat(color, matrix)));
            for pair in seen.windows(2) {
                let apart: f64 = pair[0]
                    .iter()
                    .zip(pair[1])
                    .map(|(a, b)| (a - b).powi(2))
                    .sum();
                assert!(apart.sqrt() >= 0.08, "{pair:?}");
            }
        }
    }
}

/// `CHART-059`: a doughnut draws one ring per series, the first inside. A label
/// keeps its colour from ring to ring, where one series leaves it out too.
#[test]
fn a_doughnut_draws_a_ring_per_series() {
    let mut chart = Chart::of(ChartKind::Doughnut, &[&[1.0, 0.0, 3.0], &[2.0, 2.0, 4.0]]);
    chart.look.labels = Some(ValueLabels::Value);
    let laid = chart.laid();
    let slices: Vec<_> = laid
        .targets
        .iter()
        .map(|target| {
            let mark = target.hit.mark.expect("a value");
            let Reach::Slice(path) = &target.reach else {
                panic!("a slice");
            };
            (target.hit.series.to_usize(), mark.place.to_usize(), path)
        })
        .collect();
    let ranks: Vec<_> = slices.iter().map(|(ring, at, _)| (*ring, *at)).collect();
    assert_eq!(ranks, [(0, 0), (0, 2), (1, 0), (1, 1), (1, 2)]);
    // The last slice of each ring holds the left end of its circle.
    let reach = |at: usize| kurbo::Shape::bounding_box(slices[at].2).x0;
    assert!(reach(4) < reach(1), "the first series is the inner ring");

    let ink = |path: &BezPath| {
        let fill = |shape: &&Shaped| shape.path == *path && matches!(shape.ink, Ink::Series(_));
        laid.above.iter().find(fill).expect("a fill").ink
    };
    assert_eq!(ink(slices[0].2), ink(slices[2].2));
    assert_eq!(ink(slices[1].2), ink(slices[4].2));
    assert_ne!(ink(slices[3].2), ink(slices[4].2));
    let said = texts(&laid);
    let legend = ["Label 0", "Label 1", "Label 2"];
    assert_eq!(said.iter().filter(|text| legend.contains(text)).count(), 3);
    // A label stands in its own slice, and one with no room is left out.
    for text in &laid.texts {
        if !legend.contains(&text.text.as_str()) {
            let centre = text.bounds().center();
            let hit = laid.hit(centre).and_then(|hit| hit.mark);
            let value = hit.expect("a slice under the label").value.get();
            assert_eq!(text.text.as_str(), value.to_string());
        }
    }
    assert!(said.contains(&"3") && said.contains(&"4"), "{said:?}");
}

/// What the first mark of `chart` says, as a name and a value.
fn first_words(chart: &Chart) -> (String, String) {
    let words = chart.laid().targets[0]
        .hit
        .read(&chart.drawing(), &Words)
        .expect("a mark of this drawing");
    let text = |text: &Validated<ChartText>| text.as_str().to_owned();
    (text(&words.name), text(&words.value))
}

/// `CHART-060`: a mark says its series, its label and its value, and what its
/// kind adds.
#[test]
fn a_mark_says_what_it_is_worth() {
    let said = |name: &str, value: &str| (name.to_owned(), value.to_owned());
    let columns = Chart::of(ChartKind::Columns, &[&[1.0, 5.0], &[2.0, 3.0]]);
    assert_eq!(first_words(&columns), said("Series 0, Label 0", "1"));

    // A lone series of a pie leaves its name out: the slices are the labels.
    let pie = Chart::of(ChartKind::Pie, &[&[3.0, 1.0]]);
    assert_eq!(first_words(&pie), said("Label 0", "3 (75%)"));
    let rings = Chart::of(ChartKind::Doughnut, &[&[3.0, 1.0], &[1.0, 1.0]]);
    assert_eq!(first_words(&rings), said("Series 0, Label 0", "3 (75%)"));

    let mut cloud = Chart::of(ChartKind::Scatter, &[&[7.0, 9.0]]);
    cloud.days = Some(vec![2.0, 4.0]);
    assert_eq!(first_words(&cloud), said("Series 0", "2; 7"));
}

/// `CHART-060`: the slices drawn as one say their share together.
#[test]
fn the_pooled_slice_says_its_share() {
    let values: Vec<f64> = (1..=40).map(f64::from).collect();
    let chart = Chart::of(ChartKind::Pie, &[&values]);
    let (laid, drawing) = (chart.laid(), chart.drawing());
    let last = laid.targets.last().expect("the pooled slice");
    let said = last.hit.read(&drawing, &Words).expect("words");
    assert_eq!(said.name.as_str(), "Other");
    let kept: f64 = drawing.series[0]
        .runs
        .iter()
        .flatten()
        .map(|mark| mark.share.get())
        .sum();
    let left = format!("{:.0}%", (1.0 - kept) * 100.0);
    assert_eq!(said.value.as_str(), left);
    assert!(kept < 1.0, "some slices are drawn as one");
}

/// `CHART-060`: the bubble stands above the mark, below it where the room is
/// short, and never past an edge.
#[test]
fn the_bubble_stays_in_its_room() {
    let mut font_cx = shipped_font_context();
    let mut layout_cx = LayoutContext::new();
    let tip = Shaper {
        font_cx: &mut font_cx,
        layout_cx: &mut layout_cx,
    }
    .tip(Validated::new("North, March: 1200"));
    let room = Rect::new(50.0, 20.0, 450.0, 320.0);
    let free = tip.bounds(Point::new(200.0, 200.0), room);
    assert!(free.y1 < 200.0 && free.x0 < 200.0 && free.x1 > 200.0);
    for at in [(51.0, 21.0), (449.0, 21.0), (51.0, 319.0), (449.0, 319.0)] {
        let at = Point::from(at);
        let bounds = tip.bounds(at, room);
        assert_eq!(room.union(bounds), room, "inside the room at {at:?}");
        assert!(!bounds.contains(at), "beside the mark at {at:?}");
    }
}
