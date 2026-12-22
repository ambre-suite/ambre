// ambre-trame/src/logic/tests/group19.rs
// TrameState unit tests (group 19): the validation gate on every local write
// path. Then the rules that read a date or the values of a range.

use super::*;
use crate::message::{FillMode, ValidationKind, ValidationOnInvalid};
use ambre_bus::CellRect;
use ambre_core::index::Len;
use ambre_core::{Instant, SheetDateTime};

fn set(state: &mut TrameState, row: u32, col: u32, text: &str) -> TrameOutcome {
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(row),
        col: Pos::<Col>::new(col),
        text: text.to_owned(),
    })
}

fn at(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col))
}

/// Attach `kind` to rows `r1..=r2` of column `col` of the active sheet.
fn validate(
    state: &mut TrameState,
    (col, r1, r2): (u32, u32, u32),
    kind: ValidationKind,
    on_invalid: ValidationOnInvalid,
) -> TrameOutcome {
    state.handle_command(TrameCommand::AddValidation {
        sheet_id: state.active_sheet.clone(),
        range: CellRect::spanning(at(r1, col), at(r2, col)),
        kind,
        on_invalid,
        message: String::new(),
    })
}

/// The validation errors and warnings of `out`, in order: `true` for an error.
fn verdicts(out: &TrameOutcome) -> Vec<bool> {
    out.display
        .iter()
        .filter_map(|e| match e {
            TrameEvent::ValidationError { .. } => Some(true),
            TrameEvent::ValidationWarning { .. } => Some(false),
            _ => None,
        })
        .collect()
}

fn refused(out: &TrameOutcome) -> bool {
    out.display.iter().any(|e| {
        matches!(
            e,
            TrameEvent::Error {
                refusal: crate::message::TrameRefusal::RuleNotSupported
            }
        )
    })
}

fn short_word() -> ValidationKind {
    ValidationKind::TextLength {
        min: None,
        max: Some(Len::<ambre_core::Char>::of(3)),
    }
}

fn fill(state: &mut TrameState, src: (u32, u32), dest: (u32, u32)) -> TrameOutcome {
    state.handle_command(TrameCommand::FillRange {
        sheet_id: state.active_sheet.clone(),
        src: CellRect::spanning(at(src.0, 0), at(src.1, 0)),
        dest: CellRect::spanning(at(dest.0, 0), at(dest.1, 0)),
        mode: FillMode::Copy,
    })
}

