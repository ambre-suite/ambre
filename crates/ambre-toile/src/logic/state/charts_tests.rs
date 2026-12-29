//! Tests of the writes on a chart: what two people do at once, what an undo
//! takes back, and what a copy carries.

use std::sync::Arc;

use ambre_chart::{ChartKind, ChartSetting, FileCell, SeriesIn, SeriesSetting, SeriesSlot};
use ambre_core::id::{Element, Id};
use ambre_core::index::Pos;
use ambre_core::{Bounded, PeerId, Validated};
use kurbo::{Point, Size, Vec2};

use super::super::ToileState;
use crate::logic::command::{
    DisplayGeom, DisplayNode, InitContent, ToileCommand, ToileError, ToileEvent, ToileOutcome,
};
use crate::logic::document::values::{ElementKind, ShapeKind};
use crate::message::{ChartContent, ChartWrite, SharedChart, TableCell, TableSide};

fn word(word: &str) -> FileCell {
    FileCell::Text(Validated::new(word.to_owned()))
}

fn number(value: f64) -> FileCell {
    FileCell::Number(Bounded::new(value).expect("a finite number"))
}

/// Two series over two places.
fn sales() -> ChartContent {
    ChartContent {
        cells: vec![
            vec![FileCell::Empty, word("Paper"), word("Ink")],
            vec![word("May"), number(1.0), number(2.0)],
            vec![word("June"), number(3.0), number(4.0)],
        ],
        ..ChartContent::default()
    }
}

fn born(out: &ToileOutcome) -> Id<Element> {
    out.display
        .iter()
        .find_map(|event| match event {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("the command creates an element")
}

fn insert(st: &mut ToileState, content: ChartContent) -> Id<Element> {
    born(&st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Chart,
        at: Point::ZERO,
        size: Size::new(480.0, 320.0),
        content: InitContent::Chart(Box::new(content)),
        fill: None,
        correlate: None,
    }))
}

fn edit(st: &mut ToileState, id: &Id<Element>, write: ChartWrite) -> ToileOutcome {
    st.handle_command(ToileCommand::EditChart {
        id: id.clone(),
        write,
    })
}

/// The chart `id` as the view receives it.
fn shown(st: &ToileState, id: &Id<Element>) -> SharedChart {
    st.debug_viewport()
        .nodes
        .iter()
        .find_map(|node| match node {
            DisplayNode::Element(e) if e.id == *id => match &e.geom {
                DisplayGeom::Chart(chart) => Some(Arc::clone(chart)),
                _ => None,
            },
            _ => None,
        })
        .expect("the board shows the chart")
}

/// A board with one chart, and the same board held by a second person.
fn twins(content: ChartContent) -> (ToileState, ToileState, Id<Element>) {
    let mut a = ToileState::with_peer(PeerId::new(1));
    let id = insert(&mut a, content);
    let mut b = ToileState::with_peer(PeerId::new(2));
    b.apply_remote_snapshot(&a.export_snapshot());
    (a, b, id)
}

/// Each runs its write without the other's, then they meet.
fn at_once(
    (a, b): (&mut ToileState, &mut ToileState),
    id: &Id<Element>,
    (in_a, in_b): (ChartWrite, ChartWrite),
) {
    let from_a = edit(a, id, in_a).update.expect("the first writes");
    let from_b = edit(b, id, in_b).update.expect("the second writes");
    a.apply_remote(&from_b);
    b.apply_remote(&from_a);
    assert_eq!(shown(a, id), shown(b, id), "both see one chart");
}

fn names(st: &ToileState, id: &Id<Element>) -> Vec<String> {
    let chart = shown(st, id);
    let series = chart.series.iter();
    series
        .map(|series| series.name.as_str().to_owned())
        .collect()
}

fn slots(st: &ToileState, id: &Id<Element>) -> Vec<Pos<SeriesSlot>> {
    shown(st, id).series.iter().map(|s| s.slot).collect()
}

/// `CHART-003`: a chart on a board holds the values it was born with.
#[test]
fn a_chart_shows_the_values_it_was_born_with() {
    let mut st = ToileState::new();
    let id = insert(&mut st, sales());
    let chart = shown(&st, &id);
    assert_eq!(chart.cells, sales().cells);
    assert_eq!(names(&st, &id), ["Paper", "Ink"]);
    assert!(chart.drawing.blank().is_none(), "it draws");
}

