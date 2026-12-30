//! A chart written into a deck and read back.

use ambre_chart::{ChartLook, FileCell, FileCells, FileChart, FileSeries};
use ambre_core::{Bounded, PrintLength, Pt, Radians, Validated};
use ambre_xlsx::model::{Content, Value};

use crate::model::{Deck, DeckChart, Item, Placement, Slide, SlidePoint, SlideSize};
use crate::opc::{Package, PartName};

fn text(words: &str) -> FileCell {
    FileCell::Text(Validated::parse(words.to_owned()).expect("a short text"))
}

fn number(value: f64) -> FileCell {
    FileCell::Number(Bounded::try_new(value).expect("a finite number"))
}

fn held(cells: Vec<FileCell>) -> FileCells {
    FileCells { range: None, cells }
}

/// Two series that share their labels, the second one with a hole.
fn chart() -> FileChart {
    let labels = || held(vec![text("North"), text("South"), text("East")]);
    let series = |name: &str, values| FileSeries {
        name: held(vec![text(name)]),
        across: labels(),
        values: held(values),
        ..FileSeries::default()
    };
    FileChart {
        look: ChartLook {
            title: Some(Validated::parse("Sales".to_owned()).expect("a title")),
            ..ChartLook::default()
        },
        series: vec![
            series("2025", vec![number(3.0), number(5.0), number(4.5)]),
            series("2026", vec![number(1.0), FileCell::Empty, number(2.0)]),
        ],
        ..FileChart::default()
    }
}

fn deck(charts: Vec<FileChart>) -> Deck {
    let pt = PrintLength::<Pt>::new;
    let items = charts
        .into_iter()
        .map(|chart| {
            Item::Chart(Box::new(DeckChart {
                name: "Sales".to_owned(),
                at: Placement {
                    origin: SlidePoint {
                        x: pt(72.0),
                        y: pt(36.0),
                    },
                    width: pt(360.0),
                    height: pt(216.0),
                    rotation: Radians::ZERO,
                },
                description: Validated::new("Sales of \"two\" years".to_owned()),
                chart,
            }))
        })
        .collect();
    Deck {
        size: SlideSize::WIDESCREEN,
        slides: vec![Slide {
            items,
            ..Slide::default()
        }],
    }
}

/// A chart leaves with its place, its look and its values, and comes back
/// the same (`CHART-030`).
#[test]
fn a_chart_of_a_deck_comes_back_as_it_left() {
    let deck = deck(vec![chart(), chart()]);
    let file = crate::write(&deck).expect("the deck writes");
    let read = crate::read(file.as_bytes()).expect("the deck reads");
    assert_eq!(read.deck.slides[0].items, deck.slides[0].items);
    assert_eq!(read.report.entries(), &[]);
}

/// The workbook a chart embeds holds the values of the chart and nothing
/// else, the labels its series share written once (`CHART-035`).
#[test]
fn the_workbook_of_a_chart_holds_its_values_alone() {
    let file = crate::write(&deck(vec![chart()])).expect("the deck writes");
    let mut package = Package::open(file.as_bytes()).expect("a package");
    let name = PartName::new("/ppt/embeddings/Microsoft_Excel_Sheet1.xlsx").expect("a name");
    let book = package
        .part(&name)
        .expect("the part reads")
        .expect("the chart embeds a workbook");
    let read = ambre_xlsx::read(&ambre_core::Payload::new(book.as_bytes().to_vec()))
        .expect("the workbook reads");
    let [sheet] = &read.workbook.sheets[..] else {
        panic!("one sheet: {:?}", read.workbook.sheets);
    };
    let cells: Vec<String> = sheet
        .cells
        .iter()
        .map(|cell| match &cell.content {
            Content::Value(Value::Text(text)) => format!("{}={text}", cell.at),
            Content::Value(Value::Number(number)) => format!("{}={number}", cell.at),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        cells,
        [
            "B1=2025", "C1=2026", "A2=North", "B2=3", "C2=1", "A3=South", "B3=5", "A4=East",
            "B4=4.5", "C4=2"
        ]
    );
    let part = PartName::new("/ppt/charts/chart1.xml").expect("a name");
    let xml = package.part(&part).expect("reads").expect("a chart part");
    let xml = String::from_utf8_lossy(xml.as_bytes()).into_owned();
    for cited in [
        "Sheet1!$A$2:$A$4",
        "Sheet1!$B$1",
        "Sheet1!$C$2:$C$4",
        "externalData",
    ] {
        assert!(xml.contains(cited), "{cited}: {xml}");
    }
}
