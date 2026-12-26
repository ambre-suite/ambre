//! The chart document, read from the files of LibreOffice and from those this
//! crate writes.

use ambre_chart::{
    AxisSide, BarOrder, ChartKind, ChartLook, ChartLoss, ChartText, EmptyCells, FileAcross,
    FileCell, FileCells, FileChart, FileSeries, ForeignKind, GridLines, LegendPlace, MarkerDots,
    SeriesLook, SeriesShape, Smoothing, Solid, SolidAngles, SolidBar, Stacking, ValueLabels,
};
use ambre_core::{Bounded, Payload, Px, Rgb, Size, Validated};

use ambre_opc::PartName;
use ambre_opc::odf::{self, OdfType};

use super::{read, write};
use crate::reading::Reading;

fn chart_of(xml: &[u8]) -> (FileChart, Vec<ChartLoss>) {
    match read(&Payload::new(xml.to_vec())).expect("a chart document") {
        Reading::Chart { chart, losses } => (*chart, losses),
        Reading::Foreign(kind) => panic!("{kind:?}"),
    }
}

/// The chart document `number` of the file LibreOffice wrote.
fn object(number: u32) -> Vec<u8> {
    let file = include_bytes!("../../../ambre-xlsx/tests/fixtures/generated/charts.ods");
    let name = PartName::new(&format!("Object {number}/content.xml")).expect("a part name");
    let mut package = odf::open(file, OdfType::SPREADSHEET).expect("a package");
    let part = package.part(&name).expect("a part that reads");
    part.expect("the chart of the file").as_bytes().to_vec()
}

fn back(chart: &FileChart) -> (FileChart, Vec<ChartLoss>) {
    let size = Size::new(Px::new(480.0), Px::new(288.0));
    chart_of(write(chart, size).part.as_bytes())
}

fn text(words: &str) -> Validated<ChartText> {
    Validated::new(words)
}

fn numbers(range: Option<&str>, values: &[f64]) -> FileCells {
    let cell = |value: &f64| Bounded::new(*value).map_or(FileCell::Empty, FileCell::Number);
    FileCells {
        range: range.map(Validated::new),
        cells: values.iter().map(cell).collect(),
    }
}

fn labels(range: Option<&str>, labels: &[&str]) -> FileCells {
    FileCells {
        range: range.map(Validated::new),
        cells: labels.iter().map(|l| FileCell::Text(text(l))).collect(),
    }
}

/// A chart of two series as `kind`, over a sheet or over its own values.
fn sample(kind: ChartKind, cites: bool) -> FileChart {
    let at = |range: &str| cites.then(|| range.to_owned());
    let series = |column: &str, values: &[f64]| FileSeries {
        name: labels(
            at(&format!("Data.{column}1")).as_deref(),
            &["Name & <more>"],
        ),
        across: if kind == ChartKind::Scatter {
            numbers(at("Data.A2:Data.A4").as_deref(), &[1.0, 2.5, 4.0])
        } else {
            labels(at("Data.A2:Data.A4").as_deref(), &["Jan", "Feb", "Mar"])
        },
        values: numbers(
            at(&format!("Data.{column}2:Data.{column}4")).as_deref(),
            values,
        ),
        look: SeriesLook::default(),
    };
    FileChart {
        look: ChartLook {
            kind,
            ..ChartLook::default()
        },
        across: match kind {
            ChartKind::Scatter => FileAcross::Numbers,
            _ => FileAcross::Labels,
        },
        series: vec![
            series("B", &[1.0, f64::NAN, 3.5]),
            series("C", &[-2.0, 0.1, 1e9]),
        ],
        ..FileChart::default()
    }
}

/// Each kind and each setting comes back as it left, over a sheet and over
/// the values of the chart itself.
#[test]
fn a_written_document_reads_back_the_same() {
    for (kind, cites) in ChartKind::ALL
        .into_iter()
        .flat_map(|kind| [(kind, true), (kind, false)])
    {
        let mut chart = sample(kind, cites);
        if kind == ChartKind::Combined {
            chart.series[0].look.shape = Some(SeriesShape::Area);
            chart.series[1].look.shape = Some(SeriesShape::Line);
            chart.series[1].look.side = AxisSide::Second;
            chart.look.second.title = Some(text("Share"));
            chart.look.second.highest = Bounded::new(0.5);
        }
        if !kind.is_round() {
            chart.look.main.title = Some(text("Sales"));
            chart.look.main.lowest = Bounded::new(-5.0);
            chart.look.main.step = Bounded::new(2.5);
            chart.look.main.grid = GridLines::Hidden;
            chart.look.across.title = Some(text("Month"));
            chart.series[1].look.colour = Some(Rgb::from_channels(18, 52, 86));
        }
        chart.look.title = Some(text("A \"title\""));
        chart.look.legend = LegendPlace::Right;
        chart.look.labels = Some(ValueLabels::Value);
        chart.look.empty = EmptyCells::Joined;
        let lost = match kind {
            ChartKind::Doughnut => vec![ChartLoss::OuterRings],
            _ => vec![],
        };
        assert_eq!(back(&chart), (chart, lost), "{kind:?}");
    }
}