/// `TOILE-387`: two people add a column at the same moment, and both columns
/// stand, each with its name.
#[test]
fn two_columns_added_at_once_both_stand() {
    let (mut a, mut b, id) = twins(sales());
    let add = |name: &str| ChartWrite::AddLine {
        side: TableSide::Columns,
        head: word(name),
    };
    at_once((&mut a, &mut b), &id, (add("Glue"), add("Tape")));
    let mut held = names(&a, &id);
    held.sort();
    assert_eq!(held, ["Glue", "Ink", "Paper", "Tape"]);
}

/// `TOILE-386`: one person fills a cell while another removes the row above.
/// The value stays under its own row and its own column.
#[test]
fn a_cell_keeps_its_row_and_its_column_as_the_table_grows() {
    let (mut a, mut b, id) = twins(sales());
    let chart = shown(&a, &id);
    let at = TableCell {
        row: chart.rows[2].clone(),
        column: chart.columns[1].clone(),
    };
    at_once(
        (&mut a, &mut b),
        &id,
        (
            ChartWrite::Fill {
                at: at.clone(),
                cells: vec![vec![number(30.0)]],
            },
            ChartWrite::RemoveLine(chart.rows[1].clone()),
        ),
    );
    let chart = shown(&a, &id);
    assert_eq!(chart.rows.len(), 2);
    assert_eq!(chart.cells[1], [word("June"), number(30.0), number(4.0)]);
}

/// `TOILE-388`: a value typed in a column that another person removes shows in
/// no other column.
#[test]
fn a_value_in_a_removed_column_shows_nowhere() {
    let (mut a, mut b, id) = twins(sales());
    let chart = shown(&a, &id);
    at_once(
        (&mut a, &mut b),
        &id,
        (
            ChartWrite::RemoveLine(chart.columns[1].clone()),
            ChartWrite::Fill {
                at: TableCell {
                    row: chart.rows[1].clone(),
                    column: chart.columns[1].clone(),
                },
                cells: vec![vec![number(99.0)]],
            },
        ),
    );
    let chart = shown(&a, &id);
    let cells: Vec<_> = chart.cells.iter().flatten().collect();
    assert!(!cells.contains(&&number(99.0)), "{cells:?}");
    assert_eq!(names(&a, &id), ["Ink"]);
}

/// `TOILE-389`: the rows and the columns each have their own list. An order of
/// the columns and a new row so both stand.
#[test]
fn an_order_of_the_columns_and_a_new_row_both_stand() {
    let (mut a, mut b, id) = twins(sales());
    let chart = shown(&a, &id);
    let turned = vec![chart.columns[2].clone(), chart.columns[1].clone()];
    at_once(
        (&mut a, &mut b),
        &id,
        (
            ChartWrite::Order(turned),
            ChartWrite::AddLine {
                side: TableSide::Rows,
                head: word("July"),
            },
        ),
    );
    let chart = shown(&a, &id);
    assert_eq!(names(&a, &id), ["Ink", "Paper"]);
    assert_eq!(chart.cells[2], [word("June"), number(4.0), number(3.0)]);
    assert_eq!(chart.cells[3][0], word("July"));
}

/// `CHART-005`: two people change two settings at the same moment, and both
/// stay.
#[test]
fn two_settings_changed_at_once_both_stay() {
    let (mut a, mut b, id) = twins(sales());
    let title = Validated::new("Sales".to_owned());
    at_once(
        (&mut a, &mut b),
        &id,
        (
            ChartWrite::Set(vec![ChartSetting::Kind(ChartKind::Lines)]),
            ChartWrite::Set(vec![ChartSetting::Title(Some(title.clone()))]),
        ),
    );
    let look = &shown(&a, &id).choices.look;
    assert_eq!((look.kind, &look.title), (ChartKind::Lines, &Some(title)));
}

