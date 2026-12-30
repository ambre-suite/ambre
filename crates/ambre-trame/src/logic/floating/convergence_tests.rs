//! The objects of a sheet under any program of edits. Two peers agree, the
//! view holds what the document says, and each undo takes one step back.

use ambre_chart::{ChartKind, ChartSetting, LegendPlace, SeriesSetting};
use ambre_core::id::{Floating, Id};
use ambre_core::index::Pos;
use ambre_core::{PeerId, Point, Rgb, Size, Validated};
use loro::LoroValue;
use proptest::prelude::*;

use super::ToldFloating;
use super::media::tests::{png, store};
use crate::logic::gestures;
use crate::logic::test_support::{at, move_commands, rect};
use crate::logic::{Doc, Px, SheetRoot, TrameState};
use crate::message::{
    CellPos, CellRect, ChartHeads, ChartSource, FilterKind, FilterOp, FloatingPlace, FloatingSheet,
    FloatingWrite, LineNames, PictureSpot, SeriesChange, SeriesIn, SeriesShown, SortOrder,
    StackEnd,
};
use crate::{Col, Row, TrameCommand, TrameEvent};

/// One edit of a peer. `chart` picks an object the peer sees, by its rank.
#[derive(Clone, Debug)]
enum Op {
    Add(CellRect, CellPos),
    Place {
        chart: usize,
        to: CellPos,
    },
    Resize {
        chart: usize,
        width: f32,
    },
    Stack {
        chart: usize,
        to: StackEnd,
    },
    Set {
        chart: usize,
        setting: ChartSetting,
    },
    Series {
        chart: usize,
        series: usize,
        change: SeriesChange,
    },
    Turn {
        chart: usize,
    },
    Source {
        chart: usize,
        range: CellRect,
        series_in: SeriesIn,
    },
    Duplicate {
        chart: usize,
    },
    Remove {
        chart: usize,
    },
    CutChart {
        chart: usize,
    },
    PasteChart {
        at: CellPos,
    },
    AddPicture {
        at: CellPos,
    },
    Text {
        at: CellPos,
        text: &'static str,
    },
    InsertRow(u32),
    DeleteRow(u32),
    InsertCol(u32),
    DeleteCol(u32),
    MoveRow(u32, u32),
    Sort,
    Filter,
    Unfilter,
    Cut(CellRect, CellPos),
    Undo,
    Redo,
}

fn cell() -> impl Strategy<Value = CellPos> {
    (0..8u32, 0..5u32).prop_map(|(row, col)| at(row, col))
}

fn block() -> impl Strategy<Value = CellRect> {
    (0..4u32, 0..3u32, 0..4u32, 0..3u32).prop_map(|(r, c, h, w)| rect(r, c, r + h, c + w))
}

fn setting() -> impl Strategy<Value = ChartSetting> {
    prop_oneof![
        (0..ChartKind::ALL.len()).prop_map(|kind| ChartSetting::Kind(ChartKind::ALL[kind])),
        prop_oneof![Just(LegendPlace::Right), Just(LegendPlace::Below)]
            .prop_map(ChartSetting::Legend),
        prop_oneof![Just(None), Just(Some(Validated::new("Sales")))].prop_map(ChartSetting::Title),
    ]
}

fn change() -> impl Strategy<Value = SeriesChange> {
    prop_oneof![
        Just(SeriesChange::Shown(SeriesShown::Hidden)),
        Just(SeriesChange::Shown(SeriesShown::Shown)),
        Just(SeriesChange::Look(SeriesSetting::Colour(None))),
        Just(SeriesChange::Look(SeriesSetting::Colour(Some(
            Rgb::from_bits(0x00C0_1010)
        )))),
    ]
}