#[test]
fn the_stacks_the_lines_the_dates_and_the_order_read_back() {
    for kind in ChartKind::ALL.into_iter().filter(|kind| kind.stacks()) {
        for stacking in [Stacking::Stacked, Stacking::Full] {
            let mut chart = sample(kind, true);
            chart.look.stacking = stacking;
            if kind != ChartKind::Area {
                chart.look.gap = Bounded::new(50).expect("a gap");
            }
            assert_eq!(back(&chart).0.look, chart.look, "{kind:?}");
        }
    }
    let mut chart = sample(ChartKind::Lines, true);
    chart.across = FileAcross::Dates;
    chart.series[0].look.markers = MarkerDots::Hidden;
    chart.series[1].look.smoothing = Smoothing::Smooth;
    assert_eq!(back(&chart), (chart, vec![]));
    let mut chart = sample(ChartKind::Bars, true);
    for order in [BarOrder::FromFoot, BarOrder::FromTop] {
        chart.look.order = order;
        assert_eq!(back(&chart), (chart.clone(), vec![]), "{order:?}");
    }
}

/// OpenDocument keeps the solids of a 3D chart. Its angles are a matrix, so
/// they go, and both ways say it.
#[test]
fn a_3d_chart_keeps_its_solids_and_names_its_angles() {
    let mut chart = sample(ChartKind::Columns, true);
    let kept = Solid {
        bars: SolidBar::Cone,
        angles: SolidAngles::Right,
        ..Solid::default()
    };
    chart.solid = Some(Solid {
        turn: Bounded::new(40),
        ..kept
    });
    let written = write(&chart, Size::new(Px::new(480.0), Px::new(288.0)));
    assert_eq!(written.losses, [ChartLoss::SolidView]);
    let (read, losses) = chart_of(written.part.as_bytes());
    assert_eq!(read.solid, Some(kept));
    assert_eq!(losses, [ChartLoss::SolidView]);
}

/// The columns of LibreOffice, whose colours an Excel file set.
/// LibreOffice draws an empty chart for a number format on another element.
#[test]
fn only_an_axis_and_a_series_name_a_number_format() {
    let size = Size::new(Px::new(480.0), Px::new(288.0));
    let written = write(&sample(ChartKind::Columns, true), size);
    let part = String::from_utf8(written.part.as_bytes().to_vec()).unwrap();
    let styles = part.split("<style:style style:name=\"").skip(1);
    for style in styles {
        let (name, rest) = style.split_once('"').unwrap();
        let has_format = rest.split_once('>').unwrap().0.contains("data-style-name");
        let may = ["across", "main", "second"].contains(&name) || name.starts_with("series");
        assert_eq!(has_format, may, "{name}");
    }
}

/// A chart of a sheet takes its values from the document around it, and a
/// chart of a board from its own table.
#[test]
fn a_chart_that_cites_cells_follows_them_and_keeps_a_typed_name() {
    let size = Size::new(Px::new(480.0), Px::new(288.0));
    let mut chart = sample(ChartKind::Columns, true);
    let typed = labels(None, &["the \"best\" one"]);
    chart.series.first_mut().unwrap().name = typed.clone();
    let part = write(&chart, size).part;
    let part = std::str::from_utf8(part.as_bytes()).unwrap();
    assert!(part.contains("xlink:href=\"..\""));
    assert_eq!(back(&chart).0.series.first().unwrap().name, typed);

    let part = write(&sample(ChartKind::Columns, false), size).part;
    let part = std::str::from_utf8(part.as_bytes()).unwrap();
    assert!(!part.contains("xlink:href"));
}