/// `CHART-023`: a series keeps its colour when another one goes, and when the
/// order changes.
#[test]
fn a_series_keeps_its_colour_when_the_others_move() {
    let mut st = ToileState::new();
    let id = insert(&mut st, sales());
    edit(
        &mut st,
        &id,
        ChartWrite::AddLine {
            side: TableSide::Columns,
            head: word("Glue"),
        },
    );
    let chart = shown(&st, &id);
    let [_, paper, ink, glue] = chart.columns.as_slice() else {
        panic!("three series");
    };
    edit(
        &mut st,
        &id,
        ChartWrite::Order(vec![glue.clone(), paper.clone(), ink.clone()]),
    );
    assert_eq!(names(&st, &id), ["Glue", "Paper", "Ink"]);
    assert_eq!(slots(&st, &id), [2, 0, 1].map(Pos::new));
    edit(&mut st, &id, ChartWrite::RemoveLine(paper.clone()));
    assert_eq!(slots(&st, &id), [2, 1].map(Pos::new));
    // The next one takes the colour that is free.
    edit(
        &mut st,
        &id,
        ChartWrite::AddLine {
            side: TableSide::Columns,
            head: word("Tape"),
        },
    );
    assert_eq!(slots(&st, &id), [2, 1, 0].map(Pos::new));
}

/// Two people each remove another series: the colours of those that stay do
/// not move, and no two are one.
#[test]
fn two_series_removed_at_once_leave_the_colours_of_the_others() {
    let mut content = sales();
    for (row, cell) in content
        .cells
        .iter_mut()
        .zip([word("Glue"), number(5.0), number(6.0)])
    {
        row.push(cell);
    }
    let (mut a, mut b, id) = twins(content);
    let chart = shown(&a, &id);
    at_once(
        (&mut a, &mut b),
        &id,
        (
            ChartWrite::RemoveLine(chart.columns[1].clone()),
            ChartWrite::RemoveLine(chart.columns[2].clone()),
        ),
    );
    assert_eq!(names(&a, &id), ["Glue"]);
    assert_eq!(slots(&a, &id), [Pos::new(2)]);
}

/// The rows become the series and back.
#[test]
fn the_rows_and_the_columns_change_places_and_back() {
    let mut st = ToileState::new();
    let id = insert(&mut st, sales());
    edit(&mut st, &id, ChartWrite::Switch);
    assert_eq!(shown(&st, &id).series_in, SeriesIn::Rows);
    assert_eq!(names(&st, &id), ["May", "June"]);
    edit(&mut st, &id, ChartWrite::Switch);
    assert_eq!(names(&st, &id), ["Paper", "Ink"]);
}

/// A block pasted at a corner widens the table where it goes past its end.
#[test]
fn a_block_past_the_end_adds_the_lines_it_needs() {
    let mut st = ToileState::new();
    let id = insert(&mut st, sales());
    let chart = shown(&st, &id);
    let block = vec![
        vec![number(40.0), number(41.0)],
        vec![number(50.0), number(51.0)],
    ];
    let out = edit(
        &mut st,
        &id,
        ChartWrite::Fill {
            at: TableCell {
                row: chart.rows[2].clone(),
                column: chart.columns[2].clone(),
            },
            cells: block,
        },
    );
    assert!(out.update.is_some());
    let after = shown(&st, &id);
    assert_eq!((after.rows.len(), after.columns.len()), (4, 4));
    assert_eq!(
        after.cells[2],
        [word("June"), number(3.0), number(40.0), number(41.0)]
    );
    assert_eq!(after.cells[3][2..], [number(50.0), number(51.0)]);
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        shown(&st, &id),
        chart,
        "one undo takes the whole block back"
    );
}

/// The row and the column of the names stay, whatever a user removes.
#[test]
fn the_lines_that_hold_the_names_stay() {
    let mut st = ToileState::new();
    let id = insert(&mut st, sales());
    let chart = shown(&st, &id);
    for line in [&chart.rows[0], &chart.columns[0]] {
        let out = edit(&mut st, &id, ChartWrite::RemoveLine(line.clone()));
        assert!(out.update.is_none(), "nothing is written");
    }
    assert_eq!(shown(&st, &id), chart);
}

