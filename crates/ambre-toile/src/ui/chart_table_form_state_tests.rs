//! Tests of the table of values of a chart.

use ambre_chart::{AxisRole, AxisSetting, ChartSetting, FormatCode};
use kurbo::Point;

use super::*;
use crate::logic::ToileState;
use crate::message::{
    ChartContent, DisplayGeom, DisplayNode, ElementKind, InitContent, NEW_CHART, ToileCommand,
};

fn word(word: &str) -> FileCell {
    FileCell::Text(Validated::new(word.to_owned()))
}

fn number(value: f64) -> FileCell {
    FileCell::Number(Bounded::new(value).expect("a finite number"))
}

/// A board that holds one chart, and the table of it.
struct Bench {
    board: ToileState,
    form: State,
}

impl Bench {
    fn of(cells: Vec<Vec<FileCell>>) -> Self {
        let mut board = ToileState::new();
        board.handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Chart,
            at: Point::ZERO,
            size: kurbo::Size::new(NEW_CHART.width.get(), NEW_CHART.height.get()),
            content: InitContent::Chart(Box::new(ChartContent {
                cells,
                ..ChartContent::default()
            })),
            fill: None,
            correlate: None,
        });
        let mut bench = Self {
            board,
            form: State::default(),
        };
        bench.list();
        bench
    }

    /// Votes per idea, two rows of them.
    fn votes() -> Self {
        Self::of(vec![
            vec![FileCell::Empty, word("Votes")],
            vec![word("Dark"), number(14.0)],
            vec![word("Forms"), number(9.5)],
        ])
    }

    fn shown(&self) -> ShownChart {
        let nodes = self.board.debug_viewport().nodes;
        let Some(DisplayNode::Element(element)) = nodes.first() else {
            panic!("one chart: {nodes:?}");
        };
        let DisplayGeom::Chart(chart) = &element.geom else {
            panic!("a chart: {element:?}");
        };
        ShownChart {
            id: element.id.clone(),
            chart: chart.clone(),
        }
    }

    fn list(&mut self) {
        let shown = self.shown();
        assert_eq!(self.form.update(Msg::Listed(Some(shown))), []);
    }

    fn at(&self, row: usize, column: usize) -> TableCell {
        TableCell {
            row: self.form.rows()[row].clone(),
            column: self.form.columns()[column].clone(),
        }
    }

    fn text(&self, row: usize, column: usize) -> &str {
        self.form.text(&self.at(row, column))
    }

    /// Apply `msg`, run each write on the board, and hear the answer.
    fn run(&mut self, msg: Msg) -> Vec<Ask> {
        let asks = self.form.update(msg);
        for ask in &asks {
            if let Ask::Write(id, write) = ask {
                self.board.handle_command(ToileCommand::EditChart {
                    id: id.clone(),
                    write: write.clone(),
                });
            }
        }
        self.list();
        asks
    }
}

/// `TOILE-UI-610`: the text of a cell leaves once, when the user leaves the
/// cell, as the number it spells. Escape gives it up, and a text that says the
/// same writes nothing.
#[test]
fn a_cell_writes_when_the_user_leaves_it() {
    let mut bench = Bench::votes();
    let at = bench.at(1, 1);
    assert_eq!(bench.text(1, 1), "14");
    assert_eq!(bench.run(Msg::Typed(at.clone(), "2".to_owned())), []);
    assert_eq!(bench.run(Msg::Typed(at.clone(), "20 ".to_owned())), []);
    assert_eq!(bench.text(1, 1), "20 ");
    let asks = bench.run(Msg::Left(at.clone()));
    assert!(matches!(asks.as_slice(), [Ask::Write(..)]), "{asks:?}");
    assert_eq!(bench.shown().chart.cells[1][1], number(20.0));
    assert_eq!(bench.text(1, 1), "20");

    assert_eq!(
        bench.run(Msg::Left(at.clone())),
        [],
        "nothing left to write"
    );
    bench.run(Msg::Typed(at.clone(), "7".to_owned()));
    bench.run(Msg::Escaped);
    assert_eq!(bench.text(1, 1), "20");
    bench.run(Msg::Typed(at.clone(), "20.0".to_owned()));
    assert_eq!(bench.run(Msg::Left(at)), []);
    assert_eq!(bench.text(1, 1), "20");
}

/// `TOILE-UI-610`: Enter writes the cell and goes to the one under it. The
/// last one has none.
#[test]
fn enter_goes_down_the_column() {
    let mut bench = Bench::votes();
    let (first, second) = (bench.at(1, 1), bench.at(2, 1));
    bench.run(Msg::Typed(first.clone(), "3".to_owned()));
    let asks = bench.run(Msg::Entered(first));
    assert!(matches!(&asks[..], [Ask::Write(..), Ask::Go(to)] if *to == second));
    assert_eq!(bench.run(Msg::Entered(second)), []);
}

