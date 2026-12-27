// ambre-trame/src/logic/tests/group18.rs
// TrameState unit tests (group 18): the data tools. The total of shown rows,
// the data validations, the conditional formats and the personal filter views.

use super::*;
use crate::message::{ValidationKind, ValidationOnInvalid, ValidationTone};
use ambre_bus::CellRect;

fn set(state: &mut TrameState, row: u32, col: u32, text: &str) {
    state.enter_text(Pos::<Row>::new(row), Pos::<Col>::new(col), text.to_owned());
}

fn default_sheet() -> Id<Sheet> {
    Id::<Sheet>::from_text("s0".to_owned())
}

/// Filter column `col` of the active sheet to the values above `value`.
fn keep_above(state: &mut TrameState, col: u32, value: &str) -> TrameOutcome {
    state.filter_column(
        Pos::<Col>::new(col),
        FilterKind::Condition {
            op: FilterOp::Gt,
            value: value.to_owned(),
        },
    )
}

fn clear(state: &mut TrameState) -> TrameOutcome {
    state.unfilter()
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
    state.filter_column(
        Pos::<Col>::new(0),
        FilterKind::Condition {
            op: FilterOp::Ne,
            value: "100".to_owned(),
        },
    );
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
/// total counts each row once (`TRAME-359`).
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
/// range, answers `#VALUE!` (`TRAME-361`).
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
/// through a delta reads the same total, filtered and cleared (`TRAME-360`).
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
    state.validate(
        CellRect::spanning(
            CellPos::new(Pos::<Row>::new(r1), Pos::<Col>::new(c1)),
            CellPos::new(Pos::<Row>::new(r2), Pos::<Col>::new(c2)),
        ),
        kind,
        on_invalid,
        String::new(),
    )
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
    let out = state.enter_text(Pos::<Row>::new(0), Pos::<Col>::new(0), "c".to_owned());
    assert!(out.update.is_none(), "no delta");
    assert_eq!(validation_message(&out), Some((true, "a, b".to_owned())));
    assert_eq!(read_raw(&mut state, 0, 0), "a", "the cell keeps its text");

    // The edit session path takes the same gate; a value of the list,
    // whatever its case, passes.
    state.handle_command(TrameCommand::BeginCellEdit {
        session: crate::logic::test_support::session(1),
        row: Pos::<Row>::new(3),
        col: Pos::<Col>::new(0),
        seen: None,
    });
    let out = state.handle_command(TrameCommand::CommitCellEdit {
        session: crate::logic::test_support::session(1),
        text: "zz".to_owned(),
    });
    assert!(out.update.is_none() && validation_message(&out).is_some());
    assert_eq!(read_raw(&mut state, 3, 0), "");
    let out = state.enter_text(Pos::<Row>::new(3), Pos::<Col>::new(0), "B".to_owned());
    assert!(out.update.is_some() && validation_message(&out).is_none());
    // A cell outside the range takes anything.
    set(&mut state, 10, 0, "c");
    assert_eq!(read_raw(&mut state, 10, 0), "c");
}

/// A `Warn` rule writes the value and warns beside it (`TRAME-FEAT-021`).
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
    let out = state.enter_text(Pos::<Row>::new(0), Pos::<Col>::new(0), "11".to_owned());
    assert!(out.update.is_some(), "the write lands");
    assert_eq!(
        validation_message(&out),
        Some((false, "1 <= x <= 10".to_owned()))
    );
    assert_eq!(read_cell(&mut state, 0, 0), "11");
}

/// The tone and the message of each notice of `out`.
fn notices(out: &TrameOutcome) -> Vec<(ValidationTone, String)> {
    out.display
        .iter()
        .filter_map(|e| match e {
            TrameEvent::ValidationWarning { tone, message, .. } => Some((*tone, message.clone())),
            _ => None,
        })
        .collect()
}