/// Each write of one gesture that changes nothing writes nothing, so it takes
/// no undo item.
#[test]
fn a_write_that_changes_nothing_makes_no_delta() {
    let mut st = ToileState::new();
    let id = insert(&mut st, sales());
    let chart = shown(&st, &id);
    let same = [
        ChartWrite::Set(vec![ChartSetting::Kind(ChartKind::Columns)]),
        ChartWrite::Describe(Validated::default()),
        ChartWrite::Series {
            series: vec![chart.columns[1].clone()],
            setting: SeriesSetting::Colour(None),
        },
        ChartWrite::Order(chart.columns[1..].to_vec()),
        ChartWrite::Fill {
            at: TableCell {
                row: chart.rows[0].clone(),
                column: chart.columns[0].clone(),
            },
            cells: sales().cells,
        },
    ];
    for write in same {
        let named = format!("{write:?}");
        assert!(edit(&mut st, &id, write).update.is_none(), "{named}");
    }
    st.handle_command(ToileCommand::Undo);
    assert!(
        st.bounds_of(&id).is_none(),
        "the one step to undo is the birth of the chart"
    );
}

/// `TOILE-033`: a locked chart takes no write.
#[test]
fn a_locked_chart_takes_no_write() {
    let mut st = ToileState::new();
    let id = insert(&mut st, sales());
    st.handle_command(ToileCommand::LockElements {
        ids: vec![id.clone()],
        lock: crate::message::LockState::Locked,
    });
    assert!(edit(&mut st, &id, ChartWrite::Switch).update.is_none());
    assert_eq!(names(&st, &id), ["Paper", "Ink"]);
}

/// A chart command that names a rectangle, or nothing, answers an error.
#[test]
fn a_chart_write_on_another_element_answers_an_error() {
    let mut st = ToileState::new();
    let rect = born(&st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::ZERO,
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    }));
    let out = edit(&mut st, &rect, ChartWrite::Switch);
    assert!(matches!(
        out.display.as_slice(),
        [ToileEvent::Error(ToileError::ContentKindMismatch)]
    ));
    let ghost = Id::<Element>::from_text("ghost".to_owned());
    let out = edit(&mut st, &ghost, ChartWrite::Switch);
    assert!(matches!(
        out.display.as_slice(),
        [ToileEvent::Error(ToileError::NoSuchElement(_))]
    ));
}

/// `TOILE-UI-604`: a chart that did not change is the same allocation on each
/// answer, and a move keeps it. A write, a new size or another language make
/// another one.
#[test]
fn a_chart_that_did_not_change_is_drawn_once() {
    let mut st = ToileState::new();
    let id = insert(&mut st, sales());
    let first = shown(&st, &id);
    st.handle_command(ToileCommand::MoveElements {
        ids: vec![id.clone()],
        delta: Vec2::new(33.3, 0.1),
    });
    assert!(Arc::ptr_eq(&first, &shown(&st, &id)), "a move redraws none");
    edit(&mut st, &id, ChartWrite::Switch);
    let switched = shown(&st, &id);
    assert!(!Arc::ptr_eq(&first, &switched));
    st.handle_command(ToileCommand::ResizeElement {
        id: id.clone(),
        new: kurbo::Rect::new(0.0, 0.0, 900.0, 600.0),
    });
    assert!(!Arc::ptr_eq(&switched, &shown(&st, &id)));
    let wide = shown(&st, &id);
    st.handle_command(ToileCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse("de").expect("a tag"),
    });
    assert!(!Arc::ptr_eq(&wide, &shown(&st, &id)));
}

/// A copy, a duplicate and a cut carry every setting and every value of a
/// chart. The copy has lines of its own, so a later write in one leaves the
/// other alone.
#[test]
fn a_copy_of_a_chart_carries_it_whole() {
    let mut st = ToileState::new();
    let id = insert(&mut st, super::super::schema_chart::chart_of_every_key());
    let out = st.handle_command(ToileCommand::DuplicateElements {
        ids: vec![id.clone()],
        delta: Vec2::new(20.0, 20.0),
    });
    let copy = born(&out);
    let record = |st: &ToileState, id: &Id<Element>| {
        super::ChartRecord::read(&st.element_map(id).expect("a chart")).content()
    };
    assert_eq!(
        record(&st, &copy),
        super::super::schema_chart::chart_of_every_key()
    );
    let lines = |st: &ToileState| (shown(st, &id).rows.clone(), shown(st, &copy).rows.clone());
    let (own, other) = lines(&st);
    assert!(own.iter().all(|line| !other.contains(line)));

    let copied = st.handle_command(ToileCommand::CopyElements {
        ids: vec![id.clone()],
        ticket: None,
    });
    let payload = copied
        .display
        .into_iter()
        .find_map(|event| match event {
            ToileEvent::Clipboard(_, payload) => Some(payload),
            _ => None,
        })
        .expect("a copy answers");
    let bytes = postcard::to_allocvec(&payload).expect("a copy encodes");
    let payload = postcard::from_bytes(&bytes).expect("and decodes");
    let mut other = ToileState::new();
    let pasted = born(&other.handle_command(ToileCommand::PasteElements {
        payload,
        at: Point::ZERO,
    }));
    assert_eq!(record(&other, &pasted), record(&st, &id));
}

