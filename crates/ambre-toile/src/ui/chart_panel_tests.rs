//! Tests of the panel over a chart of the board.

use ambre_chart::{ChartSetting, SeriesSetting};
use ambre_core::{Bounded, Rgb};

use super::*;
use crate::logic::ToileState;
use crate::message::{
    ChartContent, DisplayNode, ElementKind, InitContent, NEW_CHART, ToileCommand,
};

fn word(word: &str) -> FileCell {
    FileCell::Text(Validated::new(word.to_owned()))
}

fn number(value: f64) -> FileCell {
    FileCell::Number(Bounded::new(value).expect("a finite number"))
}

/// A board of one chart, and what its panel shows.
struct Bench(ToileState);

impl Bench {
    fn new() -> Self {
        let mut board = ToileState::new();
        board.handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Chart,
            at: kurbo::Point::ZERO,
            size: kurbo::Size::new(NEW_CHART.width.get(), NEW_CHART.height.get()),
            content: InitContent::Chart(Box::new(ChartContent {
                cells: vec![
                    vec![FileCell::Empty, word("Paper"), word("Ink")],
                    vec![word("May"), number(1.0), word("soon")],
                    vec![word("June"), number(3.0), number(4.0)],
                ],
                ..ChartContent::default()
            })),
            fill: None,
            correlate: None,
        });
        Self(board)
    }

    fn elements(&self) -> Vec<DisplayElement> {
        let nodes = self.0.debug_viewport().nodes;
        nodes
            .into_iter()
            .filter_map(|node| match node {
                DisplayNode::Element(element) => Some(element),
                DisplayNode::Connector(_) => None,
            })
            .collect()
    }

    fn shown(&self) -> Option<ShownChart> {
        let elements = self.elements();
        ShownChart::of(&[elements.first()?.id.clone()], &elements)
    }

    fn chart(&self) -> ShownChart {
        self.shown().expect("the panel shows the chart")
    }

    /// Press a control of the panel, and answer the chart after it.
    fn press(&mut self, of: impl FnOnce(&ShownChart) -> PanelEdit) -> ShownChart {
        let PanelEdit::Chart(id, write) = of(&self.chart()) else {
            panic!("a write on a chart");
        };
        self.0.handle_command(ToileCommand::EditChart { id, write });
        self.chart()
    }
}

fn names(chart: &ShownChart) -> Vec<String> {
    let facts = chart.facts();
    let names = facts.series.iter().map(|series| series.name.as_str());
    names.map(str::to_owned).collect()
}

/// `TOILE-UI-615`: the panel shows the one selected chart, and none over a
/// lock or over two elements.
#[test]
fn the_panel_shows_the_one_unlocked_chart() {
    let mut bench = Bench::new();
    let chart = bench.chart();
    assert_eq!(names(&chart), ["Paper", "Ink"]);
    let elements = bench.elements();
    let two = [chart.id.clone(), Id::from_text("other".to_owned())];
    assert_eq!(ShownChart::of(&two, &elements), None);
    assert_eq!(ShownChart::of(&[], &elements), None);
    bench.0.handle_command(ToileCommand::LockElements {
        ids: vec![chart.id],
        lock: LockState::Locked,
    });
    assert_eq!(bench.shown(), None);
}

/// `TOILE-UI-615`: what the shared controls send becomes one write, and the
/// opposite press brings the chart back.
#[test]
fn a_press_of_the_shared_controls_writes_and_comes_back() {
    let mut bench = Bench::new();
    let before = bench.chart().facts();
    let paper = before.series[0].id.clone();
    let ink = before.series[1].id.clone();
    let title = |title: Option<&str>| {
        let title = title.map(|title| Validated::new(title.to_owned()));
        ChartAct::Set(vec![ChartSetting::Title(title)])
    };
    let tint = |tint: Option<Rgb>| ChartAct::Series {
        series: vec![paper.clone()],
        setting: SeriesSetting::Colour(tint),
    };
    let there_and_back = [
        (title(Some("Votes")), title(None)),
        (
            ChartAct::Describe(" Votes of May ".to_owned()),
            ChartAct::Describe("  ".to_owned()),
        ),
        (
            ChartAct::Order(vec![ink.clone(), paper.clone()]),
            ChartAct::Order(vec![paper.clone(), ink.clone()]),
        ),
        (tint(Some(Rgb::from_channels(9, 8, 7))), tint(None)),
    ];
    for (there, back) in there_and_back {
        let after = bench.press(|chart| chart.act(there.clone())).facts();
        assert_ne!(after, before, "{there:?} changed nothing");
        let after = bench.press(|chart| chart.act(back.clone())).facts();
        assert_eq!(after, before, "{back:?} brought back another chart");
    }
}

/// `TOILE-UI-616`: a row and a series come at the end of the table, and a
/// series comes with a name. The remove button of each takes it off again.
#[test]
fn a_line_comes_and_goes() {
    let mut bench = Bench::new();
    let (rows, columns) = {
        let chart = bench.chart().chart;
        (chart.rows.clone(), chart.columns.clone())
    };
    let more = bench.press(|chart| chart.with_line(chart.series_side()));
    assert_eq!(names(&more), ["Paper", "Ink", "Series 3"]);
    let last = more.chart.columns.last().expect("a column").clone();
    let back = bench.press(|chart| chart.without(&last));
    assert_eq!(back.chart.columns, columns);
    let more = bench.press(|chart| chart.with_line(TableSide::Rows));
    assert_eq!(more.chart.rows.len(), rows.len() + 1);
    let last = more.chart.rows.last().expect("a row").clone();
    let back = bench.press(|chart| chart.without(&last));
    assert_eq!(back.chart.rows, rows);
}

/// `TOILE-UI-616`: the switch makes the rows the series, and the second press
/// the columns. A new series then comes as a row.
#[test]
fn the_switch_turns_the_table_and_back() {
    let mut bench = Bench::new();
    let turned = bench.press(ShownChart::switched);
    assert_eq!(names(&turned), ["May", "June"]);
    assert_eq!(turned.series_side(), TableSide::Rows);
    let more = bench.press(|chart| chart.with_line(chart.series_side()));
    assert_eq!(names(&more), ["May", "June", "Series 3"]);
    let last = more.chart.rows.last().expect("a row").clone();
    bench.press(|chart| chart.without(&last));
    let back = bench.press(ShownChart::switched);
    assert_eq!(names(&back), ["Paper", "Ink"]);
    assert_eq!(back.series_side(), TableSide::Columns);
}

/// `CHART-014`: the panel says which text of the table is a missing point.
#[test]
fn the_panel_says_what_the_chart_leaves_out() {
    let bench = Bench::new();
    let said = bench.chart().left_out();
    assert_eq!(
        said.as_deref(),
        Some("\u{201c}soon\u{201d} is no number, so its point is missing.")
    );
}