/// An `Info` rule writes the value and shows its message as a plain notice,
/// or the rule itself when the author wrote none (`TRAME-FEAT-101`).
#[test]
fn an_info_rule_writes_and_shows_its_message() {
    let mut state = TrameState::new();
    validate(
        &mut state,
        (0, 0, 9, 0),
        a_or_b(),
        ValidationOnInvalid::Info,
    );
    let out = state.enter_text(Pos::<Row>::new(0), Pos::<Col>::new(0), "c".to_owned());
    assert!(out.update.is_some(), "the write lands");
    assert_eq!(read_cell(&mut state, 0, 0), "c");
    assert_eq!(
        notices(&out),
        [(ValidationTone::Information, "a, b".to_owned())]
    );
    let out = state.enter_text(Pos::<Row>::new(1), Pos::<Col>::new(0), "a".to_owned());
    assert_eq!(notices(&out), [], "a value the rule admits shows nothing");
}

/// A paste over an `Info` rule, then a `Warn` rule, shows the warning alone
/// (`TRAME-FEAT-082`).
#[test]
fn a_warning_comes_before_a_message_of_the_same_paste() {
    let mut state = TrameState::new();
    validate(
        &mut state,
        (0, 0, 0, 0),
        a_or_b(),
        ValidationOnInvalid::Info,
    );
    validate(
        &mut state,
        (1, 0, 1, 0),
        ValidationKind::List(vec!["x".to_owned()]),
        ValidationOnInvalid::Warn,
    );
    let out = state.paste_plain("no\nno");
    assert_eq!(read_cell(&mut state, 0, 0), "no");
    assert_eq!(read_cell(&mut state, 1, 0), "no");
    assert_eq!(notices(&out), [(ValidationTone::Warning, "x".to_owned())]);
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
            let out = state.enter_text(
                Pos::<Row>::new(row),
                Pos::<Col>::new(col),
                (*text).to_owned(),
            );
            assert!(validation_message(&out).is_none(), "{text} passes");
        }
        for text in bad.iter() {
            let out =
                state.enter_text(Pos::<Row>::new(5), Pos::<Col>::new(col), (*text).to_owned());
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
    let out = reloaded.enter_text(Pos::<Row>::new(99_999), Pos::<Col>::new(2), "c".to_owned());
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

/// A kind this build does not store is refused.
#[test]
fn an_unstored_kind_is_refused() {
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
}

/// A red fill on a bold face, the style a test rule applies.
const ALERT: crate::message::CondStyle = crate::message::CondStyle {
    fg: None,
    bg: Some(ambre_core::Rgb::from_bits(0xff_00_00)),
    bold: ambre_core::Weight::Bold,
};

/// Add a conditional format over rows `first..=last` of column `col`.
fn format_rule(
    state: &mut TrameState,
    col: u32,
    (first, last): (u32, u32),
    rule: crate::message::CondFormatKind,
    style: crate::message::CondStyle,
) -> TrameOutcome {
    state.handle_command(TrameCommand::AddCondFormat {
        sheet_id: default_sheet(),
        range: CellRect::spanning(
            CellPos::new(Pos::<Row>::new(first), Pos::<Col>::new(col)),
            CellPos::new(Pos::<Row>::new(last), Pos::<Col>::new(col)),
        ),
        rule,
        style,
    })
}

/// The fill each cell of rows `0..rows` of column `col` is drawn with.
fn fills(state: &TrameState, col: u32, rows: u32) -> Vec<Option<ambre_core::Rgb>> {
    state
        .pack_cells(CellRect::spanning(
            CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(col)),
            CellPos::new(Pos::<Row>::new(rows - 1), Pos::<Col>::new(col)),
        ))
        .into_iter()
        .map(|cell| cell.bg)
        .collect()
}

const RED: Option<ambre_core::Rgb> = Some(ambre_core::Rgb::from_bits(0xff_00_00));