/// A chart a peer wrote with too many lines is read up to the
/// bound, and a write that would pass it adds nothing.
#[test]
fn the_table_of_a_chart_stays_under_its_bound() {
    let mut st = ToileState::new();
    let wide = 25_000;
    let content = ChartContent {
        cells: vec![vec![number(1.0); 3]; wide],
        ..ChartContent::default()
    };
    let id = insert(&mut st, content);
    let chart = shown(&st, &id);
    assert_eq!(chart.rows.len(), 5_000);
    let out = edit(
        &mut st,
        &id,
        ChartWrite::AddLine {
            side: TableSide::Rows,
            head: word("more"),
        },
    );
    assert!(out.update.is_none());
}

/// Runs of writes drawn at random. No runner of these exists in a browser.
#[cfg(not(target_arch = "wasm32"))]
mod properties {
    use ambre_chart::MarkerDots;
    use ambre_core::Rgb;
    use ambre_core::id::ChartLine;
    use proptest::prelude::*;

    use super::*;

    /// One write of a peer, over whatever its chart holds.
    #[derive(Clone, Copy, Debug)]
    enum Step {
        Set(u8),
        Series(usize, u8),
        Order(usize),
        Switch,
        Fill(usize, usize, f64),
        AddLine(bool, u8),
        RemoveLine(bool, usize),
        Move,
        Resize(u16),
        Undo,
        Redo,
        /// Each takes what the other wrote.
        Meet,
    }

    fn step() -> impl Strategy<Value = Step> {
        prop_oneof![
            1 => any::<u8>().prop_map(Step::Set),
            1 => (0usize..5, any::<u8>()).prop_map(|(nth, v)| Step::Series(nth, v)),
            1 => (0usize..5).prop_map(Step::Order),
            1 => Just(Step::Switch),
            3 => (0usize..6, 0usize..6, -9.0f64..9.0).prop_map(|(r, c, v)| Step::Fill(r, c, v)),
            2 => (any::<bool>(), any::<u8>()).prop_map(|(side, name)| Step::AddLine(side, name)),
            2 => (any::<bool>(), 0usize..6).prop_map(|(side, nth)| Step::RemoveLine(side, nth)),
            1 => Just(Step::Move),
            1 => (100u16..900).prop_map(Step::Resize),
            3 => Just(Step::Undo),
            2 => Just(Step::Redo),
            2 => Just(Step::Meet),
        ]
    }

    const fn side_of(rows: bool) -> TableSide {
        if rows {
            TableSide::Rows
        } else {
            TableSide::Columns
        }
    }

