// ambre-trame/src/logic/tests/group18.rs
// TrameState unit tests (group 18): the data tools. The total of shown rows,
// the data validations, the conditional formats and the personal filter views.

use super::*;

fn set(state: &mut TrameState, row: u32, col: u32, text: &str) {
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(row),
        col: Pos::<Col>::new(col),
        text: text.to_owned(),
    });
}

fn default_sheet() -> Id<Sheet> {
    Id::<Sheet>::from_text("s0".to_owned())
}

/// Filter column `col` of the active sheet to the values above `value`.
fn keep_above(state: &mut TrameState, col: u32, value: &str) -> TrameOutcome {
    state.handle_command(TrameCommand::ApplyFilter {
        sheet_id: default_sheet(),
        col: Pos::<Col>::new(col),
        kind: FilterKind::Condition {
            op: FilterOp::Gt,
            value: value.to_owned(),
        },
    })
}

fn clear(state: &mut TrameState) -> TrameOutcome {
    state.handle_command(TrameCommand::ClearFilter {
        sheet_id: default_sheet(),
    })
}

/// Two peers on one workbook, each with its own peer id.
fn two_peers(base: &TrameState) -> (TrameState, TrameState) {
    let snapshot = base.export_snapshot();
    let mut a = TrameState::with_peer(ambre_core::PeerId::new(11));
    a.import_snapshot(&snapshot).expect("the snapshot reads");
    let mut b = TrameState::with_peer(ambre_core::PeerId::new(22));
    b.import_snapshot(&snapshot).expect("the snapshot reads");
    (a, b)
}

/// A `SUBTOTAL` skips the rows the shared filter hides, and reads them again
/// when the filter clears or an edit shows them (`TRAME-061`). A `SUM` over
/// the same cells keeps every row.
#[test]
fn a_subtotal_skips_the_rows_the_filter_hides() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["1", "2", "3", "4"]);
    set(&mut state, 0, 2, "=SUBTOTAL(9,A1:A4)");
    set(&mut state, 1, 2, "=SUM(A1:A4)");
    set(&mut state, 2, 2, "=SUBTOTAL(109,A:A)");
    assert_eq!(read_cell(&mut state, 0, 2), "10");

    keep_above(&mut state, 0, "2");
    assert!(is_filtered(&mut state, 0, 0) && is_filtered(&mut state, 1, 0));
    assert_eq!(read_cell(&mut state, 0, 2), "7", "rows 1 and 2 are skipped");
    assert_eq!(read_cell(&mut state, 1, 2), "10", "SUM keeps every row");
    assert_eq!(read_cell(&mut state, 2, 2), "7", "a whole column, code 109");

    // An edit shows row 1 again: the total follows the recomputed filter.
    set(&mut state, 0, 0, "5");
    assert!(!is_filtered(&mut state, 0, 0));
    assert_eq!(read_cell(&mut state, 0, 2), "12");

    clear(&mut state);
    assert_eq!(read_cell(&mut state, 0, 2), "14");
}

/// Each function number names its aggregate over the shown rows alone.
#[test]
fn each_subtotal_number_folds_the_shown_rows() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["100", "2", "4", "x"]);
    for (row, code) in (0..).zip(1..=11) {
        set(&mut state, row, 3, &format!("=SUBTOTAL({code},A1:A4)"));
    }
    // Hide the row of 100; keep 2, 4 and the text, which `Gt` keeps as text.
    state.handle_command(TrameCommand::ApplyFilter {
        sheet_id: default_sheet(),
        col: Pos::<Col>::new(0),
        kind: FilterKind::Condition {
            op: FilterOp::Ne,
            value: "100".to_owned(),
        },
    });
    let read: Vec<String> = (0..11).map(|row| read_cell(&mut state, row, 3)).collect();
    let want = [
        "3",
        "2",
        "3",
        "4",
        "2",
        "8",
        "1.414213562",
        "1",
        "6",
        "2",
        "1",
    ];
    for (code, (got, want)) in (1..).zip(read.iter().zip(want)) {
        assert!(got.starts_with(want), "code {code}: {got} is not {want}");
    }
}

/// A `SUBTOTAL` inside the range of another reads as blank, so a grand
/// total counts each row once (`TRAME-344`).
#[test]
fn a_nested_subtotal_counts_once() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["1", "2", "=SUBTOTAL(9,A1:A2)", "4"]);
    set(&mut state, 0, 1, "=SUBTOTAL(9,A1:A4)");
    set(&mut state, 1, 1, "=SUM(A1:A4)");
    assert_eq!(read_cell(&mut state, 2, 0), "3");
    assert_eq!(
        read_cell(&mut state, 0, 1),
        "7",
        "the nested total is skipped"
    );
    assert_eq!(read_cell(&mut state, 1, 1), "10", "SUM reads it");
}

/// A function number outside 1 to 11 and 101 to 111, or a call with no
/// range, answers `#VALUE!` (`TRAME-346`).
#[test]
fn a_subtotal_number_that_names_no_aggregate_answers_value() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["1", "2"]);
    for (row, text) in (0..).zip([
        "=SUBTOTAL(0,A1:A2)",
        "=SUBTOTAL(12,A1:A2)",
        "=SUBTOTAL(100,A1:A2)",
        "=SUBTOTAL(112,A1:A2)",
        "=SUBTOTAL(9)",
        "=SUBTOTAL(\"x\",A1:A2)",
    ]) {
        set(&mut state, row, 2, text);
        assert_eq!(read_cell(&mut state, row, 2), "#VALUE!", "{text}");
    }
}

/// The filter marks are document state: a peer that takes the filter
/// through a delta reads the same total, filtered and cleared (`TRAME-345`).
#[test]
fn two_peers_read_one_subtotal_under_a_filter() {
    let mut base = TrameState::new();
    seed_col_a(&mut base, &["1", "2", "3"]);
    set(&mut base, 0, 1, "=SUBTOTAL(9,A1:A3)");
    let (mut a, mut b) = two_peers(&base);
    let delta = keep_above(&mut a, 0, "1").update.expect("the filter");
    b.apply_remote(&delta);
    assert_eq!(read_cell(&mut a, 0, 1), "5");
    assert_eq!(read_cell(&mut b, 0, 1), "5", "the peer skips the same row");
    let delta = clear(&mut b).update.expect("the clear");
    a.apply_remote(&delta);
    assert_eq!(read_cell(&mut a, 0, 1), "6");
    assert_eq!(read_cell(&mut b, 0, 1), "6");
}

/// A `SUBTOTAL` over another sheet skips the rows that sheet's filter hides,
/// whichever tab is active, and keeps them after a reload.
#[test]
fn a_subtotal_reads_the_filter_of_the_sheet_it_names() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["1", "2", "3"]);
    keep_above(&mut state, 0, "2");
    state.handle_command(TrameCommand::CreateSheet {
        name: crate::logic::test_support::sheet("Two"),
    });
    let two = second_sheet_id(&state);
    state.handle_command(TrameCommand::ActivateSheet { sheet_id: two });
    set(&mut state, 0, 0, "=SUBTOTAL(9,Sheet1!A1:A3)");
    assert_eq!(read_cell(&mut state, 0, 0), "3");
    let mut reloaded = TrameState::new();
    reloaded
        .import_snapshot(&state.export_snapshot())
        .expect("the snapshot reads");
    let two = second_sheet_id(&reloaded);
    reloaded.handle_command(TrameCommand::ActivateSheet { sheet_id: two });
    assert_eq!(read_cell(&mut reloaded, 0, 0), "3");
}