/// A matching rule draws its fill and its weight over the cell. It stores
/// nothing in the cell's style: the override lives at display time alone
/// (`TRAME-FEAT-018`, `TRAME-FEAT-028`).
#[test]
fn a_matching_rule_overrides_the_drawn_style_and_stores_none() {
    use crate::message::CondFormatKind;
    let mut state = TrameState::new();
    for (row, text) in [(0, "10"), (1, "3"), (2, "word"), (3, "5")] {
        set(&mut state, row, 0, text);
    }
    let out = format_rule(
        &mut state,
        0,
        (0, 9),
        CondFormatKind::GreaterThan("5".to_owned()),
        ALERT,
    );
    assert!(out.update.is_some(), "the rule is a delta");
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, TrameEvent::CondFormatsUpdated { .. }))
    );
    assert_eq!(fills(&state, 0, 5), vec![RED, None, None, None, None]);
    let drawn = state.pack_cells(CellRect::spanning(CellPos::ORIGIN, CellPos::ORIGIN));
    assert_eq!(drawn[0].bold, ambre_core::Weight::Bold);
    assert!(state.styles.is_empty(), "no stored style");
    let styles = state
        .doc
        .get_map(
            crate::logic::SheetContainer::of(crate::logic::SheetRoot::CellStyle, &default_sheet())
                .as_str(),
        )
        .len();
    assert_eq!(styles, 0, "no style register");
    // A value that stops matching is drawn plain again.
    set(&mut state, 0, 0, "1");
    assert_eq!(fills(&state, 0, 1), vec![None]);
}

/// Each kind tests what it names: the comparisons, the text searches and
/// the emptiness tests.
#[test]
fn each_rule_kind_matches_what_it_names() {
    use crate::message::CondFormatKind;
    let cases: Vec<(CondFormatKind, [bool; 4])> = vec![
        (
            CondFormatKind::LessThan("5".into()),
            [false, true, false, false],
        ),
        (
            CondFormatKind::Between {
                low: "10".into(),
                high: "3".into(),
            },
            [true, true, false, false],
        ),
        (
            CondFormatKind::Equal("APPLE".into()),
            [false, false, true, false],
        ),
        (
            CondFormatKind::Contains("pl".into()),
            [false, false, true, false],
        ),
        (
            CondFormatKind::StartsWith("ap".into()),
            [false, false, true, false],
        ),
        (CondFormatKind::IsEmpty, [false, false, false, true]),
        (CondFormatKind::IsNotEmpty, [true, true, true, false]),
    ];
    for (rule, expected) in cases {
        let mut state = TrameState::new();
        for (row, text) in [(0, "10"), (1, "3"), (2, "apple")] {
            set(&mut state, row, 0, text);
        }
        format_rule(&mut state, 0, (0, 3), rule.clone(), ALERT);
        let drawn: Vec<bool> = fills(&state, 0, 4).iter().map(Option::is_some).collect();
        assert_eq!(drawn, expected, "{rule:?}");
    }
    let mut state = TrameState::new();
    set(&mut state, 0, 0, "=1/0");
    format_rule(&mut state, 0, (0, 1), CondFormatKind::IsError, ALERT);
    assert_eq!(fills(&state, 0, 2), vec![RED, None]);
}

/// A formula rule reads from the cell it tests: `A1` written for the rule's
/// top-left cell reads column A of each row. It still does after a row is
/// inserted above, and a write to A repaints the cells it colours
/// (`TRAME-FEAT-019`).
#[test]
fn a_formula_rule_reads_from_the_cell_tested() {
    use crate::logic::formula::text::{CellText, SourceForm};
    use crate::message::CondFormatKind;
    let mut state = TrameState::new();
    for (row, text) in [(0, "10"), (1, "1"), (2, "7")] {
        set(&mut state, row, 0, text);
    }
    format_rule(
        &mut state,
        1,
        (0, 2),
        CondFormatKind::Formula(CellText::<SourceForm>::new("=A1>5".to_owned())),
        ALERT,
    );
    assert_eq!(fills(&state, 1, 3), vec![RED, None, RED]);
    state.insert_line(Pos::<Row>::new(0));
    assert_eq!(fills(&state, 1, 4), vec![None, RED, None, RED]);
    let out = state.enter_text(Pos::<Row>::new(2), Pos::<Col>::new(0), "9".to_owned());
    let repainted = out.display.iter().find_map(|e| match e {
        TrameEvent::CellsChanged { range, .. } => Some(*range),
        _ => None,
    });
    let b4 = CellPos::new(Pos::<Row>::new(3), Pos::<Col>::new(1));
    assert!(repainted.is_some_and(|r| r.contains(b4)), "{repainted:?}");
    assert_eq!(fills(&state, 1, 4), vec![None, RED, RED, RED]);
}

