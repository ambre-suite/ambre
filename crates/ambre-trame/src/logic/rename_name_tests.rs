use super::*;
use crate::logic::test_support::name;
use crate::message::{CondFormatKind, TrameRefusal};
use ambre_core::Rank;
use ambre_core::index::Pos;

fn at(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::new(row), Pos::new(col))
}

/// A sheet whose A1:A3 hold 1, 2 and 3 under the name `TOTAL`.
fn with_total() -> TrameState {
    let mut state = TrameState::new();
    for row in 0..3 {
        state.enter_text(Pos::new(row), Pos::new(0), (row + 1).to_string());
    }
    state.handle_command(TrameCommand::DefineName {
        name: name("TOTAL"),
        reference: "A1:A3".to_owned(),
    });
    state
}

fn rename(state: &mut TrameState, from: &str, to: &str) -> TrameOutcome {
    state.handle_command(TrameCommand::RenameName {
        from: name(from),
        to: name(to),
    })
}

fn source(state: &TrameState, at: CellPos) -> String {
    state.cell_raw(at).as_str().to_owned()
}

fn shown(state: &mut TrameState, at: CellPos) -> String {
    let out = state.handle_command(TrameCommand::ScrollViewport {
        version: ambre_core::Seq::nth(1),
        row_start: at.row,
        row_end: at.row,
        col_start: at.col,
        col_end: at.col,
    });
    let Some(TrameEvent::ViewportData { cells, .. }) = out.display.first() else {
        panic!("a window, got {:?}", out.display);
    };
    cells.first().map(|c| c.text.clone()).unwrap_or_default()
}

fn refusal(out: &TrameOutcome) -> Option<&TrameRefusal> {
    out.display.iter().find_map(|event| match event {
        TrameEvent::Error { refusal } => Some(refusal),
        _ => None,
    })
}

/// `TRAME-398`: the formulas of every sheet read the new name, wherever they
/// use it. A longer name that starts the same and a text keep theirs.
#[test]
fn a_rename_rewrites_each_formula_that_uses_the_name() {
    let mut state = with_total();
    state.handle_command(TrameCommand::DefineName {
        name: name("TOTAL_2"),
        reference: "A1".to_owned(),
    });
    state.enter_text(
        Pos::new(0),
        Pos::new(2),
        "=SUM(TOTAL)+MAX(TOTAL)".to_owned(),
    );
    state.enter_text(Pos::new(1), Pos::new(2), "=TOTAL_2+1".to_owned());
    state.enter_text(Pos::new(2), Pos::new(2), "TOTAL".to_owned());
    state.enter_text(Pos::new(3), Pos::new(2), "=\"TOTAL\"".to_owned());
    let first = state.active_sheet.clone();
    state.handle_command(TrameCommand::CreateSheet {
        name: SheetName::new("Other").expect("a sheet name"),
    });
    let other = state
        .sheet_order_ids()
        .into_iter()
        .find(|id| *id != first)
        .expect("the second sheet");
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: other.clone(),
    });
    state.enter_text(Pos::new(0), Pos::new(0), "=-SUM(TOTAL)".to_owned());

    let out = rename(&mut state, "TOTAL", "Sales");
    assert!(out.update.is_some());
    assert_eq!(source(&state, at(0, 0)), "=-SUM(Sales)");
    assert_eq!(shown(&mut state, at(0, 0)), "-6");
    state.handle_command(TrameCommand::ActivateSheet { sheet_id: first });
    assert_eq!(source(&state, at(0, 2)), "=SUM(Sales)+MAX(Sales)");
    assert_eq!(shown(&mut state, at(0, 2)), "9");
    assert_eq!(source(&state, at(1, 2)), "=TOTAL_2+1");
    assert_eq!(source(&state, at(2, 2)), "TOTAL");
    assert_eq!(source(&state, at(3, 2)), "=\"TOTAL\"");
}