fn op() -> impl Strategy<Value = Op> {
    let chart = 0..3usize;
    let ends = prop_oneof![Just(StackEnd::Front), Just(StackEnd::Back)];
    let lines = prop_oneof![Just(SeriesIn::Columns), Just(SeriesIn::Rows)];
    prop_oneof![
        2 => (block(), cell()).prop_map(|(range, to)| Op::Add(range, to)),
        2 => (chart.clone(), cell()).prop_map(|(chart, to)| Op::Place { chart, to }),
        1 => (chart.clone(), 100.0..400.0f32)
            .prop_map(|(chart, width)| Op::Resize { chart, width }),
        1 => (chart.clone(), ends).prop_map(|(chart, to)| Op::Stack { chart, to }),
        2 => (chart.clone(), setting()).prop_map(|(chart, setting)| Op::Set { chart, setting }),
        2 => (chart.clone(), 0..3usize, change())
            .prop_map(|(chart, series, change)| Op::Series { chart, series, change }),
        1 => chart.clone().prop_map(|chart| Op::Turn { chart }),
        1 => (chart.clone(), block(), lines)
            .prop_map(|(chart, range, series_in)| Op::Source { chart, range, series_in }),
        1 => chart.clone().prop_map(|chart| Op::Duplicate { chart }),
        1 => chart.clone().prop_map(|chart| Op::Remove { chart }),
        1 => chart.prop_map(|chart| Op::CutChart { chart }),
        2 => cell().prop_map(|at| Op::PasteChart { at }),
        2 => cell().prop_map(|at| Op::AddPicture { at }),
        3 => (cell(), prop_oneof![Just("7"), Just("x"), Just("=A2*2"), Just("")])
            .prop_map(|(at, text)| Op::Text { at, text }),
        1 => (0..8u32).prop_map(Op::InsertRow),
        1 => (0..8u32).prop_map(Op::DeleteRow),
        1 => (0..4u32).prop_map(Op::InsertCol),
        1 => (0..4u32).prop_map(Op::DeleteCol),
        1 => (0..5u32, 0..5u32).prop_map(|(from, to)| Op::MoveRow(from, to)),
        1 => Just(Op::Sort),
        1 => Just(Op::Filter),
        1 => Just(Op::Unfilter),
        1 => (block(), cell()).prop_map(|(from, to)| Op::Cut(from, to)),
        2 => Just(Op::Undo),
        1 => Just(Op::Redo),
    ]
}

