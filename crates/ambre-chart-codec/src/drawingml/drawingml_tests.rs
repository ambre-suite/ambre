//! The chart part, read from the files of three writers and from the one
//! this crate writes.

use ambre_chart::{
    AxisSide, BarOrder, ChartKind, ChartLook, ChartLoss, ChartText, EmptyCells, FileAcross,
    FileCell, FileCells, FileChart, FileSeries, ForeignKind, GridLines, LegendPlace, MarkerDots,
    SeriesLook, SeriesShape, Smoothing, Solid, SolidAngles, SolidBar, Stacking, ValueLabels,
};
use ambre_core::{Bounded, Payload, Rgb, Validated};

use ambre_opc::{Package, PartName};

use super::{read, write};
use crate::reading::{Reading, ThemeColour};

/// A theme whose accents are told apart by their blue channel.
fn theme(colour: ThemeColour) -> Option<Rgb> {
    Some(match colour {
        ThemeColour::Accent(at) => Rgb::from_channels(0, 0, at),
        ThemeColour::Dark => Rgb::from_channels(1, 1, 1),
        ThemeColour::Light => Rgb::from_channels(254, 254, 254),
    })
}

fn text(words: &str) -> Validated<ChartText> {
    Validated::new(words)
}

/// The part `name` of the package `file`.
fn part_of(file: &[u8], name: &str) -> String {
    let name = PartName::new(name).expect("a part name");
    let mut package = Package::open(file).expect("a package");
    let part = package.part(&name).expect("a part that reads");
    let bytes = part.expect("the part of the package");
    String::from_utf8(bytes.as_bytes().to_vec()).expect("a text part")
}

/// A chart part whose `c:chart` holds `inside`.
fn part(inside: &str) -> String {
    format!(
        "<c:chartSpace xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" \
         xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">\
         <c:chart>{inside}</c:chart></c:chartSpace>"
    )
}

fn reading(xml: &str) -> Reading {
    let part = Payload::new(xml.as_bytes().to_vec());
    read(&part, &theme).expect("a chart part")
}

fn chart_of(xml: &str) -> (FileChart, Vec<ChartLoss>) {
    match reading(xml) {
        Reading::Chart { chart, losses } => (*chart, losses),
        Reading::Foreign(kind) => panic!("{kind:?}"),
    }
}

fn written(chart: &FileChart) -> String {
    let part = write(chart, None);
    String::from_utf8(part.as_bytes().to_vec()).expect("a text part")
}

fn numbers(range: Option<&str>, values: &[f64]) -> FileCells {
    FileCells {
        range: range.map(Validated::new),
        cells: values
            .iter()
            .map(|value| Bounded::new(*value).map_or(FileCell::Empty, FileCell::Number))
            .collect(),
    }
}

fn labels(range: Option<&str>, labels: &[&str]) -> FileCells {
    FileCells {
        range: range.map(Validated::new),
        cells: labels.iter().map(|l| FileCell::Text(text(l))).collect(),
    }
}

/// A chart of two series over a sheet, as `kind`.
fn sample(kind: ChartKind) -> FileChart {
    let series = |column: &str, values: &[f64]| FileSeries {
        name: labels(Some(&format!("Sheet1!${column}$1")), &["Name & <more>"]),
        across: if kind == ChartKind::Scatter {
            numbers(Some("Sheet1!$A$2:$A$4"), &[1.0, 2.5, 4.0])
        } else {
            labels(Some("Sheet1!$A$2:$A$4"), &["Jan", "Feb", "Mar"])
        },
        values: numbers(Some(&format!("Sheet1!${column}$2:${column}$4")), values),
        look: SeriesLook::default(),
    };
    FileChart {
        look: ChartLook {
            kind,
            ..ChartLook::default()
        },
        across: if kind == ChartKind::Scatter {
            FileAcross::Numbers
        } else {
            FileAcross::Labels
        },
        series: vec![
            series("B", &[1.0, f64::NAN, 3.5]),
            series("C", &[-2.0, 0.1, 1e9]),
        ],
        ..FileChart::default()
    }
}