/// `TRAME-398`: one undo puts the name and its formulas back.
#[test]
fn one_undo_takes_a_rename_back() {
    let mut state = with_total();
    state.enter_text(Pos::new(0), Pos::new(2), "=SUM(TOTAL)".to_owned());
    state.enter_text(Pos::new(1), Pos::new(2), "=MAX(TOTAL)".to_owned());
    rename(&mut state, "TOTAL", "Sales");
    state.handle_command(TrameCommand::Undo);
    assert_eq!(source(&state, at(0, 2)), "=SUM(TOTAL)");
    assert_eq!(shown(&mut state, at(0, 2)), "6");
    assert_eq!(shown(&mut state, at(1, 2)), "3");
    state.handle_command(TrameCommand::Redo);
    assert_eq!(source(&state, at(1, 2)), "=MAX(Sales)");
    assert_eq!(shown(&mut state, at(1, 2)), "3");
}

/// `TRAME-398`: a formula on a removed line reads the new name once an undo
/// brings the line back.
#[test]
fn a_formula_on_a_removed_line_takes_the_new_name() {
    let mut state = with_total();
    state.enter_text(Pos::new(5), Pos::new(2), "=SUM(TOTAL)".to_owned());
    let key = state.index.key_at(at(5, 2)).expect("the key of the cell");
    state.delete_line(Pos::<Row>::new(5));
    rename(&mut state, "TOTAL", "Sales");
    let map = state.sheet_map(SheetRoot::Cells, &state.active_sheet);
    let text = super::cells::text_at(&map, &key);
    assert_eq!(text.as_deref(), Some("=SUM(Sales)"));
}

/// `TRAME-398`: the formula of a conditional format reads the new name.
#[test]
fn a_rename_rewrites_the_formula_of_a_conditional_format() {
    let mut state = with_total();
    let sheet_id = state.active_sheet.clone();
    state.handle_command(TrameCommand::AddCondFormat {
        sheet_id,
        range: CellRect::spanning(at(0, 0), at(2, 0)),
        rule: CondFormatKind::GreaterThan("=MIN(TOTAL)".to_owned()),
        style: crate::ui::data_tools::STYLE_PRESETS[0].style,
        priority: Rank::new(0),
    });
    let out = rename(&mut state, "TOTAL", "Sales");
    let listed = out.display.iter().find_map(|event| match event {
        TrameEvent::DataRules { cond_formats, .. } => cond_formats.first(),
        _ => None,
    });
    assert!(
        matches!(
            listed.map(|entry| &entry.rule),
            Some(CondFormatKind::GreaterThan(v)) if v == "=MIN(Sales)"
        ),
        "the panel lists the rewritten rule, got {listed:?}"
    );
}

/// `TRAME-400`: a name no formula reads and a name already given are refused,
/// and the workbook keeps the first one.
#[test]
fn a_rename_to_a_taken_or_unreadable_name_is_refused() {
    let mut state = with_total();
    state.handle_command(TrameCommand::DefineName {
        name: name("Rate"),
        reference: "B1".to_owned(),
    });
    let before = state.doc.len_ops();
    let taken = rename(&mut state, "TOTAL", "Rate");
    assert_eq!(refusal(&taken), Some(&TrameRefusal::NameTaken));
    let unreadable = rename(&mut state, "TOTAL", "A1");
    assert_eq!(refusal(&unreadable), Some(&TrameRefusal::NameUnreadable));
    for nothing in [
        rename(&mut state, "NOWHERE", "Sales"),
        rename(&mut state, "TOTAL", "TOTAL"),
    ] {
        assert!(nothing.display.is_empty() && nothing.update.is_none());
    }
    assert_eq!(state.doc.len_ops(), before);
}

/// `TRAME-401`: a formula a colleague wrote with the old name in the same
/// second shows an error, and its text stays.
#[test]
fn a_formula_written_with_the_old_name_meanwhile_shows_an_error() {
    let mut alice = with_total();
    let mut bob = TrameState::new();
    bob.import_snapshot(&alice.export_snapshot())
        .expect("a snapshot of this build");
    let renamed = rename(&mut alice, "TOTAL", "Sales");
    let wrote = bob.enter_text(Pos::new(0), Pos::new(2), "=SUM(TOTAL)".to_owned());
    alice.apply_remote(&wrote.update.expect("the write travels"));
    bob.apply_remote(&renamed.update.expect("the rename travels"));
    for state in [&mut alice, &mut bob] {
        assert_eq!(source(state, at(0, 2)), "=SUM(TOTAL)");
        assert_eq!(shown(state, at(0, 2)), "#NAME?");
    }
}