/// `TRAME-FEAT-018`: of two rules that match one cell, the first
/// in order draws it. An update keeps the place of its rule, a move changes
/// it, and a removal drops the rule.
#[test]
fn the_first_rule_in_priority_draws_the_cell() {
    use crate::message::{CondFormatKind, CondStyle, RuleSide};
    let blue = CondStyle {
        fg: None,
        bg: Some(ambre_core::Rgb::from_bits(0x00_00_ff)),
        bold: ambre_core::Weight::Regular,
    };
    let mut state = TrameState::new();
    set(&mut state, 0, 0, "10");
    let five = || CondFormatKind::GreaterThan("5".into());
    format_rule(&mut state, 0, (0, 0), five(), blue);
    format_rule(&mut state, 0, (0, 0), CondFormatKind::IsNotEmpty, blue);
    let [blue_id, red_id] = [0, 1].map(|at| state.cond_formats()[at].id.clone());
    state.handle_command(TrameCommand::UpdateCondFormat {
        sheet_id: default_sheet(),
        id: red_id.clone(),
        range: CellRect::spanning(CellPos::ORIGIN, CellPos::ORIGIN),
        rule: five(),
        style: ALERT,
    });
    assert_eq!(fills(&state, 0, 1), vec![blue.bg]);
    state.handle_command(TrameCommand::MoveCondFormat {
        sheet_id: default_sheet(),
        id: blue_id,
        side: RuleSide::After,
        other: red_id,
    });
    assert_eq!(fills(&state, 0, 1), vec![RED]);
    state.handle_command(TrameCommand::Undo);
    assert_eq!(fills(&state, 0, 1), vec![blue.bg]);
    let blue_id = state.cond_formats()[0].id.clone();
    state.handle_command(TrameCommand::RemoveCondFormat {
        sheet_id: default_sheet(),
        id: blue_id,
    });
    assert_eq!(fills(&state, 0, 1), vec![RED]);
    assert_eq!(state.cond_formats().len(), 1);
    // An undo of the removal restores the rule, and the window re-fetches.
    let out = state.handle_command(TrameCommand::Undo);
    assert_eq!(state.cond_formats().len(), 2);
    assert!(
        out.display.iter().any(|e| matches!(
            e,
            TrameEvent::DataReset | TrameEvent::CondFormatsUpdated { .. }
        )),
        "{:?}",
        out.display
    );
}

/// A rule whose formula names a sheet no tab carries is refused, and none is
/// added (`TRAME-358`).
#[test]
fn a_rule_over_an_unknown_sheet_is_refused() {
    use crate::message::CondFormatKind;
    let mut state = TrameState::new();
    set(&mut state, 0, 0, "10");
    let out = format_rule(
        &mut state,
        0,
        (0, 0),
        CondFormatKind::GreaterThan("=Nowhere!A1".to_owned()),
        ALERT,
    );
    assert!(out.update.is_none(), "no delta");
    assert!(out.display.iter().any(|event| matches!(
        event,
        TrameEvent::Error {
            refusal: crate::message::TrameRefusal::RuleNotSupported
        }
    )));
    assert_eq!(fills(&state, 0, 1), vec![None]);
}

/// A rule a peer adds draws here too, one that reads its whole range among
/// them (`TRAME-428`).
#[test]
fn a_rule_reaches_a_peer() {
    use crate::message::CondFormatKind;
    let mut base = TrameState::new();
    set(&mut base, 0, 0, "10");
    for (rule, drawn) in [
        (CondFormatKind::IsNotEmpty, RED),
        (
            CondFormatKind::ColorScale2 {
                min_color: ambre_core::Rgb::from_bits(1),
                max_color: ambre_core::Rgb::from_bits(2),
            },
            Some(ambre_core::Rgb::from_bits(1)),
        ),
    ] {
        let (mut a, mut b) = two_peers(&base);
        let out = format_rule(&mut b, 0, (0, 0), rule, ALERT);
        a.apply_remote(&out.update.expect("a delta"));
        assert_eq!(fills(&a, 0, 1), vec![drawn]);
    }
}
