use crate::logic::test_support::at;
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{FilterKind, TrameRefusal};
use crate::{CellPos, CellRect, Col, SelectionKind, TrameCommand, TrameEvent};
use ambre_core::index::Pos;

/// A sheet whose cell at `(r, c)` reads `r<r>c<c>`, over `rows` by `cols`.
fn sheet(rows: u32, cols: u32) -> TrameState {
    let mut state = TrameState::new();
    for r in 0..rows {
        for c in 0..cols {
            put(&mut state, at(r, c), &format!("r{r}c{c}"));
        }
    }
    state
}

fn put(state: &mut TrameState, cell: CellPos, text: &str) {
    state.handle_command(TrameCommand::SetCellText {
        row: cell.row,
        col: cell.col,
        text: text.to_owned(),
    });
    state.handle_command(TrameCommand::CommitEdit);
}

/// Select from `anchor` to `corner`, beside the committed `extra`.
fn select(
    state: &mut TrameState,
    anchor: CellPos,
    corner: CellPos,
    extra: Vec<CellRect>,
    kind: SelectionKind,
) {
    state.handle_command(TrameCommand::SetActiveCell {
        row: anchor.row,
        col: anchor.col,
        corner_row: corner.row,
        corner_col: corner.col,
        extra,
        kind,
    });
}

fn text(state: &TrameState, cell: CellPos) -> String {
    state.cell_source(cell).as_str().to_owned()
}

/// The first column, as far as the used range goes.
fn first_column(state: &TrameState) -> Vec<String> {
    (0..state.index.row_len().get())
        .map(|r| text(state, at(r, 0)))
        .collect()
}

/// The first row, as far as the used range goes.
fn first_row(state: &TrameState) -> Vec<String> {
    (0..state.index.col_len().get())
        .map(|c| text(state, at(0, c)))
        .collect()
}

fn refused(outcome: &TrameOutcome) -> bool {
    outcome.update.is_none()
        && outcome.display.iter().any(|event| {
            matches!(
                event,
                TrameEvent::Error {
                    refusal: TrameRefusal::TooManyLines
                }
            )
        })
}

fn peer_of(from: &TrameState) -> TrameState {
    let mut peer = TrameState::new();
    peer.import_snapshot(&from.export_snapshot())
        .expect("a snapshot this build wrote");
    peer
}

/// `TRAME-374`: each of the four inserts adds the lines the selection holds, on
/// its own side. Either corner may be the active one.
#[test]
fn an_insert_adds_as_many_lines_as_are_selected() {
    for (anchor, corner) in [(at(1, 1), at(2, 2)), (at(2, 2), at(1, 1))] {
        let after = |command| {
            let mut state = sheet(4, 4);
            select(&mut state, anchor, corner, vec![], SelectionKind::Cells);
            state.handle_command(command);
            state
        };
        assert_eq!(
            first_column(&after(TrameCommand::InsertRowAbove)),
            ["r0c0", "", "", "r1c0", "r2c0", "r3c0"]
        );
        assert_eq!(
            first_column(&after(TrameCommand::InsertRowBelow)),
            ["r0c0", "r1c0", "r2c0", "", "", "r3c0"]
        );
        assert_eq!(
            first_row(&after(TrameCommand::InsertColLeft)),
            ["r0c0", "", "", "r0c1", "r0c2", "r0c3"]
        );
        assert_eq!(
            first_row(&after(TrameCommand::InsertColRight)),
            ["r0c0", "r0c1", "r0c2", "", "", "r0c3"]
        );
    }
}

/// `TRAME-374`: a disjoint selection counts the rectangle of the active cell.
#[test]
fn a_disjoint_selection_counts_the_rectangle_of_the_active_cell() {
    let mut state = sheet(6, 1);
    let extra = vec![CellRect::spanning(at(0, 0), at(0, 0))];
    select(&mut state, at(3, 0), at(4, 0), extra, SelectionKind::Rows);
    state.handle_command(TrameCommand::InsertRowAbove);
    assert_eq!(
        first_column(&state),
        ["r0c0", "r1c0", "r2c0", "", "", "r3c0", "r4c0", "r5c0"]
    );
}