/// Each kind and each setting comes back as it left.
#[test]
fn a_written_chart_reads_back_the_same() {
    for kind in ChartKind::ALL {
        let mut chart = sample(kind);
        if kind == ChartKind::Combined {
            for (series, shape) in chart
                .series
                .iter_mut()
                .zip([SeriesShape::Columns, SeriesShape::Line])
            {
                series.look.shape = Some(shape);
            }
            chart.series[1].look.side = AxisSide::Second;
            chart.look.second.title = Some(text("Share"));
            chart.look.second.highest = Bounded::new(0.5);
            chart.formats.second = Some(Validated::new("0.0%"));
        }
        if !kind.is_round() {
            chart.look.main.title = Some(text("Sales"));
            chart.look.main.lowest = Bounded::new(-5.0);
            chart.look.main.step = Bounded::new(2.5);
            chart.look.main.grid = GridLines::Hidden;
            chart.look.across.title = Some(text("Month"));
            chart.formats.main = Some(Validated::new("#,##0\" k\""));
            chart.series[1].look.colour = Some(Rgb::from_channels(18, 52, 86));
        }
        chart.look.title = Some(text("A \"title\""));
        chart.look.legend = LegendPlace::Right;
        chart.look.labels = Some(ValueLabels::Value);
        chart.look.empty = EmptyCells::Joined;
        let (back, losses) = chart_of(&written(&chart));
        assert_eq!(back, chart, "{kind:?}");
        // The rings of a doughnut past the first draw nowhere in Ambre.
        let lost = if kind == ChartKind::Doughnut {
            vec![ChartLoss::OuterRings]
        } else {
            vec![]
        };
        assert_eq!(losses, lost, "{kind:?}");
    }
}

#[test]
fn the_stacks_the_dates_and_the_lines_read_back() {
    for kind in ChartKind::ALL.into_iter().filter(|kind| kind.stacks()) {
        for stacking in [Stacking::Stacked, Stacking::Full] {
            let mut chart = sample(kind);
            chart.look.stacking = stacking;
            assert_eq!(chart_of(&written(&chart)), (chart, vec![]), "{kind:?}");
        }
    }
    let mut chart = sample(ChartKind::Lines);
    chart.across = FileAcross::Dates;
    for series in &mut chart.series {
        series.across = numbers(Some("Sheet1!$A$2:$A$4"), &[45000.0, 45001.0, 45010.0]);
    }
    chart.formats.across = Some(Validated::new("yyyy-mm-dd"));
    chart.series[0].look.markers = MarkerDots::Hidden;
    chart.series[1].look.smoothing = Smoothing::Smooth;
    assert_eq!(chart_of(&written(&chart)), (chart, vec![]));
}

/// `CHART-052`: Excel starts its bars at the foot, and that order comes in and
/// leaves again.
#[test]
fn the_bars_of_a_file_keep_their_order() {
    let mut chart = sample(ChartKind::Bars);
    for (order, orientation) in [
        (BarOrder::FromFoot, "minMax"),
        (BarOrder::FromTop, "maxMin"),
    ] {
        chart.look.order = order;
        let xml = written(&chart);
        let tag = format!("<c:orientation val=\"{orientation}\"/>");
        let labels = xml.split("<c:catAx>").nth(1).expect("the labels");
        let labels = labels.split("</c:catAx>").next().expect("their axis");
        assert!(labels.contains(&tag), "{order:?}");
        assert_eq!(chart_of(&xml), (chart.clone(), vec![]), "{order:?}");
    }
}

/// `CHART-050`, `CHART-010`: another program shows the shares of a full stack
/// in percent, and the second axis on the right.
#[test]
fn another_program_draws_the_axes_where_ambre_does() {
    let mut chart = sample(ChartKind::Columns);
    chart.look.stacking = Stacking::Full;
    let shares = "<c:numFmt formatCode=\"0%\" sourceLinked=\"1\"/>";
    assert!(written(&chart).contains(shares));
    let mut chart = sample(ChartKind::Combined);
    chart.series[1].look.side = AxisSide::Second;
    let xml = written(&chart);
    let second = xml.rsplit("<c:valAx>").next().expect("the second axis");
    // `low` would draw its figures over those of the first one.
    assert!(second.contains("<c:tickLblPos val=\"nextTo\"/>"));
    assert!(second.contains("<c:crosses val=\"max\"/>"));
}

