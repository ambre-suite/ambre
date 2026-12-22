// ambre-trame/src/logic/tests/group18.rs
// TrameState unit tests (group 18): the data tools. The total of shown rows,
// the data validations, the conditional formats and the personal filter views.

use super::*;
use crate::message::{ValidationKind, ValidationOnInvalid};
use ambre_bus::CellRect;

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

/// Attach `kind` to `range` of the default sheet.
fn validate(
    state: &mut TrameState,
    range: (u32, u32, u32, u32),
    kind: ValidationKind,
    on_invalid: ValidationOnInvalid,
) -> TrameOutcome {
    let (r1, c1, r2, c2) = range;
    state.handle_command(TrameCommand::AddValidation {
        sheet_id: default_sheet(),
        range: CellRect::spanning(
            CellPos::new(Pos::<Row>::new(r1), Pos::<Col>::new(c1)),
            CellPos::new(Pos::<Row>::new(r2), Pos::<Col>::new(c2)),
        ),
        kind,
        on_invalid,
        message: String::new(),
    })
}

/// A list of the words `a` and `b`.
fn a_or_b() -> ValidationKind {
    ValidationKind::List(vec!["a".to_owned(), "b".to_owned()])
}

/// The number range from `min` to `max`, both ends admitted.
fn between(min: f64, max: f64) -> crate::message::NumberBounds {
    let n = |v| ambre_core::Bounded::<crate::message::CellFloat>::new(v).expect("finite");
    crate::message::NumberBounds::new(n(min), n(max)).expect("lowest first")
}

/// The message of the first validation event of `out`, if any.
fn validation_message(out: &TrameOutcome) -> Option<(bool, String)> {
    out.display.iter().find_map(|e| match e {
        TrameEvent::ValidationError { message, .. } => Some((true, message.clone())),
        TrameEvent::ValidationWarning { message, .. } => Some((false, message.clone())),
        _ => None,
    })
}

/// A `Reject` rule refuses the write, names the rule, emits no delta and
/// leaves the cell as it was, through both write paths (`TRAME-FEAT-020`,
/// `TRAME-FEAT-047`).
#[test]
fn a_reject_rule_blocks_the_write_and_names_the_rule() {
    let mut state = TrameState::new();
    set(&mut state, 0, 0, "a");
    validate(
        &mut state,
        (0, 0, 9, 0),
        a_or_b(),
        ValidationOnInvalid::Reject,
    );
    let out = state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        text: "c".to_owned(),
    });
    assert!(out.update.is_none(), "no delta");
    assert_eq!(validation_message(&out), Some((true, "a, b".to_owned())));
    assert_eq!(read_raw(&mut state, 0, 0), "a", "the cell keeps its text");

    // The edit session path takes the same gate; a value of the list,
    // whatever its case, passes.
    state.handle_command(TrameCommand::BeginCellEdit {
        session: crate::logic::test_support::session(1),
        row: Pos::<Row>::new(3),
        col: Pos::<Col>::new(0),
    });
    let out = state.handle_command(TrameCommand::CommitCellEdit {
        session: crate::logic::test_support::session(1),
        text: "zz".to_owned(),
    });
    assert!(out.update.is_none() && validation_message(&out).is_some());
    assert_eq!(read_raw(&mut state, 3, 0), "");
    let out = state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(3),
        col: Pos::<Col>::new(0),
        text: "B".to_owned(),
    });
    assert!(out.update.is_some() && validation_message(&out).is_none());
    // A cell outside the range takes anything.
    set(&mut state, 10, 0, "c");
    assert_eq!(read_raw(&mut state, 10, 0), "c");
}

/// A `Warn` rule writes the value and warns beside it; an `Info` rule writes
/// it and says nothing (`TRAME-FEAT-021`).
#[test]
fn a_warn_rule_writes_and_warns() {
    let mut state = TrameState::new();
    validate(
        &mut state,
        (0, 0, 0, 0),
        ValidationKind::NumberRange {
            limits: between(1.0, 10.0),
            bounds: crate::message::RangeBounds::Inclusive,
        },
        ValidationOnInvalid::Warn,
    );
    validate(
        &mut state,
        (0, 1, 0, 1),
        a_or_b(),
        ValidationOnInvalid::Info,
    );
    let out = state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        text: "11".to_owned(),
    });
    assert!(out.update.is_some(), "the write lands");
    assert_eq!(
        validation_message(&out),
        Some((false, "1 <= x <= 10".to_owned()))
    );
    assert_eq!(read_cell(&mut state, 0, 0), "11");
    let out = state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(1),
        text: "c".to_owned(),
    });
    assert!(out.update.is_some() && validation_message(&out).is_none());
}