/// `TRAME-374`: a band of columns selects every row and the whole sheet
/// every column, and each inserts one line of the axis it covers whole.
#[test]
fn an_axis_selected_whole_adds_one_line() {
    let last_col = crate::LAST_COL.get();
    let mut state = sheet(2, 2);
    select(
        &mut state,
        at(0, 0),
        at(0, last_col),
        vec![],
        SelectionKind::Cols,
    );
    state.handle_command(TrameCommand::InsertColLeft);
    assert_eq!(first_row(&state), ["", "r0c0", "r0c1"]);
    let mut state = sheet(2, 2);
    select(&mut state, at(0, 0), at(0, 1), vec![], SelectionKind::Cols);
    state.handle_command(TrameCommand::InsertRowAbove);
    assert_eq!(first_column(&state), ["", "r0c0", "r1c0"]);
}

/// `TRAME-375`: the lines go in one delta and out in one undo, and the
/// formulas on both peers follow.
#[test]
fn several_lines_insert_in_one_delta_and_one_undo() {
    let mut a = sheet(4, 1);
    for r in 0..4 {
        put(&mut a, at(r, 0), &format!("{}", r + 1));
    }
    put(&mut a, at(0, 1), "=SUM(A1:A4)");
    put(&mut a, at(1, 1), "=A4");
    let mut b = peer_of(&a);
    select(&mut a, at(1, 0), at(3, 0), vec![], SelectionKind::Cells);
    let outcome = a.handle_command(TrameCommand::InsertRowAbove);
    b.apply_remote(&outcome.update.expect("one delta carries every line"));
    for state in [&a, &b] {
        assert_eq!(first_column(state), ["1", "", "", "", "2", "3", "4"]);
        assert_eq!(text(state, at(0, 1)), "=SUM(A1:A7)");
        assert_eq!(text(state, at(4, 1)), "=A7");
    }
    a.handle_command(TrameCommand::Undo);
    assert_eq!(first_column(&a), ["1", "2", "3", "4"]);
    assert_eq!(text(&a, at(0, 1)), "=SUM(A1:A4)");
}

/// `TRAME-376`: more lines than one write adds, or than the grid has room
/// for, insert nothing and say so.
#[test]
fn an_insert_past_the_bounds_is_refused_whole() {
    let mut state = sheet(2, 2);
    let rows = crate::logic::document::schema::MATERIALIZE_ROWS.get();
    select(
        &mut state,
        at(0, 0),
        at(rows, 0),
        vec![],
        SelectionKind::Rows,
    );
    assert!(refused(&state.handle_command(TrameCommand::InsertRowAbove)));
    // The grid holds a thousand columns, and two are used.
    let almost = crate::TOTAL_COLS.get() - 2;
    select(
        &mut state,
        at(0, 0),
        at(0, almost),
        vec![],
        SelectionKind::Cols,
    );
    assert!(refused(&state.handle_command(TrameCommand::InsertColLeft)));
    assert_eq!(first_column(&state), ["r0c0", "r1c0"]);
    select(
        &mut state,
        at(0, 0),
        at(0, almost - 1),
        vec![],
        SelectionKind::Cols,
    );
    state.handle_command(TrameCommand::InsertColLeft);
    assert_eq!(
        state.index.col_len(),
        crate::TOTAL_COLS,
        "the last that fits"
    );
}

/// `TRAME-086`: several lines past the used range write nothing, as one does.
#[test]
fn several_lines_past_the_used_range_write_nothing() {
    let mut state = sheet(2, 1);
    select(&mut state, at(2, 0), at(4, 0), vec![], SelectionKind::Rows);
    let outcome = state.handle_command(TrameCommand::InsertRowBelow);
    assert!(outcome.update.is_none() && outcome.display.is_empty());
    assert_eq!(state.index.row_len().get(), 2);
}