/// `TOILE-UI-610`: a cell reads a number as a sheet shows it, and keeps any
/// other text.
#[test]
fn a_text_reads_as_the_number_it_spells() {
    let mut bench = Bench::votes();
    let at = bench.at(1, 1);
    for (typed, held) in [
        ("1.5", number(1.5)),
        ("18%", number(0.18)),
        ("$1200", number(1200.0)),
        ("9 \u{20ac}", number(9.0)),
        ("-4", number(-4.0)),
        ("many", word("many")),
        ("%", word("%")),
        ("", FileCell::Empty),
    ] {
        bench.run(Msg::Typed(at.clone(), typed.to_owned()));
        bench.run(Msg::Left(at.clone()));
        assert_eq!(bench.shown().chart.cells[1][1], held, "{typed:?}");
    }
}

/// `TOILE-UI-611`: cells copied from a sheet fill the table from the cell they
/// are pasted in, and the table grows for them. A text of one cell is typed.
#[test]
fn cells_of_a_sheet_fill_the_table() {
    let mut bench = Bench::votes();
    let at = bench.at(1, 0);
    let text = "Print\t4\t6\r\nSync\t\t8\r\nTabs\t1\t2\r\n";
    let asks = bench.run(Msg::Pasted(at.clone(), text.to_owned()));
    assert_eq!(asks.len(), 1, "one write, so one undo step");
    let cells = bench.shown().chart.cells.clone();
    assert_eq!(cells.len(), 4);
    assert_eq!(cells[1], [word("Print"), number(4.0), number(6.0)]);
    assert_eq!(cells[2], [word("Sync"), FileCell::Empty, number(8.0)]);
    assert_eq!(bench.form.cut(), Cut::No);
    for one in ["12", "one word\n", ""] {
        assert_eq!(bench.run(Msg::Pasted(at.clone(), one.to_owned())), []);
    }
}

/// `TOILE-UI-611`: a block past the bounds of a table is cut there, and the
/// panel says it.
#[test]
fn a_block_too_large_is_cut_and_said() {
    let mut bench = Bench::votes();
    let at = bench.at(0, 0);
    let block = |rows| "a\t1\n".repeat(rows);
    let asks = bench.form.update(Msg::Pasted(at.clone(), block(5_001)));
    let [Ask::Write(_, ChartWrite::Fill { cells, .. })] = asks.as_slice() else {
        panic!("one write: {asks:?}");
    };
    assert_eq!(cells.len(), 5_000);
    assert_eq!(bench.form.cut(), Cut::Yes);
    bench.form.update(Msg::Pasted(at, block(2)));
    assert_eq!(bench.form.cut(), Cut::No);
}

/// `TOILE-UI-612`: a long table shows its first lines, and more on demand.
#[test]
fn a_long_table_shows_more_on_demand() {
    let row = |n: usize| vec![word("a"), number(n as f64)];
    let mut bench = Bench::of((0..130).map(row).collect());
    assert_eq!(bench.form.rows().len(), 20);
    assert_eq!(bench.form.hidden(), Hidden::Yes);
    bench.run(Msg::More);
    assert_eq!(bench.form.rows().len(), 120);
    assert_eq!(bench.text(119, 1), "119");
    bench.run(Msg::More);
    assert_eq!(
        (bench.form.rows().len(), bench.form.hidden()),
        (130, Hidden::No)
    );
}

/// `TOILE-UI-610`: what a peer writes shows at once, and leaves
/// the text the user is typing. The text goes to the chart it was typed in,
/// and nowhere once a peer took its row away.
#[test]
fn a_peer_leaves_the_text_being_typed() {
    let mut bench = Bench::votes();
    let (mine, theirs) = (bench.at(1, 1), bench.at(2, 1));
    bench.run(Msg::Typed(mine.clone(), "1".to_owned()));
    let id = bench.shown().id;
    let write = ChartWrite::Fill {
        at: theirs,
        cells: vec![vec![number(30.0)]],
    };
    bench.board.handle_command(ToileCommand::EditChart {
        id: id.clone(),
        write,
    });
    bench.list();
    assert_eq!((bench.text(1, 1), bench.text(2, 1)), ("1", "30"));

    let mut other = bench.form.clone();
    let asks = other.update(Msg::Listed(None));
    assert!(matches!(&asks[..], [Ask::Write(to, _)] if *to == id));

    bench.board.handle_command(ToileCommand::EditChart {
        id,
        write: ChartWrite::RemoveLine(mine.row.clone()),
    });
    bench.list();
    assert_eq!(bench.form.update(Msg::Left(mine)), []);
}