/// The commands `op` makes on what `state` shows.
fn commands(state: &mut TrameState, op: Op) -> gestures::Gesture {
    let shown = fresh(state);
    let id = |chart: usize| {
        let ids = &shown.order;
        let of = ids.get(chart % ids.len().max(1));
        of.cloned()
            .unwrap_or_else(|| Id::<Floating>::from_text("gone".to_owned()))
    };
    let view = |chart: usize| shown.changed.iter().find(|view| view.id == id(chart));
    let sheet_id = state.active_sheet.clone();
    let write = |write| TrameCommand::Floating {
        sheet_id: sheet_id.clone(),
        write,
    };
    let place = |cell| FloatingPlace {
        cell,
        inset: Point::new(Px::<Doc>::new(4.0), Px::<Doc>::new(2.0)),
        size: Size::new(Px::<Doc>::new(300.0), Px::<Doc>::new(200.0)),
    };
    let series = |chart: usize| match view(chart).map(|view| &view.body) {
        Some(crate::message::FloatingBody::Chart(chart)) => {
            chart.series.iter().map(|one| one.id.clone()).collect()
        }
        _ => Vec::new(),
    };
    match op {
        Op::Add(range, to) => write(FloatingWrite::AddChart {
            range,
            place: place(to),
        })
        .into(),
        Op::Place { chart, to } => write(FloatingWrite::Place {
            id: id(chart),
            place: FloatingPlace {
                size: view(chart).map_or(place(to).size, |view| view.place.size),
                ..place(to)
            },
        })
        .into(),
        Op::Resize { chart, width } => {
            let held = view(chart).map_or_else(|| place(at(0, 0)), |view| view.place);
            write(FloatingWrite::Place {
                id: id(chart),
                place: FloatingPlace {
                    size: Size::new(Px::<Doc>::new(width), held.size.height),
                    ..held
                },
            })
            .into()
        }
        Op::Stack { chart, to } => write(FloatingWrite::Stack { id: id(chart), to }).into(),
        Op::Set { chart, setting } => write(FloatingWrite::Set {
            id: id(chart),
            settings: vec![setting],
        })
        .into(),
        Op::Series {
            chart,
            series: rank,
            change,
        } => match series(chart).get(rank) {
            Some(line) => write(FloatingWrite::Series {
                id: id(chart),
                series: line.clone(),
                change,
            })
            .into(),
            None => Vec::new().into(),
        },
        Op::Turn { chart } => {
            let mut order = series(chart);
            order.reverse();
            write(FloatingWrite::Order {
                id: id(chart),
                order,
            })
            .into()
        }
        Op::Source {
            chart,
            range,
            series_in,
        } => write(FloatingWrite::Source {
            id: id(chart),
            source: ChartSource {
                range,
                series_in,
                heads: ChartHeads {
                    series: LineNames::Names,
                    places: LineNames::Names,
                },
            },
        })
        .into(),
        Op::Duplicate { chart } => write(FloatingWrite::Duplicate { id: id(chart) }).into(),
        Op::Remove { chart } => write(FloatingWrite::Remove { id: id(chart) }).into(),
        Op::CutChart { chart } => write(FloatingWrite::Cut {
            ticket: ambre_bus::CopyTicket::FIRST,
            id: id(chart),
        })
        .into(),
        Op::PasteChart { at } => write(FloatingWrite::Paste {
            ticket: ambre_bus::CopyTicket::FIRST,
            near: None,
            at,
        })
        .into(),
        Op::AddPicture { at } => write(FloatingWrite::AddPictures {
            at: PictureSpot {
                cell: at,
                inset: Point::default(),
            },
            files: vec![png(40, 30).into_role()],
        })
        .into(),
        Op::Text { at, text } => gestures::enter(at.row, at.col, text),
        Op::InsertRow(row) => gestures::insert(Pos::<Row>::new(row)),
        Op::DeleteRow(row) => gestures::delete(Pos::<Row>::new(row)),
        Op::InsertCol(col) => gestures::insert(Pos::<Col>::new(col)),
        Op::DeleteCol(col) => gestures::delete(Pos::<Col>::new(col)),
        Op::MoveRow(from, to) => TrameCommand::MoveRow {
            from: Pos::new(from),
            to: Pos::new(to),
        }
        .into(),
        Op::Sort => gestures::sort(
            rect(0, 0, 5, 3),
            ambre_core::index::Len::new(1),
            SortOrder::Descending,
            crate::message::HeaderRow::Absent,
        ),
        Op::Filter => gestures::filter(
            Pos::<Col>::new(1),
            FilterKind::Condition {
                op: FilterOp::Gt,
                value: "6".to_owned(),
            },
        ),
        Op::Unfilter => TrameCommand::ClearActiveFilter.into(),
        Op::Cut(from, to) => move_commands(from, to, None).into(),
        Op::Undo => TrameCommand::Undo.into(),
        Op::Redo => TrameCommand::Redo.into(),
    }
}

/// The objects of `state` read whole from its document.
fn fresh(state: &mut TrameState) -> FloatingSheet {
    let held = std::mem::take(&mut state.floating);
    let mut display = vec![TrameEvent::DataReset];
    state.tell_floating(&mut display);
    state.floating = held;
    match display.pop() {
        Some(TrameEvent::Floating(sheet)) => *sheet,
        _ => FloatingSheet {
            order: Vec::new(),
            changed: Vec::new(),
            made: None,
        },
    }
}

/// The objects as the answers so far left them in the view.
fn held(state: &TrameState) -> FloatingSheet {
    match state.told_floating() {
        Some(TrameEvent::Floating(sheet)) => *sheet,
        _ => FloatingSheet {
            order: Vec::new(),
            changed: Vec::new(),
            made: None,
        },
    }
}

/// What the document holds of the objects.
fn stored(state: &TrameState) -> LoroValue {
    state
        .sheet_map(SheetRoot::Floating, &state.active_sheet)
        .get_deep_value()
}