/// Each stored kind admits what it names and refuses the rest; a clear and
/// a formula pass.
#[test]
fn each_validation_kind_admits_what_it_names() {
    use crate::message::RangeBounds::{Exclusive, Inclusive};
    let mut state = TrameState::new();
    let kinds = [
        ValidationKind::NumberRange {
            limits: between(0.0, 1.0),
            bounds: Exclusive,
        },
        ValidationKind::NumberInteger {
            limits: between(1.0, 5.0),
            bounds: Inclusive,
        },
        ValidationKind::TextLength {
            min: Some(ambre_core::index::Len::new(2)),
            max: Some(ambre_core::index::Len::new(3)),
        },
    ];
    let cases: [(&[&str], &[&str]); 3] = [
        (&["0.5"], &["0", "1", "x"]),
        (&["1", "5"], &["2.5", "6", "x"]),
        (&["ab", "abc"], &["a", "abcd"]),
    ];
    for (col, (kind, (good, bad))) in (0..).zip(kinds.into_iter().zip(cases)) {
        validate(
            &mut state,
            (0, col, 9, col),
            kind,
            ValidationOnInvalid::Reject,
        );
        for (row, text) in (0..).zip(good.iter().chain(["=1/0", ""].iter())) {
            let out = state.handle_command(TrameCommand::SetCellText {
                row: Pos::<Row>::new(row),
                col: Pos::<Col>::new(col),
                text: (*text).to_owned(),
            });
            assert!(validation_message(&out).is_none(), "{text} passes");
        }
        for text in bad.iter() {
            let out = state.handle_command(TrameCommand::SetCellText {
                row: Pos::<Row>::new(5),
                col: Pos::<Col>::new(col),
                text: (*text).to_owned(),
            });
            assert!(out.update.is_none(), "{text} is refused");
        }
    }
}

/// A peer's write that breaks a local rule is applied, and the reader is
/// warned (`TRAME-FEAT-022`, `TRAME-FEAT-049`, `TRAME-FEAT-050`).
#[test]
fn a_peer_write_against_a_rule_lands_and_warns() {
    let mut base = TrameState::new();
    validate(
        &mut base,
        (0, 0, 9, 0),
        a_or_b(),
        ValidationOnInvalid::Reject,
    );
    let (mut a, mut b) = two_peers(&base);
    // The peer runs a build with no gate: it writes the entry directly.
    let key = b
        .index
        .key_at(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)))
        .expect("the rule materialized A1");
    b.doc
        .get_map(
            crate::logic::SheetContainer::of(crate::logic::SheetRoot::Cells, &default_sheet())
                .as_str(),
        )
        .insert(key.as_str(), "zz")
        .expect("the entry");
    b.doc.commit();
    let delta = b.flush_delta().expect("a delta");
    let events = a.apply_remote(&delta);
    assert_eq!(read_raw(&mut a, 0, 0), "zz", "the delta is applied");
    assert!(
        events.iter().any(|e| matches!(
            e,
            TrameEvent::ValidationWarning { message, .. } if message == "a, b"
        )),
        "the reader is warned"
    );
}

/// A rule over a whole column materializes its first cell alone and survives
/// a reload. A second rule over it replaces it, and a removal leaves none
/// (`TRAME-FEAT-020`).
#[test]
fn a_rule_is_stored_whole_and_replaced_by_an_overlap() {
    let mut state = TrameState::new();
    validate(
        &mut state,
        (0, 2, crate::TOTAL_ROWS.get() - 1, 2),
        a_or_b(),
        ValidationOnInvalid::Reject,
    );
    assert!(state.index.row_len().get() <= 1, "one line materialized");
    let mut reloaded = TrameState::new();
    reloaded
        .import_snapshot(&state.export_snapshot())
        .expect("the snapshot reads");
    let out = reloaded.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(99_999),
        col: Pos::<Col>::new(2),
        text: "c".to_owned(),
    });
    assert!(
        validation_message(&out).is_some(),
        "the rule reaches the last row"
    );
    validate(
        &mut reloaded,
        (5, 2, 5, 2),
        a_or_b(),
        ValidationOnInvalid::Warn,
    );
    assert_eq!(reloaded.validations().len(), 1, "the overlap replaced it");
    let out = reloaded.handle_command(TrameCommand::RemoveValidation {
        sheet_id: default_sheet(),
        range: CellRect::cell(CellPos::new(Pos::<Row>::new(5), Pos::<Col>::new(2))),
    });
    assert!(out.update.is_some());
    assert!(reloaded.validations().is_empty());
}

/// A kind this build does not store, and a sheet off screen, are refused.
#[test]
fn an_unstored_kind_or_an_off_screen_sheet_is_refused() {
    let mut state = TrameState::new();
    let out = validate(
        &mut state,
        (0, 0, 0, 0),
        ValidationKind::Regex("x".to_owned()),
        ValidationOnInvalid::Reject,
    );
    assert!(out.update.is_none());
    assert!(out.display.iter().any(|e| matches!(
        e,
        TrameEvent::Error {
            refusal: crate::message::TrameRefusal::RuleNotSupported
        }
    )));
    let out = state.handle_command(TrameCommand::AddValidation {
        sheet_id: Id::<Sheet>::from_text("nope".to_owned()),
        range: CellRect::cell(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0))),
        kind: a_or_b(),
        on_invalid: ValidationOnInvalid::Reject,
        message: String::new(),
    });
    assert!(out.update.is_none());
}
