// ambre-trame/src/logic/tests/group21.rs
// TrameState unit tests (group 21): the filter views. A saved view belongs to
// the workbook. The view a user has open hides its own rows, for that user
// alone, and leaves the document alone.

use super::*;
use crate::message::{FilterViewEntry, ViewCriterion};
use ambre_core::id::FilterView;

fn set(state: &mut TrameState, row: u32, col: u32, text: &str) -> TrameOutcome {
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(row),
        col: Pos::<Col>::new(col),
        text: text.to_owned(),
    })
}

fn sheet() -> Id<Sheet> {
    Id::<Sheet>::from_text("s0".to_owned())
}

fn above(value: &str) -> FilterKind {
    FilterKind::Condition {
        op: FilterOp::Gt,
        value: value.to_owned(),
    }
}

/// Save a view of column `col` named `name`, returning its id.
fn save(state: &mut TrameState, name: &str, col: u32, kind: FilterKind) -> Id<FilterView> {
    let out = state.handle_command(TrameCommand::SaveFilterView {
        name: name.to_owned(),
        sheet_id: sheet(),
        criterion: Some(ViewCriterion {
            col: Pos::<Col>::new(col),
            kind,
        }),
    });
    assert!(out.update.is_some(), "a save writes the workbook");
    out.display
        .iter()
        .find_map(|e| match e {
            TrameEvent::FilterViewSaved { view_id } => Some(view_id.clone()),
            _ => None,
        })
        .expect("the save answers with the id")
}

fn activate(state: &mut TrameState, id: &Id<FilterView>) -> TrameOutcome {
    let out = state.handle_command(TrameCommand::ActivateFilterView {
        view_id: id.clone(),
    });
    assert!(out.update.is_none(), "an activation writes no delta");
    out
}

fn leave(state: &mut TrameState) -> TrameOutcome {
    let out = state.handle_command(TrameCommand::LeaveFilterView { sheet_id: sheet() });
    assert!(out.update.is_none(), "leaving writes no delta");
    out
}

/// The views and the active one `out` lists.
fn listed(out: &TrameOutcome) -> (Vec<FilterViewEntry>, Option<Id<FilterView>>) {
    out.display
        .iter()
        .rev()
        .find_map(|e| match e {
            TrameEvent::FilterViews { views, active, .. } => Some((views.clone(), active.clone())),
            _ => None,
        })
        .expect("the outcome lists the views")
}

fn hidden(state: &mut TrameState) -> Vec<bool> {
    (0..4).map(|row| is_filtered(state, row, 0)).collect()
}

/// A view tests the rows as they stand when it is entered, and again on
/// each edit. It writes nothing and enters no history: an undo after it
/// reverts the edit made before (`TRAME-FEAT-014`, `015`, `016`, `112`).
#[test]
fn a_view_hides_its_own_rows_and_leaves_the_document_alone() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["1", "2", "3", "4"]);
    let id = save(&mut state, "big", 0, above("2"));
    // The save keeps the view without entering it.
    assert_eq!(hidden(&mut state), [false; 4]);

    // A value written after the save is tested on activation.
    set(&mut state, 3, 0, "0");
    let version = state.doc.oplog_vv();
    activate(&mut state, &id);
    assert_eq!(hidden(&mut state), [true, true, false, true]);
    assert_eq!(state.doc.oplog_vv(), version, "the document holds no view");

    // An edit re-tests the rows while the view is active.
    set(&mut state, 0, 0, "9");
    assert_eq!(hidden(&mut state), [false, true, false, true]);

    // The undo reverts the edit, not the activation.
    state.handle_command(TrameCommand::Undo);
    assert_eq!(read_cell(&mut state, 0, 0), "1");
    assert_eq!(hidden(&mut state), [true, true, false, true]);

    leave(&mut state);
    assert_eq!(hidden(&mut state), [false; 4]);
}

