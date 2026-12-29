//! The pivot tables of a sheet under any program of edits. Two peers agree,
//! the view holds what the document says, and each undo takes one step back.

use ambre_core::PeerId;
use ambre_core::id::{Id, Pivot};
use ambre_core::index::Pos;
use loro::LoroValue;
use proptest::prelude::*;

use crate::logic::gestures;
use crate::logic::test_support::{at, move_commands, rect};
use crate::logic::{SheetRoot, TrameState};
use crate::message::{
    CellPos, CellRect, HeaderRow, LabelKept, PivotArea, PivotField, PivotFigure, PivotLabel,
    PivotPart, PivotPlace, PivotShare, PivotSource, PivotTotals, PivotView, PivotWrite, SortOrder,
    SourceGrows,
};
use crate::{Col, Row, TrameCommand, TrameEvent};

/// The cells the program can fill, with room for the tables.
const SEEN: (u32, u32) = (24, 16);

/// One edit of a peer. A number picks a table, a column, a field or a figure
/// the peer sees, by its rank.
#[derive(Clone, Debug)]
enum Op {
    Make(CellPos),
    Remove(usize),
    Source(usize, CellRect, SourceGrows),
    AddField(usize, usize, PivotArea),
    MoveField(usize, usize, PivotArea, Option<usize>),
    Part(usize, usize, PivotPart),
    Order(usize, usize, SortOrder),
    RemoveField(usize, usize),
    AddValue(usize, usize),
    SetValue(usize, usize, PivotFigure, PivotShare),
    RemoveValue(usize, usize),
    Keep(usize, usize, &'static str, LabelKept),
    KeepAll(usize, usize),
    Totals(usize, PivotTotals),
    Text(CellPos, &'static str),
    InsertRow(u32),
    DeleteRow(u32),
    InsertCol(u32),
    DeleteCol(u32),
    MoveRow(u32, u32),
    Sort,
    Cut(CellRect, CellPos),
    Undo,
    Redo,
}

fn cell() -> impl Strategy<Value = CellPos> {
    (0..8u32, 0..9u32).prop_map(|(row, col)| at(row, col))
}

fn block() -> impl Strategy<Value = CellRect> {
    (0..4u32, 0..2u32, 0..4u32, 0..3u32).prop_map(|(r, c, h, w)| rect(r, c, r + h, c + w))
}

fn op() -> impl Strategy<Value = Op> {
    let table = 0..2usize;
    let nth = 0..3usize;
    let area = prop_oneof![Just(PivotArea::Rows), Just(PivotArea::Columns)];
    let part = prop_oneof![
        Just(PivotPart::Whole),
        Just(PivotPart::Year),
        Just(PivotPart::Month)
    ];
    let order = prop_oneof![Just(SortOrder::Ascending), Just(SortOrder::Descending)];
    let figure = prop_oneof![
        Just(PivotFigure::Sum),
        Just(PivotFigure::Count),
        Just(PivotFigure::Average)
    ];
    let share = prop_oneof![Just(PivotShare::Off), Just(PivotShare::OfTotal)];
    let grows = prop_oneof![Just(SourceGrows::No), Just(SourceGrows::Under)];
    let kept = prop_oneof![2 => Just(LabelKept::LeftOut), 1 => Just(LabelKept::Kept)];
    let totals = prop_oneof![Just(PivotTotals::Shown), Just(PivotTotals::Hidden)];
    let text = prop_oneof![
        Just("7"),
        Just("tea"),
        Just("=C2*2"),
        Just("=SUM(C2:C5)"),
        Just("=G2"),
        Just("")
    ];
    prop_oneof![
        1 => cell().prop_map(Op::Make),
        1 => table.clone().prop_map(Op::Remove),
        1 => (table.clone(), block(), grows).prop_map(|(t, r, g)| Op::Source(t, r, g)),
        3 => (table.clone(), nth.clone(), area.clone())
            .prop_map(|(t, c, a)| Op::AddField(t, c, a)),
        2 => (table.clone(), nth.clone(), area, proptest::option::of(nth.clone()))
            .prop_map(|(t, f, a, b)| Op::MoveField(t, f, a, b)),
        1 => (table.clone(), nth.clone(), part).prop_map(|(t, f, p)| Op::Part(t, f, p)),
        1 => (table.clone(), nth.clone(), order).prop_map(|(t, f, o)| Op::Order(t, f, o)),
        1 => (table.clone(), nth.clone()).prop_map(|(t, f)| Op::RemoveField(t, f)),
        2 => (table.clone(), nth.clone()).prop_map(|(t, c)| Op::AddValue(t, c)),
        1 => (table.clone(), nth.clone(), figure, share)
            .prop_map(|(t, v, f, s)| Op::SetValue(t, v, f, s)),
        1 => (table.clone(), nth.clone()).prop_map(|(t, v)| Op::RemoveValue(t, v)),
        2 => (table.clone(), nth.clone(), prop_oneof![Just("tea"), Just("north")], kept)
            .prop_map(|(t, c, l, k)| Op::Keep(t, c, l, k)),
        1 => (table.clone(), nth).prop_map(|(t, c)| Op::KeepAll(t, c)),
        1 => (table, totals).prop_map(|(t, s)| Op::Totals(t, s)),
        5 => (cell(), text).prop_map(|(at, text)| Op::Text(at, text)),
        1 => (0..8u32).prop_map(Op::InsertRow),
        1 => (0..8u32).prop_map(Op::DeleteRow),
        1 => (0..6u32).prop_map(Op::InsertCol),
        1 => (0..6u32).prop_map(Op::DeleteCol),
        1 => (0..6u32, 0..6u32).prop_map(|(from, to)| Op::MoveRow(from, to)),
        1 => Just(Op::Sort),
        1 => (block(), cell()).prop_map(|(from, to)| Op::Cut(from, to)),
        2 => Just(Op::Undo),
        1 => Just(Op::Redo),
    ]
}

/// The one of `list` a number picks.
fn pick<T: Clone>(list: &[T], nth: usize) -> Option<T> {
    list.get(nth % list.len().max(1)).cloned()
}

/// What `op` writes on what `state` shows, `None` when nothing is there to
/// pick.
fn write(state: &TrameState, op: &Op) -> Option<PivotWrite> {
    let tables = held(state);
    let table = |nth: usize| pick(&tables, nth);
    let sheet = state.active_sheet.clone();
    let source = |range, grows| PivotSource {
        sheet: sheet.clone(),
        range,
        grows,
    };
    let field = |table: &PivotView, nth| -> Option<PivotField> {
        let fields: Vec<PivotField> = table
            .rows
            .iter()
            .chain(&table.across)
            .map(|view| view.field.clone())
            .collect();
        pick(&fields, nth)
    };
    let value = |table: &PivotView, nth| Some(pick(&table.values, nth)?.id);
    let column = |table: &PivotView, nth| Some(pick(&table.columns, nth)?.id);
    let of = |table: &PivotView| -> Id<Pivot> { table.id.clone() };
    Some(match *op {
        Op::Make(corner) => PivotWrite::Make {
            source: source(rect(0, 0, 4, 2), SourceGrows::Under),
            place: PivotPlace::At(sheet.clone(), corner),
        },
        Op::Remove(t) => PivotWrite::Remove { id: of(&table(t)?) },
        Op::Source(t, range, grows) => PivotWrite::Source {
            id: of(&table(t)?),
            source: source(range, grows),
        },
        Op::AddField(t, c, area) => {
            let table = table(t)?;
            PivotWrite::AddField {
                id: of(&table),
                column: column(&table, c)?,
                area,
            }
        }
        Op::MoveField(t, f, area, before) => {
            let table = table(t)?;
            PivotWrite::MoveField {
                id: of(&table),
                field: field(&table, f)?,
                area,
                before: before.and_then(|nth| field(&table, nth)),
            }
        }
        Op::Part(t, f, part) => {
            let table = table(t)?;
            PivotWrite::PartOf {
                id: of(&table),
                field: field(&table, f)?,
                part,
            }
        }
        Op::Order(t, f, order) => {
            let table = table(t)?;
            PivotWrite::OrderField {
                id: of(&table),
                field: field(&table, f)?,
                order,
            }
        }
        Op::RemoveField(t, f) => {
            let table = table(t)?;
            PivotWrite::RemoveField {
                id: of(&table),
                field: field(&table, f)?,
            }
        }
        Op::AddValue(t, c) => {
            let table = table(t)?;
            PivotWrite::AddValue {
                id: of(&table),
                column: column(&table, c)?,
            }
        }
        Op::SetValue(t, v, figure, share) => {
            let table = table(t)?;
            PivotWrite::SetValue {
                id: of(&table),
                value: value(&table, v)?,
                figure,
                share,
            }
        }
        Op::RemoveValue(t, v) => {
            let table = table(t)?;
            PivotWrite::RemoveValue {
                id: of(&table),
                value: value(&table, v)?,
            }
        }
        Op::Keep(t, c, label, kept) => {
            let table = table(t)?;
            PivotWrite::Keep {
                id: of(&table),
                column: column(&table, c)?,
                labels: vec![PivotLabel::Text(label.to_owned())],
                kept,
            }
        }
        Op::KeepAll(t, c) => {
            let table = table(t)?;
            PivotWrite::KeepAll {
                id: of(&table),
                column: column(&table, c)?,
            }
        }
        Op::Totals(t, totals) => PivotWrite::Totals {
            id: of(&table(t)?),
            totals,
        },
        _ => return None,
    })
}

/// The commands `op` makes on what `state` shows.
fn commands(state: &TrameState, op: &Op) -> gestures::Gesture {
    if let Some(write) = write(state, op) {
        return TrameCommand::Pivot { write }.into();
    }
    match *op {
        Op::Text(at, text) => gestures::enter(at.row, at.col, text),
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
            rect(0, 0, 5, 2),
            ambre_core::index::Len::new(1),
            SortOrder::Descending,
            HeaderRow::Present,
        ),
        Op::Cut(from, to) => move_commands(from, to, None).into(),
        Op::Undo => TrameCommand::Undo.into(),
        Op::Redo => TrameCommand::Redo.into(),
        _ => Vec::new().into(),
    }
}

/// The tables as the answers so far left them in the view.
fn held(state: &TrameState) -> Vec<PivotView> {
    match state.told_pivots() {
        Some(TrameEvent::Pivots(sheet)) => sheet.tables,
        _ => Vec::new(),
    }
}

/// What the document holds of the tables.
fn stored(state: &TrameState) -> LoroValue {
    state
        .sheet_map(SheetRoot::Pivots, &state.active_sheet)
        .get_deep_value()
}

/// What each cell shows, the figures and the formulas that read them.
fn cells(state: &TrameState) -> Vec<String> {
    rect(0, 0, SEEN.0, SEEN.1)
        .cells()
        .map(|at| state.cell_text(at))
        .collect()
}

/// A peer that opens the workbook of `state`.
fn opened(state: &TrameState, peer: u64) -> TrameState {
    let mut opened = TrameState::with_peer(PeerId::new(peer));
    opened.apply_remote_snapshot(&state.export_snapshot());
    opened
}

fn seeded() -> TrameState {
    let mut state = TrameState::with_peer(PeerId::new(1));
    for (row, cells) in [
        ["Region", "Product", "Amount"],
        ["North", "Tea", "10"],
        ["South", "Tea", "20"],
        ["North", "Milk", "5"],
        ["South", "Milk", "=C2+1"],
    ]
    .iter()
    .enumerate()
    {
        for (col, text) in cells.iter().enumerate() {
            state.enter_text(Pos::from_usize(row), Pos::from_usize(col), *text);
        }
    }
    let start = [
        Op::Make(at(0, 5)),
        Op::AddField(0, 0, PivotArea::Rows),
        Op::AddValue(0, 2),
    ];
    for op in start {
        let gesture = commands(&state, &op);
        state.act(gesture);
    }
    state
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 192, ..ProptestConfig::default() })]

    /// After each edit of two peers the tables hold what a peer that opens
    /// the workbook works out. After the exchange both show the same cells
    /// (`PIVOT-017`).
    #[test]
    fn two_peers_work_out_the_same_tables(
        program in proptest::collection::vec((any::<bool>(), op()), 0..14),
    ) {
        let mut a = seeded();
        let mut b = opened(&a, 2);
        for (peer, op) in program {
            let target = if peer { &mut b } else { &mut a };
            let gesture = commands(target, &op);
            target.act(gesture);
            let fresh = opened(target, 9);
            prop_assert_eq!(held(target), held(&fresh), "the view missed {:?}", &op);
            prop_assert_eq!(cells(target), cells(&fresh), "the cells missed {:?}", &op);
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
        prop_assert_eq!(held(&a), held(&b), "the peers show other tables");
        let seen = cells(&a);
        prop_assert_eq!(&seen, &cells(&b), "the peers show other cells");
        prop_assert_eq!(seen, cells(&opened(&a, 3)), "the reload shows other cells");
    }

    /// Each undo of a program puts the settings back as they stood before the
    /// edit it reverts, and each redo as they stood after.
    #[test]
    fn an_undo_puts_the_settings_back(
        program in proptest::collection::vec(op(), 1..10),
    ) {
        let mut state = seeded();
        let mut stands = vec![(stored(&state), cells(&state))];
        let first = state.undo_depth();
        let mut depth = first;
        for op in program {
            if matches!(op, Op::Undo | Op::Redo) {
                continue;
            }
            let gesture = commands(&state, &op);
            state.act(gesture);
            let now = state.undo_depth();
            prop_assert!(now >= depth && now <= depth + 1, "{:?} took {} steps", op, now - depth);
            if now > depth {
                stands.push((stored(&state), cells(&state)));
            }
            depth = now;
        }
        for (stood, shown) in stands.iter().rev().skip(1) {
            state.handle_command(TrameCommand::Undo);
            prop_assert_eq!(&stored(&state), stood);
            prop_assert_eq!(&cells(&state), shown);
        }
        for (stood, shown) in &stands[1..] {
            state.handle_command(TrameCommand::Redo);
            prop_assert_eq!(&stored(&state), stood);
            prop_assert_eq!(&cells(&state), shown);
        }
    }
}
