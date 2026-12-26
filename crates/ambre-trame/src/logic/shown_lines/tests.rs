//! What the state keeps of the lines a view shows, and what it refuses then
//! (`TRAME-UI-284`), and a fill whose sheet the reader left (`TRAME-UI-282`).

use crate::logic::test_support::session;
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{LineLayout, SelectionKind, TrameCommand, TrameEvent, TrameRefusal};
use ambre_bus::{CellPos, CellRect};
use ambre_bus::{Col, Row};
use ambre_core::Seq;
use ambre_core::index::Pos;

const COL_0: Pos<Col> = Pos::<Col>::new(0);

fn row(n: u32) -> Pos<Row> {
    Pos::<Row>::new(n)
}

/// A state one view follows, over `rows` rows, and a peer.
fn followed(rows: u32) -> (TrameState, TrameState) {
    let mut state = TrameState::new();
    let cells = (0..rows)
        .map(|r| (CellPos::new(row(r), COL_0), format!("{r}")))
        .collect();
    state.handle_command(TrameCommand::SetCellsBatch { cells });
    let mut peer = TrameState::new();
    peer.import_snapshot(&state.export_snapshot())
        .expect("a fresh snapshot reads");
    state.handle_command(TrameCommand::Shows { layout: None });
    (state, peer)
}

fn merge(state: &mut TrameState, peer: &mut TrameState, cmd: TrameCommand) -> Vec<TrameEvent> {
    let delta = peer.handle_command(cmd).update.expect("the peer wrote");
    state.apply_remote(&delta)
}

fn layout_of(events: &[TrameEvent]) -> Seq<LineLayout> {
    let told = events.iter().find_map(|e| match e {
        TrameEvent::LinesMoved { to, .. } => Some(*to),
        _ => None,
    });
    told.expect("the merge tells the lines")
}

fn refused(out: &TrameOutcome) -> bool {
    out.display.iter().any(|e| {
        matches!(
            e,
            TrameEvent::Error {
                refusal: TrameRefusal::LinesMoved
            }
        )
    })
}

fn write(state: &mut TrameState, at: u32, text: &str) -> TrameOutcome {
    state.handle_command(TrameCommand::SetCellText {
        row: row(at),
        col: COL_0,
        text: text.to_owned(),
    })
}

fn text(state: &mut TrameState, at: u32) -> String {
    let out = state.handle_command(TrameCommand::ScrollViewport {
        version: Seq::nth(9),
        row_start: row(at),
        row_end: row(at),
        col_start: COL_0,
        col_end: COL_0,
    });
    let cells = out.display.into_iter().find_map(|e| match e {
        TrameEvent::ViewportData { cells, .. } => Some(cells),
        _ => None,
    });
    cells
        .and_then(|cells| cells.into_iter().next())
        .map(|cell| cell.raw)
        .unwrap_or_default()
}

/// A tab sleeps while a peer inserts fifty rows. The state holds three orders
/// at each step, the one on screen among them, so a write of the sleeping
/// view still lands.
#[test]
fn a_sleeping_view_keeps_three_orders() {
    let (mut state, mut peer) = followed(4);
    for _ in 0..50 {
        merge(
            &mut state,
            &mut peer,
            TrameCommand::InsertRow { at: row(0) },
        );
        let kept = state.shown_lines.as_ref().map(|s| s.kept.len());
        assert!(kept <= Some(3), "{kept:?} orders are kept");
    }
    assert!(!refused(&write(&mut state, 2, "new")));
    assert_eq!(text(&mut state, 52), "new");
}

/// The view wakes and confirms a layout whose order was let go. A write is
/// refused then, and lands once the view confirms the last one.
#[test]
fn a_layout_let_go_is_refused_until_the_view_catches_up() {
    let (mut state, mut peer) = followed(4);
    let layouts: Vec<_> = (0..6)
        .map(|_| {
            let at = row(0);
            layout_of(&merge(
                &mut state,
                &mut peer,
                TrameCommand::InsertRow { at },
            ))
        })
        .collect();
    let shows = |state: &mut TrameState, n: usize| {
        let layout = layouts.get(n).copied();
        state.handle_command(TrameCommand::Shows { layout });
    };
    shows(&mut state, 0);
    assert!(refused(&write(&mut state, 3, "lost")));
    shows(&mut state, 5);
    assert!(!refused(&write(&mut state, 8, "new")));
    assert_eq!(text(&mut state, 8), "new");
    let kept = state.shown_lines.as_ref().map(|s| s.kept.len());
    assert_eq!(kept, Some(0), "a view up to date costs no order");
}

/// A sort of more rows than one event tells names the lines of the selection
/// alone. Each write still lands on its row.
#[test]
fn a_long_sort_tells_the_lines_of_the_selection() {
    let (mut state, mut peer) = followed(3000);
    let at = CellPos::new(row(7), COL_0);
    state.handle_command(TrameCommand::SetActiveCell {
        row: at.row,
        col: at.col,
        corner_row: at.row,
        corner_col: at.col,
        extra: Vec::new(),
        kind: SelectionKind::Cells,
    });
    let sheet_id = state.active_sheet.clone();
    let events = merge(
        &mut state,
        &mut peer,
        TrameCommand::SortRange {
            sheet_id,
            rect: CellRect::spanning(CellPos::new(row(0), COL_0), CellPos::new(row(2999), COL_0)),
            sort_col: ambre_core::index::Len::<Col>::ZERO,
            order: crate::message::SortOrder::Descending,
            header: crate::message::HeaderRow::Absent,
        },
    );
    let rows = events.iter().find_map(|e| match e {
        TrameEvent::LinesMoved { rows, .. } => Some(rows),
        _ => None,
    });
    let rows = rows.expect("the merge tells the lines");
    assert_eq!(rows.told, crate::message::Told::Some);
    assert!(rows.runs.len() < 4, "{} runs", rows.runs.len());
    assert_eq!(rows.kept(row(7)), Some(row(2992)));
    assert!(!refused(&write(&mut state, 9, "new")));
    assert_eq!(text(&mut state, 2990), "new");
}

/// A fill leaves after a tab press, and a peer inserted a row on the sheet
/// left behind. Its cells are read on the lines the reader saw there.
#[test]
fn a_fill_of_the_sheet_left_behind_lands_on_its_rows() {
    let (mut state, mut peer) = followed(5);
    let home = state.active_sheet.clone();
    state.handle_command(TrameCommand::CreateSheet {
        name: crate::logic::test_support::sheet("Other"),
    });
    let other = state.all_sheet_ids().into_iter().find(|id| *id != home);
    let other = other.expect("the second sheet exists");
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: home.clone(),
    });
    state.handle_command(TrameCommand::BeginCellEdit {
        session: session(1),
        row: row(1),
        col: COL_0,
        seen: None,
    });
    state.handle_command(TrameCommand::ActivateSheet { sheet_id: other });
    merge(
        &mut state,
        &mut peer,
        TrameCommand::InsertRow { at: row(0) },
    );
    state.handle_command(TrameCommand::FillCellEdit {
        session: session(1),
        cells: vec![CellPos::new(row(1), COL_0), CellPos::new(row(2), COL_0)],
        text: "new".to_owned(),
    });
    state.handle_command(TrameCommand::ActivateSheet { sheet_id: home });
    let held: Vec<String> = (0..6).map(|r| text(&mut state, r)).collect();
    assert_eq!(held, ["", "0", "new", "new", "3", "4"]);
}
