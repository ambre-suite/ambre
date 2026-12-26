use super::*;
use crate::logic::test_support::{at, rect, sheet};
use crate::message::{
    CondFormatKind, CondStyle, TrameCommand, ValidationKind, ValidationOnInvalid, Weight,
};
use ambre_core::Rank;

fn select(state: &mut TrameState, range: CellRect) {
    state.handle_command(TrameCommand::SetActiveCell {
        row: range.top_left.row,
        col: range.top_left.col,
        corner_row: range.bottom_right.row,
        corner_col: range.bottom_right.col,
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
}

/// A sheet of six rows by six columns, each cell its own number.
fn grid(peer: u64) -> TrameState {
    let mut state = TrameState::with_peer(ambre_core::PeerId::new(peer));
    for row in 0..6 {
        for col in 0..6 {
            state.enter_text(
                Pos::new(row),
                Pos::new(col),
                (10 * row + col + 1).to_string(),
            );
        }
    }
    state
}

fn list(state: &mut TrameState, range: CellRect, kind: ValidationKind) {
    state.validate(range, kind, ValidationOnInvalid::Reject, String::new());
}

fn format(state: &mut TrameState, range: CellRect, rule: CondFormatKind) {
    let sheet_id = state.active_sheet.clone();
    state.handle_command(TrameCommand::AddCondFormat {
        sheet_id,
        range,
        rule,
        style: CondStyle {
            fg: None,
            bg: None,
            bold: Weight::Bold,
        },
        priority: Rank::new(0),
    });
}

/// The ranges of the validations, then those of the conditional formats.
fn ranges(state: &TrameState) -> [Vec<CellRect>; 2] {
    [
        state.validations().iter().map(|v| v.rect).collect(),
        state.cond_formats().iter().map(|f| f.rect).collect(),
    ]
}

/// `rect` with its rows and its columns exchanged.
fn turned(of: CellRect) -> CellRect {
    let turn = |at: CellPos| CellPos::new(Pos::new(at.col.get()), Pos::new(at.row.get()));
    CellRect::spanning(turn(of.top_left), turn(of.bottom_right))
}

/// `TRAME-407`: a validation and a conditional format follow their cells
/// through each edit of a row and of a column, on both peers, and the undo
/// puts them back. One with no line left goes.
#[test]
fn a_rule_follows_its_cells() {
    use TrameCommand as C;
    let above = rect(0, 0, 0, 0);
    let held = rect(1, 1, 3, 1);
    for (what, selection, row, col, after) in [
        (
            "inserted above",
            above,
            C::InsertRowAbove,
            C::InsertColLeft,
            Some(rect(2, 1, 4, 1)),
        ),
        (
            "inserted before the first",
            rect(1, 0, 1, 0),
            C::InsertRowAbove,
            C::InsertColLeft,
            Some(rect(2, 1, 4, 1)),
        ),
        (
            "inserted inside",
            rect(2, 0, 2, 0),
            C::InsertRowAbove,
            C::InsertColLeft,
            Some(rect(1, 1, 4, 1)),
        ),
        (
            "inserted after the last",
            rect(4, 0, 4, 0),
            C::InsertRowAbove,
            C::InsertColLeft,
            Some(held),
        ),
        (
            "the first deleted",
            rect(1, 0, 1, 0),
            C::DeleteSelectedRows,
            C::DeleteSelectedCols,
            Some(rect(1, 1, 2, 1)),
        ),
        (
            "the last deleted",
            rect(3, 0, 4, 0),
            C::DeleteSelectedRows,
            C::DeleteSelectedCols,
            Some(rect(1, 1, 2, 1)),
        ),
        (
            "every one deleted",
            rect(1, 0, 3, 0),
            C::DeleteSelectedRows,
            C::DeleteSelectedCols,
            None,
        ),
        (
            "one moved past it",
            above,
            C::MoveRow {
                from: Pos::new(5),
                to: Pos::new(0),
            },
            C::MoveColumn {
                from: Pos::new(5),
                to: Pos::new(0),
            },
            Some(rect(2, 1, 4, 1)),
        ),
    ] {
        for (axis, command, turn) in [
            (
                "row",
                row,
                std::convert::identity as fn(CellRect) -> CellRect,
            ),
            ("column", col, turned as fn(CellRect) -> CellRect),
        ] {
            let mut ana = grid(1);
            list(
                &mut ana,
                turn(held),
                ValidationKind::List(vec!["a".to_owned()]),
            );
            format(&mut ana, turn(held), CondFormatKind::IsEmpty);
            select(&mut ana, turn(selection));
            let mut bob = TrameState::with_peer(ambre_core::PeerId::new(2));
            bob.apply_remote_snapshot(&ana.export_snapshot());
            let outcome = ana.handle_command(command);
            let after = Vec::from_iter(after.map(turn));
            assert_eq!(
                ranges(&ana),
                [after.clone(), after.clone()],
                "{axis} {what}"
            );
            bob.apply_remote(&outcome.update.expect("a delta"));
            assert_eq!(
                ranges(&bob),
                [after.clone(), after],
                "{axis} {what}, to a peer"
            );
            ana.handle_command(TrameCommand::Undo);
            let back = vec![turn(held)];
            assert_eq!(ranges(&ana), [back.clone(), back], "{axis} {what}, undone");
        }
    }
}

/// `TRAME-407`: a sort leaves a rule on its rectangle, and its formula on the
/// cells it reads from there.
#[test]
fn a_rule_keeps_its_rectangle_through_a_sort() {
    let mut state = grid(1);
    list(
        &mut state,
        rect(1, 1, 3, 1),
        ValidationKind::List(vec!["a".to_owned()]),
    );
    format(
        &mut state,
        rect(1, 1, 3, 1),
        CondFormatKind::Formula(crate::logic::formula::text::CellText::new(
            "=A2>25".to_owned(),
        )),
    );
    select(&mut state, rect(0, 0, 5, 5));
    state.handle_command(TrameCommand::SortSelectionDesc);
    assert_eq!(
        ranges(&state),
        [vec![rect(1, 1, 3, 1)], vec![rect(1, 1, 3, 1)]]
    );
    assert_eq!(bold(&mut state), [(1, 1), (2, 1)], "A2 is 41, A3 31, A4 21");
}

/// The cells of the sheet a conditional format draws in bold.
fn bold(state: &mut TrameState) -> Vec<(u32, u32)> {
    state
        .pack_cells(rect(0, 0, 8, 8))
        .into_iter()
        .filter(|cell| cell.bold == Weight::Bold)
        .map(|cell| (cell.row.get(), cell.col.get()))
        .collect()
}

/// `TRAME-408`: the formula of a conditional format still reads each row from
/// that row once the first row of the rule goes, and its anchored range shrinks
/// with its rows.
#[test]
fn a_format_formula_survives_the_delete_of_its_first_row() {
    let mut state = grid(1);
    format(
        &mut state,
        rect(1, 1, 4, 1),
        CondFormatKind::Formula(crate::logic::formula::text::CellText::new(
            "=A2=MAX($A$2:$A$5)".to_owned(),
        )),
    );
    assert_eq!(bold(&mut state), [(4, 1)]);
    for (delete, last) in [(1, 3), (3, 2)] {
        select(&mut state, rect(delete, 0, delete, 0));
        state.handle_command(TrameCommand::DeleteSelectedRows);
        assert_eq!(bold(&mut state), [(last, 1)], "row {delete} deleted");
    }
    state.handle_command(TrameCommand::Undo);
    state.handle_command(TrameCommand::Undo);
    assert_eq!(bold(&mut state), [(4, 1)], "undone");
}

/// `TRAME-FEAT-085`: the source of a list rule on another sheet shrinks with
/// its rows, whichever end goes.
#[test]
fn a_list_source_shrinks_with_its_rows() {
    let mut state = grid(1);
    let source = state.active_sheet.clone();
    state.handle_command(TrameCommand::CreateSheet {
        name: sheet("Form"),
    });
    let form = state
        .all_sheet_ids()
        .into_iter()
        .find(|id| *id != source)
        .expect("a second sheet");
    let show = |state: &mut TrameState, id: &Id<Sheet>| {
        state.handle_command(TrameCommand::ActivateSheet {
            sheet_id: id.clone(),
        });
    };
    show(&mut state, &form);
    list(
        &mut state,
        rect(0, 0, 0, 0),
        ValidationKind::ListRange {
            sheet: source.clone(),
            range: rect(1, 0, 4, 0),
        },
    );
    for (delete, left) in [(1, rect(1, 0, 3, 0)), (3, rect(1, 0, 2, 0))] {
        show(&mut state, &source);
        select(&mut state, rect(delete, 0, delete, 0));
        state.handle_command(TrameCommand::DeleteSelectedRows);
        show(&mut state, &form);
        let rules = state.validations();
        assert!(
            matches!(
                rules.first().map(|rule| &rule.kind),
                Some(ValidationKind::ListRange { sheet, range }) if *sheet == source && *range == left
            ),
            "row {delete} deleted: {rules:?}"
        );
    }
}

/// `TRAME-407`: a rule over a whole column covers it whatever rows go.
#[test]
fn a_rule_over_a_whole_column_stays_whole() {
    let mut state = grid(1);
    let column = CellRect::spanning(at(0, 1), CellPos::new(crate::LAST_ROW, Pos::new(1)));
    list(
        &mut state,
        column,
        ValidationKind::List(vec!["a".to_owned()]),
    );
    format(&mut state, column, CondFormatKind::IsEmpty);
    for command in [
        TrameCommand::DeleteSelectedRows,
        TrameCommand::InsertRowAbove,
    ] {
        select(&mut state, rect(0, 0, 0, 0));
        state.handle_command(command);
        assert_eq!(ranges(&state), [vec![column], vec![column]]);
    }
}

/// `TRAME-410`: two peers who each delete one end of a rule at once keep it on
/// the rows left, and it follows the next edit from there.
#[test]
fn two_ends_deleted_at_once_leave_the_rows_between() {
    let mut ana = grid(1);
    let held = rect(1, 1, 3, 1);
    list(&mut ana, held, ValidationKind::List(vec!["a".to_owned()]));
    format(&mut ana, held, CondFormatKind::IsEmpty);
    let mut bob = TrameState::with_peer(ambre_core::PeerId::new(2));
    bob.apply_remote_snapshot(&ana.export_snapshot());
    let gone = |state: &mut TrameState, row| {
        select(state, rect(row, 0, row, 0));
        let outcome = state.handle_command(TrameCommand::DeleteSelectedRows);
        outcome.update.expect("a delta")
    };
    let (by_ana, by_bob) = (gone(&mut ana, 1), gone(&mut bob, 3));
    ana.apply_remote(&by_bob);
    bob.apply_remote(&by_ana);
    let left = vec![rect(1, 1, 1, 1)];
    assert_eq!(ranges(&ana), [left.clone(), left.clone()]);
    assert_eq!(ranges(&bob), [left.clone(), left]);
    for state in [&mut ana, &mut bob] {
        select(state, rect(0, 0, 0, 0));
        state.handle_command(TrameCommand::InsertRowAbove);
        let after = vec![rect(2, 1, 2, 1)];
        assert_eq!(ranges(state), [after.clone(), after]);
    }
}

/// `TRAME-411`: two users who each put a rule on one cell at once keep both,
/// and one delete takes both away, so no hidden rule comes back.
#[test]
fn a_delete_takes_every_validation_of_its_cells() {
    let mut ana = grid(1);
    let mut bob = TrameState::with_peer(ambre_core::PeerId::new(2));
    bob.apply_remote_snapshot(&ana.export_snapshot());
    let rule = || ValidationKind::List(vec!["a".to_owned()]);
    list(&mut ana, rect(1, 1, 3, 1), rule());
    list(&mut bob, rect(1, 1, 1, 1), rule());
    let (by_ana, by_bob) = (ana.export_snapshot(), bob.export_snapshot());
    ana.apply_remote_snapshot(&by_bob);
    bob.apply_remote_snapshot(&by_ana);
    assert_eq!(ana.validations().len(), 2);
    let shown = ana.validations().remove(0);
    ana.handle_command(TrameCommand::RemoveValidation {
        sheet_id: ana.active_sheet.clone(),
        range: shown.rect,
    });
    bob.apply_remote_snapshot(&ana.export_snapshot());
    assert!(ana.validations().is_empty() && bob.validations().is_empty());
}
