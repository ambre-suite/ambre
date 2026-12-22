// ambre-trame/src/logic/tests/group21.rs
// TrameState unit tests (group 21).
//
// What the panel lists of the data rules over the selection, and the values
// a list rule offers its cell.

use super::*;
use crate::message::{
    CondFormatEntry, CondFormatKind, CondStyle, RuleScope, ValidationEntry, ValidationKind,
    ValidationOnInvalid,
};
use ambre_bus::CellRect;
use ambre_core::Flag as _;
use ambre_core::Rank;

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

fn rect(r1: u32, c1: u32, r2: u32, c2: u32) -> CellRect {
    CellRect::spanning(at(r1, c1), at(r2, c2))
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

fn list_rule(state: &mut TrameState, range: CellRect, kind: ValidationKind) -> TrameOutcome {
    state.handle_command(TrameCommand::AddValidation {
        sheet_id: state.active_sheet.clone(),
        range,
        kind,
        on_invalid: ValidationOnInvalid::Reject,
        message: String::new(),
    })
}

fn greater(state: &mut TrameState, range: CellRect, value: &str) -> TrameOutcome {
    state.handle_command(TrameCommand::AddCondFormat {
        sheet_id: state.active_sheet.clone(),
        range,
        rule: CondFormatKind::GreaterThan(value.to_owned()),
        style: CondStyle {
            fg: None,
            bg: None,
            bold: crate::message::Weight::Bold,
        },
        priority: Rank::new(0),
    })
}

type Rules = (Option<ValidationEntry>, Vec<CondFormatEntry>, bool);

/// The last data rules `out` carries.
fn rules(out: &TrameOutcome) -> Option<Rules> {
    out.display.iter().rev().find_map(|e| match e {
        TrameEvent::DataRules {
            validation,
            cond_formats,
            list_arrow,
            ..
        } => Some((
            validation.clone(),
            cond_formats.clone(),
            list_arrow.as_bool(),
        )),
        _ => None,
    })
}

fn ask(state: &mut TrameState, scope: RuleScope) -> Rules {
    let out = state.handle_command(TrameCommand::RequestDataRules { scope });
    assert!(out.update.is_none(), "a query writes no delta");
    rules(&out).expect("the query answers")
}

/// The panel lists the validation whose range meets the selection, and the
/// conditional formats of the scope asked (`TRAME-FEAT-118`). The arrow
/// shows on a cell a list rule covers.
#[test]
fn the_rules_of_the_selection_and_of_the_sheet() {
    let mut state = TrameState::new();
    set(&mut state, 0, 0, "x");
    set(&mut state, 5, 5, "x");
    list_rule(
        &mut state,
        rect(1, 6, 5, 6),
        ValidationKind::List(vec!["Paid".to_owned(), "Due".to_owned()]),
    );
    greater(&mut state, rect(1, 2, 5, 4), "1000");
    greater(&mut state, rect(1, 5, 5, 5), "9");

    // A lone cell no rule covers.
    select(&mut state, at(1, 1), at(1, 1));
    let (validation, formats, arrow) = ask(&mut state, RuleScope::Selection);
    assert!(validation.is_none() && formats.is_empty() && !arrow);

    // A range over the first format alone.
    select(&mut state, at(1, 1), at(4, 3));
    let (_, formats, _) = ask(&mut state, RuleScope::Selection);
    assert_eq!(formats.len(), 1);
    assert_eq!(formats.first().map(|f| f.range), Some(rect(1, 2, 5, 4)));
    let (_, formats, _) = ask(&mut state, RuleScope::Sheet);
    assert_eq!(formats.len(), 2, "the sheet lists both");

    // A cell of the list: its rule, and its arrow.
    select(&mut state, at(2, 6), at(2, 6));
    let (validation, _, arrow) = ask(&mut state, RuleScope::Selection);
    assert_eq!(validation.map(|v| v.range), Some(rect(1, 6, 5, 6)));
    assert!(arrow);
}

/// A rule written here or by a peer sends the rules again, in the scope the
/// panel last asked (`TRAME-FEAT-117`).
#[test]
fn a_rule_change_sends_the_rules_again() {
    let mut base = TrameState::new();
    set(&mut base, 5, 5, "x");
    let snapshot = base.export_snapshot();
    let mut me = TrameState::with_peer(ambre_core::PeerId::new(11));
    me.import_snapshot(&snapshot).expect("the snapshot reads");
    let mut peer = TrameState::with_peer(ambre_core::PeerId::new(22));
    peer.import_snapshot(&snapshot).expect("the snapshot reads");
    ask(&mut me, RuleScope::Sheet);

    let out = greater(&mut me, rect(0, 0, 2, 0), "1");
    assert_eq!(rules(&out).map(|r| r.1.len()), Some(1));
    let out = list_rule(&mut me, rect(0, 1, 2, 1), ValidationKind::List(vec![]));
    assert!(rules(&out).is_some(), "a validation written answers too");

    let delta = greater(&mut peer, rect(4, 4, 5, 5), "2")
        .update
        .expect("the peer's rule");
    let events = me.apply_remote(&delta);
    let sent = events.iter().rev().find_map(|e| match e {
        TrameEvent::DataRules { cond_formats, .. } => Some(cond_formats.len()),
        _ => None,
    });
    assert_eq!(sent, Some(2), "the sheet scope was kept");
}

/// A list offers its values; a list from a range offers what the range
/// shows, in its order, blanks left out (`TRAME-FEAT-119`).
#[test]
fn a_list_cell_offers_its_values() {
    let mut state = TrameState::new();
    set(&mut state, 0, 3, "Paid");
    set(&mut state, 2, 3, "Late");
    set(&mut state, 5, 5, "x");
    list_rule(
        &mut state,
        rect(0, 0, 3, 0),
        ValidationKind::List(vec!["a".to_owned(), "b".to_owned()]),
    );
    let sheet = state.active_sheet.clone();
    list_rule(
        &mut state,
        rect(0, 1, 3, 1),
        ValidationKind::ListRange {
            sheet,
            range: rect(0, 3, 2, 3),
        },
    );
    let list = |state: &mut TrameState, cell: CellPos| -> Vec<String> {
        select(state, cell, cell);
        let out = state.handle_command(TrameCommand::RequestCellList);
        assert!(out.update.is_none());
        out.display
            .iter()
            .find_map(|e| match e {
                TrameEvent::CellList { values, .. } => Some(values.clone()),
                _ => None,
            })
            .expect("the query answers")
    };
    assert_eq!(list(&mut state, at(1, 0)), ["a", "b"]);
    assert_eq!(list(&mut state, at(1, 1)), ["Paid", "Late"]);
    assert!(list(&mut state, at(1, 2)).is_empty(), "no rule, no list");
}