#[test]
fn the_columns_of_libreoffice_read_whole() {
    let (chart, losses) = chart_of(&object(1));
    assert_eq!(losses, []);
    assert_eq!(chart.look.kind, ChartKind::Columns);
    assert_eq!(chart.look.title, Some(text("column")));
    assert_eq!(chart.look.legend, LegendPlace::Right);
    // 150 hundredths of a bar beside three bars: a third of the place.
    assert_eq!(chart.look.gap.get(), 33);
    let first = &chart.series[0];
    assert_eq!(first.name, labels(Some("Data.B1:Data.B1"), &["North"]));
    assert_eq!(
        first.values,
        numbers(
            Some("Data.B2:Data.B7"),
            &[120.0, 133.0, 146.0, 159.0, 172.0, 185.0]
        )
    );
    assert_eq!(
        first.across,
        labels(
            Some("Data.A2:Data.A7"),
            &["Jan", "Feb", "Mar", "Apr", "May", "Jun"]
        )
    );
    assert_eq!(first.look.colour, Some(Rgb::from_bits(0x4f_81_bd)));
}

#[test]
fn the_combined_chart_of_libreoffice_keeps_its_second_axis() {
    let (chart, _) = chart_of(&object(16));
    assert_eq!(chart.look.kind, ChartKind::Combined);
    let last = chart.series.last().expect("four series");
    assert_eq!(last.look.shape, Some(SeriesShape::Line));
    assert_eq!(last.look.side, AxisSide::Second);
    assert_eq!(last.look.markers, MarkerDots::Hidden);
    assert_eq!(last.name.cells, [FileCell::Text(text("Second"))]);
}

#[test]
fn the_settings_of_libreoffice_come_in_and_their_losses_are_named() {
    let (chart, losses) = chart_of(&object(15));
    let look = chart.look;
    assert_eq!(look.labels, Some(ValueLabels::Value));
    assert_eq!(look.main.lowest, Bounded::new(-20.0));
    assert_eq!(look.main.highest, Bounded::new(250.0));
    assert_eq!(look.main.step, Bounded::new(50.0));
    assert_eq!(look.main.title, Some(text("Sales")));
    for loss in [
        ChartLoss::TrendLine,
        ChartLoss::LegendPlace,
        ChartLoss::AxisFormat,
    ] {
        assert!(losses.contains(&loss), "{loss:?} in {losses:?}");
    }
}

/// A scatter reads its X from the first series that names one.
#[test]
fn the_scatter_of_libreoffice_shares_its_x() {
    let (chart, losses) = chart_of(&object(11));
    assert_eq!(chart.look.kind, ChartKind::Scatter);
    assert_eq!(losses, []);
    let x = Some(Validated::new("Data.B2:Data.B7"));
    assert_eq!(chart.series.len(), 3);
    for series in &chart.series {
        assert_eq!(series.across.range, x);
        assert_eq!(series.values.cells.len(), 6);
    }
}

const SPACES: &str = "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
    xmlns:chart=\"urn:oasis:names:tc:opendocument:xmlns:chart:1.0\" \
    xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\"";

fn document(class: &str, table: &str) -> String {
    format!(
        "<office:document-content {SPACES}><office:body><office:chart>\
         <chart:chart chart:class=\"chart:{class}\"><chart:plot-area>\
         <chart:series chart:values-cell-range-address=\"local-table.$B$2:.$B$3\"/>\
         </chart:plot-area><table:table>{table}</table:table>\
         </chart:chart></office:chart></office:body></office:document-content>"
    )
}

#[test]
fn a_kind_ambre_does_not_draw_is_named() {
    for (class, kind) in [
        ("radar", ForeignKind::Radar),
        ("filled-radar", ForeignKind::Radar),
        ("bubble", ForeignKind::Bubble),
        ("stock", ForeignKind::Stock),
        ("surface", ForeignKind::Surface),
        ("gantt", ForeignKind::Later),
    ] {
        let part = Payload::new(document(class, "").into_bytes());
        assert_eq!(read(&part), Ok(Reading::Foreign(kind)));
    }
}

/// A file counts what it likes: a cell repeated four billion times makes no
/// table of that size.
#[test]
fn a_hostile_count_makes_no_large_table() {
    let cell = "<table:table-cell table:number-columns-repeated=\"4000000000\" \
        office:value-type=\"float\" office:value=\"7\"/>";
    let row = format!("<table:table-row>{cell}{cell}</table:table-row>");
    let (chart, _) = chart_of(document("bar", &row.repeat(3)).as_bytes());
    assert_eq!(chart.series[0].values, numbers(None, &[7.0, 7.0, 7.0]));
}