    fn command_of(st: &ToileState, id: &Id<Element>, step: Step) -> Option<ToileCommand> {
        // An undo of the birth takes the chart off the board.
        st.bounds_of(id)?;
        let chart = shown(st, id);
        let nth = |lines: &[Id<ChartLine>], n: usize| lines.get(n % lines.len()).cloned();
        let write = match step {
            Step::Set(v) => ChartWrite::Set(vec![
                ChartSetting::Kind(ChartKind::ALL[usize::from(v) % ChartKind::ALL.len()]),
                ChartSetting::Title((v > 128).then(|| Validated::new(v.to_string()))),
            ]),
            Step::Series(n, v) => ChartWrite::Series {
                series: vec![chart.series.get(n)?.id.clone()],
                setting: match v % 3 {
                    0 => SeriesSetting::Colour(Some(Rgb::from_bits(u32::from(v)))),
                    1 => SeriesSetting::Colour(None),
                    _ => SeriesSetting::Markers(MarkerDots::Hidden),
                },
            },
            Step::Order(by) => {
                let mut order: Vec<_> = chart.series.iter().map(|s| s.id.clone()).collect();
                let by = by % order.len().max(1);
                order.rotate_left(by);
                ChartWrite::Order(order)
            }
            Step::Switch => ChartWrite::Switch,
            Step::Fill(row, column, value) => ChartWrite::Fill {
                at: TableCell {
                    row: nth(&chart.rows, row)?,
                    column: nth(&chart.columns, column)?,
                },
                cells: vec![vec![number(value), word("late")], vec![FileCell::Empty]],
            },
            Step::AddLine(rows, name) => ChartWrite::AddLine {
                side: side_of(rows),
                head: word(&name.to_string()),
            },
            Step::RemoveLine(rows, n) => ChartWrite::RemoveLine(match side_of(rows) {
                TableSide::Rows => nth(&chart.rows, n)?,
                TableSide::Columns => nth(&chart.columns, n)?,
            }),
            Step::Move => {
                return Some(ToileCommand::MoveElements {
                    ids: vec![id.clone()],
                    delta: Vec2::new(3.0, 4.0),
                });
            }
            Step::Resize(side) => {
                return Some(ToileCommand::ResizeElement {
                    id: id.clone(),
                    new: kurbo::Rect::new(0.0, 0.0, f64::from(side), 300.0),
                });
            }
            Step::Undo => return Some(ToileCommand::Undo),
            Step::Redo => return Some(ToileCommand::Redo),
            Step::Meet => return None,
        };
        Some(ToileCommand::EditChart {
            id: id.clone(),
            write,
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(96))]

        /// Two people change, undo and redo one chart, each late on the other. They
        /// end on one chart. At every step the chart a peer shows is the one a
        /// board opened from its document shows, so no drawing is stale.
        #[test]
        fn two_people_on_one_chart_end_on_one_chart(
            steps in proptest::collection::vec((any::<bool>(), step()), 1..40)
        ) {
            let (mut a, mut b, id) = twins(sales());
            let (mut to_a, mut to_b) = (Vec::new(), Vec::new());
            let meet = |a: &mut ToileState, b: &mut ToileState, to_a: &mut Vec<_>, to_b: &mut Vec<_>| {
                to_a.drain(..).for_each(|delta| { a.apply_remote(&delta); });
                to_b.drain(..).for_each(|delta| { b.apply_remote(&delta); });
            };
            for (first, step) in steps {
                if matches!(step, Step::Meet) {
                    meet(&mut a, &mut b, &mut to_a, &mut to_b);
                    continue;
                }
                let (st, out) = if first { (&mut a, &mut to_b) } else { (&mut b, &mut to_a) };
                let Some(command) = command_of(st, &id, step) else { continue };
                out.extend(st.handle_command(command).update);
                if st.bounds_of(&id).is_some() {
                    let mut fresh = ToileState::new();
                    fresh.import_snapshot(&st.export_snapshot()).expect("the board reopens");
                    prop_assert_eq!(shown(st, &id), shown(&fresh, &id), "after {:?}", step);
                }
            }
            meet(&mut a, &mut b, &mut to_a, &mut to_b);
            prop_assert_eq!(a.bounds_of(&id), b.bounds_of(&id));
            if a.bounds_of(&id).is_some() {
                prop_assert_eq!(shown(&a, &id), shown(&b, &id));
            }
        }

        /// As many undos as writes bring the chart back as it was, and
        /// as many redos bring it back as it became.
        #[test]
        fn the_undos_of_every_write_bring_the_chart_back(
            steps in proptest::collection::vec(step(), 1..24)
        ) {
            let mut st = ToileState::new();
            let id = insert(&mut st, sales());
            let first = shown(&st, &id);
            let mut boards = vec![first];
            for step in steps {
                if matches!(step, Step::Undo | Step::Redo | Step::Meet) {
                    continue;
                }
                let Some(command) = command_of(&st, &id, step) else { continue };
                if st.handle_command(command).update.is_some() {
                    boards.push(shown(&st, &id));
                }
            }
            for before in boards.iter().rev().skip(1) {
                st.handle_command(ToileCommand::Undo);
                prop_assert_eq!(before, &shown(&st, &id));
            }
            for after in boards.iter().skip(1) {
                st.handle_command(ToileCommand::Redo);
                prop_assert_eq!(after, &shown(&st, &id));
            }
        }
    }
}