/// `TRAME-377`: a merged block grows by the rows inserted across it. A filter
/// keeps the rows it hides, and each new row shows.
#[test]
fn a_merge_and_a_filter_follow_an_insert_of_several_lines() {
    let mut state = sheet(5, 1);
    state.handle_command(TrameCommand::ApplyFilter {
        sheet_id: state.active_sheet.clone(),
        col: Pos::<Col>::ZERO,
        kind: FilterKind::Values(["r0c0", "r1c0", "r2c0", "r4c0"].map(str::to_owned).to_vec()),
    });
    state.handle_command(TrameCommand::MergeCells {
        rect: CellRect::spanning(at(0, 1), at(2, 1)),
    });
    select(&mut state, at(1, 0), at(2, 0), vec![], SelectionKind::Cells);
    state.handle_command(TrameCommand::InsertRowAbove);
    let hidden: Vec<u32> = state.hidden_rows.iter().map(|row| row.get()).collect();
    assert_eq!(hidden, [5], "the row of r3c0, two lower");
    assert_eq!(
        state.merges.get(&at(0, 1)),
        Some(&at(4, 1)),
        "from B1 to B5"
    );
}

/// `TRAME-378`: two peers insert at one place at once. Each keeps every line,
/// and neither run splits the other.
#[test]
fn two_inserts_at_one_place_keep_each_run_whole() {
    let mut a = sheet(2, 1);
    let mut b = peer_of(&a);
    let insert = |state: &mut TrameState, mark: &str, n: u32| {
        select(state, at(1, 0), at(n, 0), vec![], SelectionKind::Rows);
        state.handle_command(TrameCommand::InsertRowAbove);
        for r in 1..=n {
            put(state, at(r, 0), mark);
        }
    };
    insert(&mut a, "a", 3);
    insert(&mut b, "b", 2);
    let (from_a, from_b) = (a.export_snapshot(), b.export_snapshot());
    a.import_snapshot(&from_b).expect("the snapshot of b");
    b.import_snapshot(&from_a).expect("the snapshot of a");
    assert_eq!(first_column(&a), first_column(&b));
    let marks = first_column(&a).concat();
    assert!(
        ["r0c0aaabbr1c0", "r0c0bbaaar1c0"].contains(&marks.as_str()),
        "{marks}"
    );
}

/// `TRAME-369`: an insert of several lines moves an anchored reference by
/// their number, on each axis, and keeps each `$`. One undo gives it back.
#[test]
fn an_insert_of_several_lines_carries_the_anchored_references() {
    let mut state = TrameState::new();
    for (row, value) in ["1", "2", "3", "4"].into_iter().enumerate() {
        put(&mut state, at(u32::try_from(row).unwrap(), 0), value);
    }
    put(&mut state, at(0, 3), "=$A$2+A$3+SUM($A$1:$A$4)");
    // Rows 2 and 3 are selected: two rows enter above them, in the range.
    select(&mut state, at(1, 0), at(2, 0), vec![], SelectionKind::Cells);
    state.handle_command(TrameCommand::InsertRowAbove);
    assert_eq!(text(&state, at(0, 3)), "=$A$4+A$5+SUM($A$1:$A$6)");
    // Two columns enter on the left of A.
    select(&mut state, at(0, 0), at(0, 1), vec![], SelectionKind::Cells);
    state.handle_command(TrameCommand::InsertColLeft);
    assert_eq!(text(&state, at(0, 5)), "=$C$4+C$5+SUM($C$1:$C$6)");
    state.handle_command(TrameCommand::Undo);
    assert_eq!(text(&state, at(0, 3)), "=$A$4+A$5+SUM($A$1:$A$6)");
    state.handle_command(TrameCommand::Undo);
    assert_eq!(text(&state, at(0, 3)), "=$A$2+A$3+SUM($A$1:$A$4)");
}
