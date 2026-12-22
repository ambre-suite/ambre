// ambre-trame/src/logic/tests/group23.rs
// TrameState unit tests (group 23).
//
// The validation form of the panel, read on the Logic thread in the
// reader's forms (`TRAME-FEAT-124`).

use super::*;
use crate::message::{
    RangeBounds, RuleKind, TrameRefusal, ValidationEntry, ValidationForm, ValidationKind,
    ValidationOnInvalid,
};
use ambre_bus::CellRect;
use ambre_client_core::{DocumentLocale, NumberConvention, ReaderLocale};

fn at(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col))
}

fn select(state: &mut TrameState, from: CellPos, to: CellPos) {
    state.handle_command(TrameCommand::SetActiveCell {
        row: from.row,
        col: from.col,
        corner_row: to.row,
        corner_col: to.col,
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
}

fn form(kind: RuleKind, first: &str, second: &str) -> TrameCommand {
    TrameCommand::WriteValidation {
        form: ValidationForm {
            kind,
            first: first.to_owned(),
            second: second.to_owned(),
            on_invalid: ValidationOnInvalid::Warn,
            message: "Pick one".to_owned(),
        },
    }
}

/// The validation the answer of `out` lists, if any.
fn written(out: &TrameOutcome) -> Option<ValidationEntry> {
    out.display.iter().rev().find_map(|e| match e {
        TrameEvent::DataRules { validation, .. } => validation.clone(),
        _ => None,
    })
}

fn refused(out: &TrameOutcome) -> bool {
    out.update.is_none()
        && out.display.iter().any(|e| {
            matches!(
                e,
                TrameEvent::Error {
                    refusal: TrameRefusal::RuleUnreadable
                }
            )
        })
}

/// `TRAME-FEAT-124`: a list and a number range typed in the form become the
/// rule of the selection, one write each, and admit their ends.
#[test]
fn the_form_sets_the_rule_of_the_selection() {
    let mut state = TrameState::new();
    select(&mut state, at(1, 1), at(3, 2));
    let out = state.handle_command(form(RuleKind::List, " Paid, Due ;Late ,", ""));
    assert!(out.update.is_some(), "a document write");
    let rule = written(&out).expect("the panel lists the rule");
    assert_eq!(rule.range, CellRect::spanning(at(1, 1), at(3, 2)));
    assert!(matches!(&rule.kind, ValidationKind::List(v) if v == &["Paid", "Due", "Late"]));
    assert_eq!(rule.on_invalid, ValidationOnInvalid::Warn);

    let out = state.handle_command(form(RuleKind::Whole, "1", "12"));
    let rule = written(&out).expect("the rule is replaced");
    match rule.kind {
        ValidationKind::NumberInteger { limits, bounds } => {
            assert_eq!((limits.min().get(), limits.max().get()), (1.0, 12.0));
            assert_eq!(bounds, RangeBounds::Inclusive);
        }
        other => panic!("a whole number range, got {other:?}"),
    }
}

/// `TRAME-FEAT-124`: the form reads a number and a date as cell entry does
/// for this reader, and an ISO date for every reader.
#[test]
fn the_form_reads_the_forms_of_the_reader() {
    let mut state = TrameState::new();
    let fr = DocumentLocale::parse("fr").unwrap();
    state.handle_command(TrameCommand::SetDocumentLocale { locale: fr.clone() });
    state.handle_command(TrameCommand::SetReaderLocale {
        reader: ReaderLocale {
            own: fr,
            convention: NumberConvention::AllMine,
        },
    });
    select(&mut state, at(0, 0), at(0, 0));
    let out = state.handle_command(form(RuleKind::Number, "0,5", "1 000,25"));
    match written(&out).map(|r| r.kind) {
        Some(ValidationKind::NumberRange { limits, .. }) => {
            assert_eq!((limits.min().get(), limits.max().get()), (0.5, 1000.25));
        }
        other => panic!("a number range, got {other:?}"),
    }
    let out = state.handle_command(form(RuleKind::Date, "31/12/2026", "2027-01-31"));
    match written(&out).map(|r| r.kind) {
        Some(ValidationKind::DateRange { min, max }) => {
            let (min, max) = (min.unwrap().day().get(), max.unwrap().day().get());
            assert_eq!(max - min, 31, "the 31st of December to the 31st of January");
        }
        other => panic!("a date range, got {other:?}"),
    }
}

/// `TRAME-FEAT-124`: a source range names its sheet in quotes, as a
/// formula does, or the active sheet when bare.
#[test]
fn the_form_reads_a_source_range() {
    let mut state = TrameState::new();
    state.handle_command(TrameCommand::CreateSheet {
        name: crate::logic::test_support::sheet("My lists"),
    });
    let lists = second_sheet_id(&state);
    let out = state.handle_command(form(RuleKind::ListRange, "'My lists'!A1:A3", ""));
    match written(&out).map(|r| r.kind) {
        Some(ValidationKind::ListRange { sheet, range }) => {
            assert_eq!(sheet, lists);
            assert_eq!(range, CellRect::spanning(at(0, 0), at(2, 0)));
        }
        other => panic!("a list from a range, got {other:?}"),
    }
    let out = state.handle_command(form(RuleKind::ListRange, "C2", ""));
    assert!(matches!(
        written(&out).map(|r| r.kind),
        Some(ValidationKind::ListRange { sheet, .. }) if sheet == state.active_sheet
    ));
}

/// `TRAME-FEAT-124`: a field that reads as nothing of its kind writes
/// nothing and says why. A blank bound of a length is open; a number range
/// keeps both.
#[test]
fn an_unreadable_field_writes_nothing() {
    let mut state = TrameState::new();
    for (kind, first, second) in [
        (RuleKind::List, " , ;", ""),
        (RuleKind::Number, "1", ""),
        (RuleKind::Number, "ten", "20"),
        (RuleKind::Number, "20", "10"),
        (RuleKind::TextLength, "", ""),
        (RuleKind::TextLength, "8", "2"),
        (RuleKind::Date, "31/02/2027", ""),
        (RuleKind::ListRange, "SUM(A1)", ""),
        (RuleKind::ListRange, "'Nowhere'!A1", ""),
    ] {
        let out = state.handle_command(form(kind, first, second));
        assert!(refused(&out), "{kind:?} {first:?} {second:?} is refused");
    }
    let out = state.handle_command(form(RuleKind::TextLength, "", "40"));
    assert!(matches!(
        written(&out).map(|r| r.kind),
        Some(ValidationKind::TextLength {
            min: None,
            max: Some(_)
        })
    ));
    assert!(
        TrameCommand::WriteValidation {
            form: ValidationForm {
                kind: RuleKind::List,
                first: String::new(),
                second: String::new(),
                on_invalid: ValidationOnInvalid::Reject,
                message: String::new(),
            }
        }
        .is_mutating()
    );
}

/// `TRAME-378`: adding a validation or a conditional format is one undo
/// item, and its redo brings the rule back, as in Excel and Google Sheets.
#[test]
fn a_rule_change_is_one_undo_item() {
    let mut state = TrameState::new();
    select(&mut state, at(1, 1), at(2, 1));
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        text: "before".to_owned(),
    });
    state.handle_command(form(RuleKind::List, "Paid, Due", ""));
    let undone = state.handle_command(TrameCommand::Undo);
    assert!(undone.update.is_some());
    let rules = state.handle_command(TrameCommand::RequestDataRules {
        scope: crate::message::RuleScope::Selection,
    });
    assert!(written(&rules).is_none(), "the undo removes the rule alone");
    assert_eq!(
        read_col(&mut state, 0, 0, 1)[0],
        "before",
        "the edit before stays"
    );
    state.handle_command(TrameCommand::Redo);
    let rules = state.handle_command(TrameCommand::RequestDataRules {
        scope: crate::message::RuleScope::Selection,
    });
    assert!(written(&rules).is_some(), "the redo brings it back");

    let sheet_id = state.active_sheet.clone();
    state.handle_command(TrameCommand::AddCondFormat {
        sheet_id,
        range: CellRect::spanning(at(1, 1), at(2, 1)),
        rule: crate::message::CondFormatKind::IsEmpty,
        style: crate::ui::data_tools::STYLE_PRESETS[0].style,
        priority: ambre_core::Rank::new(0),
    });
    let count = |state: &mut TrameState| {
        let out = state.handle_command(TrameCommand::RequestDataRules {
            scope: crate::message::RuleScope::Sheet,
        });
        out.display.iter().rev().find_map(|e| match e {
            TrameEvent::DataRules { cond_formats, .. } => Some(cond_formats.len()),
            _ => None,
        })
    };
    assert_eq!(count(&mut state), Some(1));
    state.handle_command(TrameCommand::Undo);
    assert_eq!(count(&mut state), Some(0));
    let rules = state.handle_command(TrameCommand::RequestDataRules {
        scope: crate::message::RuleScope::Selection,
    });
    assert!(
        written(&rules).is_some(),
        "one undo item: the validation stays"
    );
}