/// `TOILE-UI-610`: labels that are days show as dates, and a date typed there
/// is a day.
#[test]
fn a_label_that_is_a_day_shows_as_a_date() {
    let mut bench = Bench::of(vec![
        vec![FileCell::Empty, word("Votes")],
        vec![number(46_023.0), number(14.0)],
    ]);
    let id = bench.shown().id;
    let format = Some(Validated::<FormatCode>::new("yyyy-mm-dd".to_owned()));
    let across = ChartSetting::Axis(AxisRole::Across, AxisSetting::Format(format));
    bench.board.handle_command(ToileCommand::EditChart {
        id,
        write: ChartWrite::Set(vec![across]),
    });
    bench.list();
    assert_eq!(bench.text(1, 0), "2026-01-01");
    assert_eq!(bench.text(1, 1), "14", "a value is no day");
    let at = bench.at(1, 0);
    bench.run(Msg::Typed(at.clone(), "2026-01-31".to_owned()));
    bench.run(Msg::Left(at));
    assert_eq!(bench.shown().chart.cells[1][0], number(46_053.0));
}

/// `TOILE-UI-609`: a screen reader names each field by its row and its column.
#[test]
fn each_field_has_a_name() {
    let bench = Bench::votes();
    let name = |row, column| bench.form.name(&bench.at(row, column));
    assert_eq!(name(1, 1), "Row Dark, column Votes");
    assert_eq!(name(0, 1), "Name of column 2");
    assert_eq!(name(2, 0), "Name of row 3");
    let bare = Bench::of(vec![vec![FileCell::Empty; 2]; 2]);
    let at = bare.at(1, 1);
    assert_eq!(bare.form.name(&at), "Row 2, column 2");
}

#[cfg(not(target_arch = "wasm32"))]
mod properties {
    use proptest::prelude::*;

    use super::*;

    #[derive(Clone, Debug)]
    enum Step {
        Typed(usize, usize, String),
        Left(usize, usize),
        Entered(usize, usize),
        Escaped,
        Pasted(usize, usize, String),
        More,
        Removed(usize),
        Gone,
    }

    fn step() -> impl Strategy<Value = Step> {
        let spot = || (0..6usize, 0..4usize);
        prop_oneof![
            (spot(), "[0-9a, %.]{0,4}").prop_map(|((r, c), t)| Step::Typed(r, c, t)),
            spot().prop_map(|(r, c)| Step::Left(r, c)),
            spot().prop_map(|(r, c)| Step::Entered(r, c)),
            Just(Step::Escaped),
            (spot(), "[0-9a\t\n]{0,8}").prop_map(|((r, c), t)| Step::Pasted(r, c, t)),
            Just(Step::More),
            (0..6usize).prop_map(Step::Removed),
            Just(Step::Gone),
        ]
    }

    proptest! {
        /// `TOILE-UI-610`: after any run of messages the fields show what the
        /// chart holds, but for the one text being typed.
        #[test]
        fn the_table_shows_what_the_chart_holds(steps in prop::collection::vec(step(), 0..24)) {
            let mut bench = Bench::votes();
            for step in steps {
                let near = |bench: &Bench, row: usize, column: usize| {
                    let (rows, columns) = (bench.form.rows().len(), bench.form.columns().len());
                    bench.at(row % rows, column % columns)
                };
                match step {
                    Step::Typed(r, c, text) => {
                        let at = near(&bench, r, c);
                        bench.run(Msg::Typed(at, text));
                    }
                    Step::Left(r, c) => {
                        let at = near(&bench, r, c);
                        bench.run(Msg::Left(at));
                    }
                    Step::Entered(r, c) => {
                        let at = near(&bench, r, c);
                        bench.run(Msg::Entered(at));
                    }
                    Step::Escaped => drop(bench.run(Msg::Escaped)),
                    Step::Pasted(r, c, text) => {
                        let at = near(&bench, r, c);
                        bench.run(Msg::Pasted(at, text));
                    }
                    Step::More => drop(bench.run(Msg::More)),
                    Step::Removed(r) => {
                        let write = ChartWrite::RemoveLine(near(&bench, r, 0).row);
                        let id = bench.shown().id;
                        bench.board.handle_command(ToileCommand::EditChart { id, write });
                        bench.list();
                    }
                    Step::Gone => {
                        bench.form.update(Msg::Listed(None));
                        bench.list();
                    }
                }
                let mut fresh = State::default();
                fresh.update(Msg::Listed(Some(bench.shown())));
                let draft = bench.form.draft.as_ref().map(|draft| draft.at.clone());
                for row in bench.form.rows() {
                    for column in bench.form.columns() {
                        let at = TableCell { row: row.clone(), column };
                        if draft.as_ref() != Some(&at) {
                            prop_assert_eq!(bench.form.text(&at), bench.form.held(&at));
                            if fresh.shown.contains_key(&at) {
                                prop_assert_eq!(bench.form.text(&at), fresh.text(&at));
                            }
                        }
                    }
                }
            }
        }
    }
}
