//! The charts of a sheet, out to a file and back.

use ambre_chart::{
    ChartKind, ChartLook, ChartLoss, FileCell, FileCells, FileChart, FileSeries, ForeignKind, Solid,
};
use ambre_core::index::Pos;
use ambre_core::{Bounded, Count, Payload, Point, Px, Size, Validated};

use crate::cellref::{CellRange, CellRef};
use crate::floating::{Anchor, Corner, Floating, FloatingKind, Tie};
use crate::model::{Cell, ColumnWidth, Content, RowHeight, Sheet, StyleId, Value, Workbook};
use crate::opc::{self, Package, PackageWriter, PartName, RelKind, RelTarget};
use crate::picture::Media;
use crate::report::{Outcome, XlsxConstruct};
use crate::{Imported, read, read_ods, write, write_ods};

fn chart(kind: ChartKind) -> FileChart {
    FileChart {
        look: ChartLook {
            kind,
            ..ChartLook::default()
        },
        series: vec![FileSeries {
            values: FileCells {
                range: Some(Validated::new("Sheet1!$B$2:$B$3")),
                cells: [1.0, 2.0]
                    .into_iter()
                    .filter_map(Bounded::new)
                    .map(FileCell::Number)
                    .collect(),
            },
            ..FileSeries::default()
        }],
        ..FileChart::default()
    }
}

fn corner(row: u32, col: u32) -> Corner {
    Corner {
        cell: CellRef::new(Pos::new(row), Pos::new(col)).expect("a cell of the sheet"),
        inset: Point::new(Px::new(4.0), Px::new(7.0)),
    }
}

fn floating(anchor: Anchor, chart: FileChart) -> Floating {
    Floating {
        anchor,
        description: "Sales & <more>".to_owned(),
        kind: FloatingKind::Chart(Box::new(chart)),
    }
}

fn workbook(sheets: Vec<Vec<Floating>>) -> Workbook {
    let sheets = sheets.into_iter().enumerate().map(|(at, floating)| {
        let name = Validated::parse(format!("Sheet{}", at + 1)).expect("a sheet name");
        let mut sheet = Sheet::named(name);
        sheet.floating = floating;
        sheet
    });
    Workbook {
        sheets: sheets.collect(),
        styles: Vec::new(),
        media: Media::new(),
    }
}

fn back(book: &Workbook) -> Imported {
    let written = write(book).expect("a workbook that writes");
    read(&written.bytes).expect("a workbook that reads")
}

/// Each way to hold to the cells comes back as it left, with the chart, its
/// words and the order of the stack.
#[test]
fn a_chart_comes_back_where_it_stood() {
    let size = Size::new(Px::new(480.0), Px::new(288.0));
    let at = Point::new(Px::new(10.0), Px::new(20.0));
    let between = |tie| Anchor::Between {
        from: corner(1, 2),
        to: corner(9, 7),
        tie,
    };
    let sheets = vec![
        vec![
            floating(
                Anchor::Corner {
                    from: corner(3, 1),
                    size,
                },
                chart(ChartKind::Lines),
            ),
            floating(between(Tie::MovesAndSizes), chart(ChartKind::Pie)),
            floating(between(Tie::Moves), chart(ChartKind::Area)),
        ],
        vec![
            floating(between(Tie::Stays), chart(ChartKind::Bars)),
            floating(Anchor::Page { at, size }, chart(ChartKind::Columns)),
        ],
    ];
    let book = workbook(sheets);
    let Imported { workbook, report } = back(&book);
    for (was, is) in book.sheets.iter().zip(&workbook.sheets) {
        assert_eq!(was.floating, is.floating);
    }
    let carried = report.count(XlsxConstruct::Chart, Outcome::Carried);
    assert_eq!(carried, Count::new(5));
    assert!(report.is_lossless());
}

/// An OpenDocument file keeps each chart, its ranges and its place. It has two
/// ways to hold to the cells, so a chart that only moves holds to its corner.
#[test]
fn a_chart_comes_back_from_an_open_document() {
    let size = Size::new(Px::new(480.0), Px::new(288.0));
    let at = Point::new(Px::new(10.0), Px::new(20.0));
    let between = |tie| Anchor::Between {
        from: corner(1, 2),
        to: corner(9, 7),
        tie,
    };
    let kind = || chart(ChartKind::Lines);
    let on_corner = |from| Anchor::Corner { from, size };
    let first = vec![
        floating(on_corner(corner(3, 1)), kind()),
        floating(on_corner(corner(3, 1)), chart(ChartKind::Doughnut)),
        floating(between(Tie::MovesAndSizes), chart(ChartKind::Pie)),
    ];
    let second = vec![
        floating(between(Tie::Moves), kind()),
        floating(between(Tie::Stays), kind()),
        floating(Anchor::Page { at, size }, kind()),
    ];
    let mut book = workbook(vec![first, second]);
    // One corner lies under a merge, and one on a cell with a value.
    let sheet = book.sheets.first_mut().expect("a sheet");
    let cell = |row, col| corner(row, col).cell;
    sheet.merges = vec![CellRange::spanning(cell(1, 1), cell(1, 4))];
    sheet.cells = vec![Cell {
        at: cell(3, 1),
        content: Content::Value(Value::Number(5.0)),
        style: StyleId::DEFAULT,
    }];
    let written = write_ods(&book).expect("a workbook that writes");
    let Imported { workbook, report } = read_ods(&written.bytes).expect("one that reads");
    let sheet = |at: usize| workbook.sheets.get(at).expect("a sheet");
    let was = |at: usize| book.sheets.get(at).expect("a sheet");
    // A reader meets the charts by cell, and stacks them as they were.
    assert_eq!(sheet(0).floating, was(0).floating);
    assert_eq!(sheet(0).cells, was(0).cells);
    assert_eq!(sheet(0).merges, was(0).merges);
    let anchors: Vec<_> = sheet(1).floating.iter().map(|one| one.anchor).collect();
    let size_of = was(1).size_of(&between(Tie::Moves));
    assert_eq!(
        anchors,
        [
            Anchor::Corner {
                from: corner(1, 2),
                size: size_of
            },
            Anchor::Page {
                at: was(1).place_of(corner(1, 2)),
                size: size_of
            },
            Anchor::Page { at, size },
        ]
    );
    let carried = report.count(XlsxConstruct::Chart, Outcome::Carried);
    assert_eq!(carried, Count::new(6));
}