/// The settings of a 3D chart go back to the file as they came.
#[test]
fn a_3d_chart_is_written_as_3d_again() {
    for (kind, tag) in [
        (ChartKind::Columns, "<c:bar3DChart>"),
        (ChartKind::Bars, "<c:bar3DChart>"),
        (ChartKind::Lines, "<c:line3DChart>"),
        (ChartKind::Area, "<c:area3DChart>"),
        (ChartKind::Pie, "<c:pie3DChart>"),
    ] {
        let mut chart = sample(kind);
        let has_bars = matches!(kind, ChartKind::Columns | ChartKind::Bars);
        // A line in 3D is a ribbon, which has no dots.
        if kind == ChartKind::Lines {
            for series in &mut chart.series {
                series.look.markers = MarkerDots::Hidden;
            }
        }
        chart.solid = Some(Solid {
            bars: if has_bars {
                SolidBar::Pyramid
            } else {
                SolidBar::Box
            },
            tilt: Bounded::new(-15),
            turn: Bounded::new(200),
            perspective: Bounded::new(30),
            height: Bounded::new(80),
            depth: Bounded::new(150),
            gap: if kind == ChartKind::Pie {
                None
            } else {
                Bounded::new(40)
            },
            angles: SolidAngles::Free,
        });
        let xml = written(&chart);
        assert!(xml.contains(tag) && xml.contains("<c:view3D>"), "{kind:?}");
        let (back, losses) = chart_of(&xml);
        assert_eq!((back.solid, losses), (chart.solid, vec![]), "{kind:?}");
        assert_eq!(back.series, chart.series, "{kind:?}");
    }
    // A kind the user chose since has no 3D form, and the part stays whole.
    let mut chart = sample(ChartKind::Scatter);
    chart.solid = Some(Solid::default());
    assert!(!written(&chart).contains("3D"));
}

/// A kind Ambre does not draw is named.
#[test]
fn a_kind_ambre_does_not_draw_is_named() {
    for (tags, kind) in [
        (&["bubbleChart"][..], ForeignKind::Bubble),
        (&["radarChart"], ForeignKind::Radar),
        (&["stockChart"], ForeignKind::Stock),
        (&["surface3DChart"], ForeignKind::Surface),
        (&["barChart", "pieChart"], ForeignKind::Mixed),
        (&["barChart", "scatterChart"], ForeignKind::Mixed),
        (&[], ForeignKind::Mixed),
    ] {
        let groups: String = tags.iter().map(|tag| format!("<c:{tag}/>")).collect();
        let xml = part(&format!("<c:plotArea>{groups}</c:plotArea>"));
        assert_eq!(reading(&xml), Reading::Foreign(kind), "{tags:?}");
    }
}

/// Each thing the chart loses is named once, whatever holds it.
#[test]
fn a_loss_is_named_once() {
    let series = |at: u32, more: &str| {
        format!(
            "<c:ser><c:idx val=\"{at}\"/><c:order val=\"{at}\"/>{more}\
             <c:val><c:numLit><c:ptCount val=\"1\"/><c:pt idx=\"0\"><c:v>4</c:v></c:pt>\
             </c:numLit></c:val></c:ser>"
        )
    };
    let trend = "<c:trendline/><c:errBars/>";
    let plot = |group: &str| part(&format!("<c:plotArea>{group}</c:plotArea>"));
    let xml = plot(&format!(
        "<c:lineChart><c:grouping val=\"stacked\"/>{}{}<c:hiLowLines/><c:axId val=\"1\"/>\
         <c:axId val=\"2\"/></c:lineChart><c:catAx><c:axId val=\"1\"/><c:delete val=\"1\"/>\
         </c:catAx><c:valAx><c:axId val=\"2\"/><c:scaling><c:logBase val=\"10\"/>\
         <c:orientation val=\"maxMin\"/></c:scaling></c:valAx><c:dTable/>",
        series(0, trend),
        series(1, trend)
    ));
    let (chart, losses) = chart_of(&xml);
    assert_eq!(chart.look.kind, ChartKind::Area);
    assert_eq!(chart.look.stacking, Stacking::Stacked);
    let wanted = [
        ChartLoss::DropLines,
        ChartLoss::StackedLines,
        ChartLoss::HiddenAxis,
        ChartLoss::ReversedAxis,
        ChartLoss::LogScale,
        ChartLoss::TrendLine,
        ChartLoss::ErrorBars,
        ChartLoss::DataTable,
    ];
    assert_eq!(losses, wanted);

    // A slice in the colour of its place loses nothing, another does.
    let slice = |accent: u32| {
        let point = format!(
            "<c:dPt><c:idx val=\"0\"/><c:spPr><a:solidFill><a:schemeClr val=\"accent{accent}\"/>\
             </a:solidFill></c:spPr></c:dPt>"
        );
        let group = format!("<c:pieChart>{}</c:pieChart>", series(0, &point));
        chart_of(&plot(&group)).1
    };
    assert_eq!(slice(1), [ChartLoss::PartLabels][..0]);
    assert_eq!(slice(3), [ChartLoss::PointColour]);
}