/// While a view is active it is all its user sees, whatever filter a peer
/// shares. Leaving it shows the shared filter again. A `SUBTOTAL` reads the
/// shared filter alone, inside and outside the view (`TRAME-FEAT-087`, `116`).
#[test]
fn a_view_replaces_the_shared_filter_until_it_is_left() {
    let mut base = TrameState::new();
    seed_col_a(&mut base, &["1", "2", "3", "4"]);
    let snapshot = base.export_snapshot();
    let mut me = TrameState::with_peer(ambre_core::PeerId::new(11));
    me.import_snapshot(&snapshot).expect("the snapshot reads");
    let mut peer = TrameState::with_peer(ambre_core::PeerId::new(22));
    peer.import_snapshot(&snapshot).expect("the snapshot reads");
    set(&mut me, 0, 2, "=SUBTOTAL(9,A1:A4)");

    let id = save(
        &mut me,
        "small",
        0,
        FilterKind::Condition {
            op: FilterOp::Lt,
            value: "3".to_owned(),
        },
    );
    activate(&mut me, &id);
    assert_eq!(hidden(&mut me), [false, false, true, true]);
    assert_eq!(read_cell(&mut me, 0, 2), "10", "the view moves no total");

    // A peer filters the column: what this user sees does not move.
    let delta = peer
        .handle_command(TrameCommand::ApplyFilter {
            sheet_id: sheet(),
            col: Pos::<Col>::new(0),
            kind: above("1"),
        })
        .update
        .expect("the shared filter");
    me.apply_remote(&delta);
    assert_eq!(hidden(&mut me), [false, false, true, true]);
    assert_eq!(read_cell(&mut me, 0, 2), "9", "the shared filter moves it");

    // A peer's write re-tests the view.
    let delta = set(&mut peer, 3, 0, "0").update.expect("the write");
    let events = me.apply_remote(&delta);
    assert!(events.iter().any(|e| matches!(e, TrameEvent::DataReset)));
    assert_eq!(hidden(&mut me), [false, false, true, false]);

    // Leaving shows the shared filter: rows 1 and 4 (now 0) fail `> 1`.
    let out = leave(&mut me);
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, TrameEvent::FilterApplied { .. }))
    );
    assert_eq!(hidden(&mut me), [true, false, false, true]);
    assert_eq!(read_cell(&mut me, 0, 2), "5");
}

/// A view whose column is gone, or of a sheet not on screen, changes nothing
/// and says why (`TRAME-FEAT-089`). An unknown view is a silent no-op.
#[test]
fn a_view_whose_column_is_gone_is_refused() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["1", "2", "3"]);
    set(&mut state, 0, 1, "x");
    let id = save(&mut state, "b", 1, above("a"));
    state.handle_command(TrameCommand::DeleteColumn {
        at: Pos::<Col>::new(1),
    });
    let out = activate(&mut state, &id);
    assert!(out.display.iter().any(|e| matches!(
        e,
        TrameEvent::Error {
            refusal: crate::message::TrameRefusal::NothingToFilter
        }
    )));
    assert_eq!(listed(&leave(&mut state)).1, None, "nothing was entered");

    let other = Id::<Sheet>::from_text("elsewhere".to_owned());
    let out = state.handle_command(TrameCommand::SaveFilterView {
        name: "o".to_owned(),
        sheet_id: other,
        criterion: None,
    });
    assert!(out.display.iter().any(|e| matches!(
        e,
        TrameEvent::Error {
            refusal: crate::message::TrameRefusal::FilterOffScreen
        }
    )));

    let unknown = Id::<FilterView>::from_text("nope".to_owned());
    assert!(activate(&mut state, &unknown).display.is_empty());
}

/// Each command of a view answers with the list of the sheet and the view
/// active, so the panel never asks twice (`TRAME-FEAT-090`).
#[test]
fn each_view_command_answers_with_the_list() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["1", "2"]);
    let first = save(&mut state, "first", 0, above("1"));
    let second = save(&mut state, "second", 0, above("0"));

    let out = activate(&mut state, &second);
    let (views, active) = listed(&out);
    let names: Vec<&str> = views.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(names, ["first", "second"]);
    assert_eq!(active, Some(second.clone()));

    let out = state.handle_command(TrameCommand::RequestFilterViews { sheet_id: sheet() });
    assert_eq!(listed(&out).1, Some(second.clone()));

    // Deleting the open view leaves it, then removes it from the workbook.
    let out = state.handle_command(TrameCommand::DeleteFilterView {
        view_id: second.clone(),
    });
    assert!(out.update.is_some());
    let (views, active) = listed(&out);
    assert_eq!(
        views.iter().map(|v| v.id.clone()).collect::<Vec<_>>(),
        [first]
    );
    assert_eq!(active, None);
    assert_eq!(hidden(&mut state), [false; 4]);
}