/// The files of two other writers hold the same charts. LibreOffice names a
/// radar and a stock chart, which Ambre does not draw, as `XlsxWriter` does.
#[test]
fn the_charts_of_two_writers_read_alike() {
    let xlsx = include_bytes!("../../tests/fixtures/generated/charts.xlsx").to_vec();
    let ods = include_bytes!("../../tests/fixtures/generated/charts.ods").to_vec();
    let from_xlsx = read(&Payload::new(xlsx)).expect("a workbook that reads");
    let from_ods = read_ods(&Payload::new(ods)).expect("a spreadsheet that reads");
    let ranges = |book: &Imported| -> Vec<(ChartKind, Vec<Option<String>>)> {
        let sheet = book.workbook.sheets.first().expect("a sheet");
        let charts = sheet.floating.iter().map(|one| {
            let FloatingKind::Chart(chart) = &one.kind else {
                panic!("a chart");
            };
            let of = |series: &FileSeries| {
                let range = series.values.range.as_ref();
                range.map(|range| range.as_str().replace('$', ""))
            };
            (chart.look.kind, chart.series.iter().map(of).collect())
        });
        charts.collect()
    };
    let read = ranges(&from_xlsx);
    assert_eq!(read.len(), 15);
    assert_eq!(read, ranges(&from_ods));
    for book in [&from_xlsx, &from_ods] {
        for kind in [ForeignKind::Radar, ForeignKind::Stock] {
            let named = XlsxConstruct::ForeignChart(kind);
            assert_eq!(book.report.count(named, Outcome::Dropped), Count::new(1));
        }
    }
}

/// The size of a chart held by two corners follows the lines the sheet sizes.
#[test]
fn a_chart_between_two_cells_follows_the_sized_lines() {
    let mut book = workbook(vec![Vec::new()]);
    let sheet = book.sheets.first_mut().expect("a sheet");
    sheet.column_widths = vec![ColumnWidth {
        first: Pos::new(1),
        last: Pos::new(20),
        width: Px::new(100.0),
    }];
    sheet.row_heights = vec![RowHeight {
        row: Pos::new(2),
        height: Px::new(50.0),
    }];
    let anchor = Anchor::Between {
        from: corner(0, 0),
        to: corner(4, 3),
        tie: Tie::Moves,
    };
    let size = sheet.size_of(&anchor);
    assert_eq!(size, Size::new(Px::new(264.0), Px::new(110.0)));
}

/// `CHART-053`: a workbook with a chart holds the theme its colours name, and
/// a workbook without one holds none.
#[test]
fn a_workbook_with_a_chart_holds_its_theme() {
    let anchor = Anchor::Corner {
        from: corner(0, 0),
        size: Size::new(Px::new(300.0), Px::new(200.0)),
    };
    let one = vec![floating(anchor, chart(ChartKind::Columns))];
    for (floating, holds) in [(one, true), (Vec::new(), false)] {
        let written = write(&workbook(vec![floating])).expect("a workbook that writes");
        let mut package = Package::open(written.bytes.as_bytes()).expect("a package");
        let name = PartName::new("xl/theme/theme1.xml").expect("a part name");
        let theme = package.part(&name).expect("a part that reads");
        assert_eq!(theme.is_some(), holds);
    }
}

/// A 3D chart draws flat, so the report names it.
#[test]
fn a_3d_chart_is_named_in_the_report() {
    let mut solid = chart(ChartKind::Columns);
    solid.solid = Some(Solid::default());
    let anchor = Anchor::Corner {
        from: corner(0, 0),
        size: Size::new(Px::new(300.0), Px::new(200.0)),
    };
    let report = back(&workbook(vec![vec![floating(anchor, solid)]])).report;
    let named = report.count(XlsxConstruct::SolidChart, Outcome::Approximated);
    assert_eq!(named, Count::new(1));
}