/// A paste, a fill and a replace-all leave each cell a `Reject` rule refuses
/// as it was and write the rest, with one error. Over a `Warn` rule the
/// paste lands whole, with one warning (`TRAME-FEAT-105`, `TRAME-FEAT-106`).
#[test]
fn a_paste_a_fill_and_a_replace_pass_the_gate() {
    let mut state = TrameState::new();
    // Column A: words of at most three characters, rows 1 to 3.
    validate(
        &mut state,
        (0, 0, 2),
        short_word(),
        ValidationOnInvalid::Reject,
    );
    set(&mut state, 0, 0, "old");

    // A paste of three rows: the long word is refused, the others land.
    let out = state.handle_command(TrameCommand::PasteText {
        text: "toolong\nok\nyes".to_owned(),
    });
    assert_eq!(verdicts(&out), vec![true], "one error for the paste");
    assert!(out.update.is_some(), "the cells that pass are written");
    assert_eq!(
        read_cell(&mut state, 0, 0),
        "old",
        "the refused cell keeps its value"
    );
    assert_eq!(read_cell(&mut state, 1, 0), "ok");
    assert_eq!(read_cell(&mut state, 2, 0), "yes");
    state.handle_command(TrameCommand::Undo);
    assert_eq!(
        read_cell(&mut state, 1, 0),
        "",
        "the paste is one undo item"
    );

    // A fill copies a long word from row 4, outside the rule, into it.
    set(&mut state, 3, 0, "abcd");
    let out = fill(&mut state, (3, 3), (0, 4));
    assert_eq!(verdicts(&out), vec![true]);
    assert_eq!(read_cell(&mut state, 0, 0), "old");
    assert_eq!(
        read_cell(&mut state, 4, 0),
        "abcd",
        "below the rule, the fill lands"
    );

    // A replace-all that lengthens a word under the rule skips that cell.
    set(&mut state, 5, 0, "old");
    let out = state.handle_command(TrameCommand::ReplaceAll {
        query: find_query("old".to_owned(), crate::FindOptions::default()),
        replacement: "older".to_owned(),
    });
    assert_eq!(replaced_count(&out), 1, "only the cell outside the rule");
    assert_eq!(verdicts(&out), vec![true]);
    assert_eq!(read_cell(&mut state, 0, 0), "old");
    assert_eq!(read_cell(&mut state, 5, 0), "older");

    // Over a `Warn` rule, the paste lands whole and warns once.
    validate(
        &mut state,
        (1, 0, 2),
        short_word(),
        ValidationOnInvalid::Warn,
    );
    state.handle_command(TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(1),
        corner_row: Pos::<Row>::new(0),
        corner_col: Pos::<Col>::new(1),
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
    let out = state.handle_command(TrameCommand::PasteText {
        text: "toolong\nlonger".to_owned(),
    });
    assert_eq!(verdicts(&out), vec![false], "one warning for two cells");
    assert_eq!(read_cell(&mut state, 0, 1), "toolong");
    assert_eq!(read_cell(&mut state, 1, 1), "longer");
}

/// A date rule admits the serials between its bounds, a typed date
/// included, and refuses a text (`TRAME-FEAT-107`).
#[test]
fn a_date_rule_admits_the_dates_between_its_bounds() {
    let mut state = TrameState::new();
    // A reader who types dates day first.
    state.handle_command(TrameCommand::SetReaderLocale {
        reader: ambre_client_core::ReaderLocale {
            own: ambre_client_core::DocumentLocale::parse("fr").expect("a locale"),
            convention: ambre_client_core::NumberConvention::TypeMine,
        },
    });
    let day = |n: f64| Some(Instant::<SheetDateTime>::new(n));
    // 2026-01-01 is serial 46023, 2026-01-31 is 46053.
    validate(
        &mut state,
        (0, 0, 9),
        ValidationKind::DateRange {
            min: day(46_023.0),
            max: day(46_053.0),
        },
        ValidationOnInvalid::Reject,
    );
    validate(
        &mut state,
        (1, 0, 9),
        ValidationKind::DateRange {
            min: day(46_023.0),
            max: None,
        },
        ValidationOnInvalid::Reject,
    );
    let admitted = |state: &mut TrameState, col: u32, text: &str| {
        verdicts(&set(state, 0, col, text)).is_empty()
    };
    assert!(
        admitted(&mut state, 0, "15/01/2026"),
        "a typed date in range"
    );
    assert!(
        admitted(&mut state, 0, "46023"),
        "the first day, its end admitted"
    );
    assert!(admitted(&mut state, 0, "46053"), "the last day");
    assert!(!admitted(&mut state, 0, "46022"));
    assert!(!admitted(&mut state, 0, "01/02/2026"));
    assert!(!admitted(&mut state, 0, "soon"));
    assert!(admitted(&mut state, 1, "31/12/2099"), "an open end");
    let out = set(&mut state, 0, 0, "01/01/2027");
    assert!(out.display.iter().any(|e| matches!(
        e,
        TrameEvent::ValidationError { message, .. }
            if message == "2026-01-01 <= x <= 2026-01-31"
    )));
}

/// A list from a range admits what the range shows, a formula result
/// included, with the case folded (`TRAME-FEAT-108`).
#[test]
fn a_list_from_a_range_admits_what_the_range_shows() {
    let mut state = TrameState::new();
    set(&mut state, 0, 3, "Red");
    set(&mut state, 1, 3, "7");
    set(&mut state, 2, 3, "=\"Bl\"&\"ue\"");
    let sheet = state.active_sheet.clone();
    let out = validate(
        &mut state,
        (0, 0, 9),
        ValidationKind::ListRange {
            sheet,
            range: CellRect::spanning(at(0, 3), at(3, 3)),
        },
        ValidationOnInvalid::Reject,
    );
    assert!(out.update.is_some(), "the rule is stored");
    let admitted =
        |state: &mut TrameState, text: &str| verdicts(&set(state, 0, 0, text)).is_empty();
    assert!(admitted(&mut state, "red"), "a text, its case folded");
    assert!(admitted(&mut state, "7"), "a number");
    assert!(admitted(&mut state, "blue"), "a formula result");
    assert!(!admitted(&mut state, "green"));
    assert!(!admitted(&mut state, "8"));
}

/// A list range follows a row inserted inside it, and the rename of the
/// sheet it reads (`TRAME-FEAT-109`).
#[test]
fn a_list_range_follows_its_lines_and_its_sheet() {
    let mut state = TrameState::new();
    state.handle_command(TrameCommand::CreateSheet {
        name: crate::logic::test_support::sheet("Lists"),
    });
    let lists = second_sheet_id(&state);
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: lists.clone(),
    });
    set(&mut state, 0, 0, "a");
    set(&mut state, 1, 0, "b");
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: default_sheet(),
    });
    validate(
        &mut state,
        (0, 0, 9),
        ValidationKind::ListRange {
            sheet: lists.clone(),
            range: CellRect::spanning(at(0, 0), at(1, 0)),
        },
        ValidationOnInvalid::Reject,
    );

    // A row inserted between the two values on the list sheet: the range
    // grows to three rows, and a value typed there joins the list.
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: lists.clone(),
    });
    state.handle_command(TrameCommand::InsertRow {
        at: Pos::<Row>::new(1),
    });
    set(&mut state, 1, 0, "c");
    state.handle_command(TrameCommand::RenameSheet {
        sheet_id: lists.clone(),
        name: crate::logic::test_support::sheet("Choices"),
    });
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: default_sheet(),
    });
    let rules = state.validations();
    let [rule] = rules.as_slice() else {
        panic!("one rule, got {}", rules.len());
    };
    assert!(matches!(
        &rule.kind,
        ValidationKind::ListRange { sheet, range }
            if *sheet == lists && *range == CellRect::spanning(at(0, 0), at(2, 0))
    ));
    for word in ["a", "b", "c"] {
        assert!(verdicts(&set(&mut state, 0, 0, word)).is_empty(), "{word}");
    }
    assert!(!verdicts(&set(&mut state, 0, 0, "d")).is_empty());
}

/// A list range past its bound, or on a sheet no tab carries, is refused
/// and stores nothing (`TRAME-FEAT-110`).
#[test]
fn a_list_range_too_large_or_off_the_workbook_is_refused() {
    let mut state = TrameState::new();
    let sheet = state.active_sheet.clone();
    let whole_column = CellRect::spanning(at(0, 3), at(crate::TOTAL_ROWS.get() - 1, 3));
    for (sheet, range) in [
        (sheet, whole_column),
        (
            Id::<Sheet>::from_text("gone".to_owned()),
            CellRect::spanning(at(0, 3), at(1, 3)),
        ),
    ] {
        let out = validate(
            &mut state,
            (0, 0, 0),
            ValidationKind::ListRange { sheet, range },
            ValidationOnInvalid::Reject,
        );
        assert!(refused(&out));
        assert!(out.update.is_none());
    }
    assert!(state.validations().is_empty());
}