fn seeded() -> TrameState {
    let mut state = TrameState::with_peer(PeerId::new(1));
    for (row, cells) in [
        ["", "North", "South"],
        ["Jan", "10", "4"],
        ["Feb", "3", "9"],
        ["Mar", "=B2*2", "6"],
    ]
    .iter()
    .enumerate()
    {
        for (col, text) in cells.iter().enumerate() {
            state.enter_text(
                Pos::from_usize(row),
                Pos::from_usize(col),
                (*text).to_owned(),
            );
        }
    }
    let sheet_id = state.active_sheet.clone();
    state.handle_command(TrameCommand::Floating {
        sheet_id,
        write: FloatingWrite::AddChart {
            range: rect(0, 0, 3, 2),
            place: FloatingPlace {
                cell: at(5, 1),
                inset: Point::new(Px::<Doc>::ZERO, Px::<Doc>::ZERO),
                size: Size::new(Px::<Doc>::new(300.0), Px::<Doc>::new(200.0)),
            },
        },
    });
    state
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 192, ..ProptestConfig::default() })]

    /// After each edit of two peers the view holds what a whole read gives.
    /// After the exchange both draw the same objects, as a build that opens
    /// the workbook does.
    #[test]
    fn two_peers_draw_the_same_objects(
        program in proptest::collection::vec((any::<bool>(), op()), 0..14),
    ) {
        let mut a = seeded();
        let mut b = TrameState::with_peer(PeerId::new(2));
        b.apply_remote_snapshot(&a.export_snapshot());
        for (peer, op) in program {
            let target = if peer { &mut b } else { &mut a };
            let shown = format!("{op:?}");
            for command in commands(target, op) {
                target.handle_command(command);
            }
            store(target, 'a');
            prop_assert_eq!(held(target), fresh(target), "the view missed {}", shown);
        }
        let news = |of: &TrameState, to: &TrameState| {
            let missing = loro::ExportMode::updates_owned(to.doc.oplog_vv());
            ambre_core::Payload::<ambre_core::DeltaBytes>::new(
                of.doc.export(missing).expect("a delta"),
            )
        };
        let (from_a, from_b) = (news(&a, &b), news(&b, &a));
        a.apply_remote(&from_b);
        b.apply_remote(&from_a);
        prop_assert_eq!(stored(&a), stored(&b));
        let seen = fresh(&mut a);
        prop_assert_eq!(&seen, &fresh(&mut b), "the peers draw apart");
        prop_assert_eq!(&held(&a), &seen, "the view missed the merge");
        prop_assert_eq!(&held(&b), &seen, "the view missed the merge");
        let mut c = TrameState::with_peer(PeerId::new(3));
        c.apply_remote_snapshot(&a.export_snapshot());
        c.floating = ToldFloating::default();
        prop_assert_eq!(fresh(&mut c), seen, "the reload draws apart");
    }

    /// Each undo of a program puts the objects back as they stood before the
    /// edit it reverts, and each redo as they stood after.
    #[test]
    fn an_undo_puts_the_objects_back(
        program in proptest::collection::vec(op(), 1..10),
    ) {
        let mut state = seeded();
        let mut stands = vec![stored(&state)];
        let first = state.undo_depth();
        let mut depth = first;
        for op in program {
            if matches!(op, Op::Undo | Op::Redo) {
                continue;
            }
            for command in commands(&mut state, op) {
                state.handle_command(command);
                store(&mut state, 'a');
                let now = state.undo_depth();
                prop_assert!(now >= depth, "the edit ended the history");
                if now > depth {
                    stands.push(stored(&state));
                }
                depth = now;
            }
        }
        let steps = depth - first;
        prop_assert_eq!(steps + 1, stands.len());
        for step in (0..steps).rev() {
            state.handle_command(TrameCommand::Undo);
            prop_assert_eq!(&stored(&state), &stands[step], "undo {}", step);
        }
        for after in &stands[1..] {
            state.handle_command(TrameCommand::Redo);
            prop_assert_eq!(&stored(&state), after);
        }
    }
}