const RELS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
const FRAME: &str = "<xdr:graphicFrame><a:graphic><a:graphicData>\
    <c:chart r:id=\"ID\"/></a:graphicData></a:graphic></xdr:graphicFrame>";

/// The import of a workbook whose drawing holds `inside`, each `ID` of a
/// frame the relation to the part `target`, of type `kind`, holding `part`.
fn import(inside: &str, kind: &'static str, part: Option<&str>) -> Imported {
    let name = |text: &str| PartName::new(text).expect("a part name");
    let bytes = |text: String| Payload::new(text.into_bytes());
    let mut package = PackageWriter::new();
    let book = name("xl/workbook.xml");
    let sheet = name("xl/worksheets/sheet1.xml");
    let drawing = name("xl/drawings/drawing1.xml");
    let chart = name("xl/charts/chart1.xml");
    package.relate(
        &opc::root(),
        RelKind::OFFICE_DOCUMENT,
        RelTarget::Part(book.clone()),
    );
    let office = |last: &'static str| match last {
        "worksheet" => RelKind::new(
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet",
        ),
        _ => RelKind::new(
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing",
        ),
    };
    let first = package.relate(&book, office("worksheet"), RelTarget::Part(sheet.clone()));
    package.relate(&sheet, office("drawing"), RelTarget::Part(drawing.clone()));
    let id = package.relate(&drawing, RelKind::new(kind), RelTarget::Part(chart.clone()));
    package.part(
        book,
        None,
        bytes(format!(
            "<workbook xmlns:r=\"x\"><sheets><sheet name=\"A\" r:id=\"{}\"/></sheets></workbook>",
            first.as_str()
        )),
    );
    package.part(sheet, None, bytes("<worksheet/>".to_owned()));
    let corner = "<xdr:col>0</xdr:col><xdr:row>0</xdr:row>";
    package.part(
        drawing,
        None,
        bytes(format!(
            "<xdr:wsDr \
             xmlns:xdr=\"http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing\" \
             xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
             xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" \
             xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" \
             xmlns:r=\"{}\"><xdr:twoCellAnchor><xdr:from>{corner}</xdr:from>\
             <xdr:to>{corner}</xdr:to>{}</xdr:twoCellAnchor></xdr:wsDr>",
            RELS.trim_end_matches('/'),
            inside.replace("ID", id.as_str())
        )),
    );
    if let Some(part) = part {
        package.part(chart, None, bytes(part.to_owned()));
    }
    let bytes = package.finish().expect("a package");
    read(&bytes.into_role()).expect("a workbook that reads")
}

const CHART: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart";
const CHART_EX: &str = "http://schemas.microsoft.com/office/2014/relationships/chartEx";

fn plot(tags: &str) -> String {
    format!(
        "<c:chartSpace xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\">\
         <c:chart><c:plotArea>{tags}</c:plotArea></c:chart></c:chartSpace>"
    )
}

/// The report names a chart Ambre does not draw, and what a drawn one lacks.
#[test]
fn a_chart_that_does_not_come_in_is_named() {
    let count = |imported: &Imported, construct, outcome| imported.report.count(construct, outcome);
    let one = Count::new(1);
    let radar = import(FRAME, CHART, Some(&plot("<c:radarChart/>")));
    let named = XlsxConstruct::ForeignChart(ForeignKind::Radar);
    assert_eq!(count(&radar, named, Outcome::Dropped), one);
    let newer = format!(
        "<mc:AlternateContent><mc:Choice>{FRAME}</mc:Choice>\
         <mc:Fallback><xdr:sp/></mc:Fallback></mc:AlternateContent>"
    );
    let newer = import(&newer, CHART_EX, Some("<x/>"));
    let named = XlsxConstruct::ForeignChart(ForeignKind::Later);
    assert_eq!(count(&newer, named, Outcome::Dropped), one);
    assert_eq!(
        count(&newer, XlsxConstruct::Shape, Outcome::Dropped),
        Count::ZERO
    );
    let trend = "<c:barChart><c:ser><c:trendline/></c:ser></c:barChart>";
    let trend = import(FRAME, CHART, Some(&plot(trend)));
    let named = XlsxConstruct::ChartPart(ChartLoss::TrendLine);
    assert_eq!(count(&trend, named, Outcome::Dropped), one);
    assert_eq!(count(&trend, XlsxConstruct::Chart, Outcome::Carried), one);
}

/// A chart whose part is broken costs itself, not the workbook. A
/// part cited twice is read once.
#[test]
fn a_broken_chart_leaves_the_workbook() {
    for part in ["", "<c:chartSpace", "<x/>"] {
        let imported = import(FRAME, CHART, Some(part));
        assert_eq!(imported.workbook.sheets[0].floating, []);
        let dropped = imported
            .report
            .count(XlsxConstruct::Chart, Outcome::Dropped);
        assert_eq!(dropped, Count::new(1), "{part:?}");
    }
    let twice = import(&FRAME.repeat(2), CHART, Some(&plot("<c:barChart/>")));
    assert_eq!(twice.workbook.sheets[0].floating.len(), 1);
}
