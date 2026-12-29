//! Tests of a chart as the view draws it, from values alone.

use ambre_chart::{ChartChoices, ChartKind, ChartLook, SeriesIn};
use ambre_client_core::DocumentLocale;
use ambre_core::Bounded;
use loro::LoroDoc;

use super::*;
use crate::logic::document::chart::ChartMap;
use crate::message::{ChartContent, ElementKey};
use ambre_core::id::Id;

fn word(word: &str) -> FileCell {
    FileCell::Text(Validated::new(word.to_owned()))
}

fn number(value: f64) -> FileCell {
    FileCell::Number(Bounded::new(value).expect("a finite number"))
}

fn view(content: &ChartContent) -> BoardChart {
    let doc = LoroDoc::new();
    let em = ambre_crdt::Fields::<ElementKey>::new(doc.get_map("e"));
    let mut counter = 0;
    ChartMap::create(&em, content, || {
        counter += 1;
        Ok(Id::from_text(format!("l{counter}")))
    })
    .expect("a chart is written");
    let forms = DocumentLocale::parse("fr").expect("a tag").forms();
    board_chart(
        &ChartRecord::read(&em),
        kurbo::Size::new(480.0, 320.0),
        forms,
    )
}

fn of_kind(kind: ChartKind, cells: Vec<Vec<FileCell>>) -> ChartContent {
    ChartContent {
        choices: ChartChoices {
            look: ChartLook {
                kind,
                ..ChartLook::default()
            },
            ..ChartChoices::default()
        },
        cells,
        ..ChartContent::default()
    }
}

/// `CHART-014`: a text among the numbers is a missing point, and its cell is
/// named, in columns and in rows.
#[test]
fn a_text_among_the_numbers_is_named() {
    let mut content = of_kind(
        ChartKind::Columns,
        vec![
            vec![FileCell::Empty, word("A"), word("B")],
            vec![word("x"), number(1.0), number(2.0)],
            vec![word("y"), word("soon"), number(4.0)],
        ],
    );
    let chart = view(&content);
    let at = chart.unread.expect("the cell is named");
    assert_eq!((&at.row, &at.column), (&chart.rows[2], &chart.columns[1]));
    content.series_in = SeriesIn::Rows;
    let chart = view(&content);
    let at = chart.unread.expect("the cell is named");
    assert_eq!((&at.row, &at.column), (&chart.rows[2], &chart.columns[1]));
}

/// A scatter reads its X in the first column, and names the first text there.
#[test]
fn a_scatter_reads_its_first_column_as_numbers() {
    let chart = view(&of_kind(
        ChartKind::Scatter,
        vec![
            vec![word("X"), word("Y")],
            vec![number(1.0), number(5.0)],
            vec![word("two"), number(6.0)],
            vec![number(3.0), number(7.0)],
        ],
    ));
    assert!(chart.drawing.blank().is_none());
    assert_eq!(chart.unread.expect("the X is named").row, chart.rows[2]);
}

/// `CHART-019`: numbers shown as dates stand at true intervals in a line.
#[test]
fn numbers_shown_as_dates_make_an_axis_of_dates() {
    let mut content = of_kind(
        ChartKind::Lines,
        vec![
            vec![FileCell::Empty, word("A")],
            vec![number(45_000.0), number(1.0)],
            vec![number(45_001.0), number(2.0)],
            vec![number(45_030.0), number(3.0)],
        ],
    );
    let at = |chart: &BoardChart| {
        let points = &chart.drawing.series[0].runs[0];
        let gap = |a: usize, b: usize| (points[b].across.get() - points[a].across.get()).abs();
        gap(1, 2) / gap(0, 1)
    };
    assert!((at(&view(&content)) - 1.0).abs() < 0.01, "as labels");
    content.choices.formats.across = Some(Validated::new("yyyy-mm-dd".to_owned()));
    assert!((at(&view(&content)) - 29.0).abs() < 0.5, "as dates");
}

/// A series with no name takes its number, and a number its decimal mark.
#[test]
fn a_name_that_is_a_number_reads_as_the_board_writes_it() {
    let chart = view(&of_kind(
        ChartKind::Columns,
        vec![
            vec![FileCell::Empty, FileCell::Empty, number(1.5)],
            vec![word("x"), number(1.0), number(2.0)],
        ],
    ));
    let names: Vec<_> = chart.series.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["1", "1,5"]);
}

/// A chart that fills a slide is laid out in a smaller box, so its letters
/// grow with it. A small one keeps the letters readable.
#[test]
fn the_letters_grow_slower_than_the_box() {
    let sheet = |w: f64, h: f64| chart_sheet(kurbo::Size::new(w, h));
    assert_eq!(sheet(480.0, 320.0).width.get(), 480.0);
    assert_eq!(sheet(240.0, 160.0).width.get(), 240.0, "never shrunk");
    assert_eq!(sheet(1920.0, 1280.0).width.get(), 960.0);
    assert_eq!(sheet(0.0, 0.0).width.get(), 0.0);
}