/// A count is no size to trust: a part of a few bytes asks for no memory.
#[test]
fn a_hostile_count_of_points_holds_no_memory() {
    let group = "<c:barChart><c:ser><c:val><c:numLit><c:ptCount val=\"4000000000\"/>\
                 <c:pt idx=\"2\"><c:v>4</c:v></c:pt><c:pt idx=\"3999999999\"><c:v>5</c:v></c:pt>\
                 </c:numLit></c:val></c:ser></c:barChart>";
    let (chart, losses) = chart_of(&part(&format!("<c:plotArea>{group}</c:plotArea>")));
    assert_eq!(
        chart.series[0].values.cells.len(),
        crate::reading::MAX_POINTS
    );
    assert_eq!(losses, [ChartLoss::LongSeries]);
}

/// The part Excel wrote, in a file of the calamine corpus.
#[test]
fn a_chart_of_excel_reads() {
    let (chart, losses) = chart_of(&part_of(
        include_bytes!("../../../ambre-xlsx/tests/fixtures/calamine/any_sheets.xlsx"),
        "xl/charts/chart1.xml",
    ));
    assert_eq!(losses, []);
    assert_eq!(chart.look.kind, ChartKind::Columns);
    assert_eq!(chart.look.legend, LegendPlace::Below);
    // 219 hundredths of a bar beside two bars.
    assert_eq!(chart.look.gap.get(), 52);
    assert_eq!(chart.look.main.grid, GridLines::Shown);
    let [first, second] = chart.series.as_slice() else {
        panic!("two series")
    };
    let range = first.values.range.as_ref().map(Validated::as_str);
    assert_eq!(range, Some("Visible!$A$1:$A$3"));
    assert_eq!(second.values.cells, numbers(None, &[2.0, 4.0, 6.0]).cells);
    // The colours of the theme are those of the places.
    assert_eq!((first.look, second.look), Default::default());
}

/// The part LibreOffice wrote, in a deck of ours it saved again.
#[test]
fn a_chart_of_libreoffice_reads() {
    let (chart, losses) = chart_of(&part_of(
        include_bytes!("../../../ambre-pptx/tests/fixtures/generated/libreoffice.pptx"),
        "ppt/charts/chart1.xml",
    ));
    assert_eq!(losses, []);
    assert_eq!(chart.look.title, Some(text("Units")));
    assert_eq!(chart.look.legend, LegendPlace::Hidden);
    let [series] = chart.series.as_slice() else {
        panic!("one series")
    };
    assert_eq!(series.across.cells, labels(None, &["North", "South"]).cells);
    assert_eq!(
        series.look.colour,
        Some(Rgb::from_channels(0x4f, 0x81, 0xbd))
    );
}

/// The round trip over any chart the model holds.
#[cfg(not(target_arch = "wasm32"))]
mod properties {
    use proptest::prelude::*;

    use super::*;

    fn cells() -> impl Strategy<Value = Vec<Option<f64>>> {
        prop::collection::vec(prop::option::of(-1e12..1e12_f64), 1..6)
    }

    proptest! {
        /// The values, the names and the gap survive, and a
        /// second trip changes nothing.
        #[test]
        fn a_second_trip_changes_nothing(
            kind in prop::sample::select(ChartKind::ALL.to_vec()),
            stacking in prop::sample::select(vec![Stacking::Apart, Stacking::Stacked, Stacking::Full]),
            gap in 0_u8..=80,
            names in prop::collection::vec("[ -~é\\t]{0,12}", 1..5),
            values in cells(),
        ) {
            let mut chart = sample(kind);
            chart.look.stacking = stacking;
            chart.look.gap = Bounded::new(gap).expect("a gap");
            let series = names.iter().map(|name| FileSeries {
                name: labels(Some("S!$A$1"), &[name]),
                values: FileCells {
                    range: None,
                    cells: values
                        .iter()
                        .map(|v| v.and_then(Bounded::new).map_or(FileCell::Empty, FileCell::Number))
                        .collect(),
                },
                ..FileSeries::default()
            });
            chart.series = series.collect();
            let (once, _) = chart_of(&written(&chart));
            prop_assert_eq!(once.look.drawn_stacking(), chart.look.drawn_stacking());
            for (read, wrote) in once.series.iter().zip(&chart.series) {
                prop_assert_eq!(&read.values, &wrote.values);
                prop_assert_eq!(&read.name, &wrote.name);
            }
            prop_assert_eq!(once.series.len(), chart.series.len());
            let (twice, _) = chart_of(&written(&once));
            prop_assert_eq!(twice, once);
        }
    }
}
