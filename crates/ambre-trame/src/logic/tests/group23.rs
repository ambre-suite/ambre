// ambre-trame/src/logic/tests/group23.rs
// TrameState unit tests (group 23).
//
// A saved filter view belongs to the workbook: a member's save, rename or
// delete reaches every other member and survives a reload. The view a user
// has open stays theirs alone.

use super::*;
use crate::message::{FilterViewEntry, ViewCriterion};
use ambre_core::id::FilterView;

fn sheet() -> Id<Sheet> {
    Id::<Sheet>::from_text("s0".to_owned())
}

fn above(value: &str) -> FilterKind {
    FilterKind::Condition {
        op: FilterOp::Gt,
        value: value.to_owned(),
    }
}

fn criterion(value: &str) -> Option<ViewCriterion> {
    Some(ViewCriterion {
        col: Pos::<Col>::new(0),
        kind: above(value),
    })
}

fn save(state: &mut TrameState, name: &str, criterion: Option<ViewCriterion>) -> TrameOutcome {
    state.handle_command(TrameCommand::SaveFilterView {
        name: name.to_owned(),
        sheet_id: sheet(),
        criterion,
    })
}

fn saved_id(out: &TrameOutcome) -> Id<FilterView> {
    out.display
        .iter()
        .find_map(|e| match e {
            TrameEvent::FilterViewSaved { view_id } => Some(view_id.clone()),
            _ => None,
        })
        .expect("the save answers with the id")
}

type Listed = (
    Vec<FilterViewEntry>,
    Option<Id<FilterView>>,
    Option<ViewCriterion>,
);

/// The last list of views `events` carries.
fn listed(events: &[TrameEvent]) -> Option<Listed> {
    events.iter().rev().find_map(|e| match e {
        TrameEvent::FilterViews {
            views,
            active,
            temporary,
            ..
        } => Some((views.clone(), active.clone(), temporary.clone())),
        _ => None,
    })
}

fn names(state: &mut TrameState) -> Vec<String> {
    let out = state.handle_command(TrameCommand::RequestFilterViews { sheet_id: sheet() });
    let (views, _, _) = listed(&out.display).expect("the list");
    views.into_iter().map(|v| v.name).collect()
}

fn hidden(state: &mut TrameState) -> Vec<bool> {
    (0..4).map(|row| is_filtered(state, row, 0)).collect()
}

/// Two members on one workbook, column A holding 1 to 4.
fn pair() -> (TrameState, TrameState) {
    let mut base = TrameState::new();
    seed_col_a(&mut base, &["1", "2", "3", "4"]);
    let snapshot = base.export_snapshot();
    let mut me = TrameState::with_peer(ambre_core::PeerId::new(11));
    me.import_snapshot(&snapshot).expect("the snapshot reads");
    let mut peer = TrameState::with_peer(ambre_core::PeerId::new(22));
    peer.import_snapshot(&snapshot).expect("the snapshot reads");
    (me, peer)
}

/// A saved view is a document write: a member receives it, and a reload
/// keeps it (`TRAME-FEAT-091`). Opening it writes
/// nothing, so the member who saved it does not see it open
/// (`TRAME-FEAT-014`).
#[test]
fn a_saved_view_reaches_every_member_and_survives_a_reload() {
    let (mut me, mut peer) = pair();
    let out = save(&mut me, "big", criterion("2"));
    let id = saved_id(&out);
    let delta = out.update.expect("the save writes the workbook");

    let events = peer.apply_remote(&delta);
    let (views, active, _) = listed(&events).expect("the peer's panel lists it");
    assert_eq!(views.len(), 1);
    assert_eq!(active, None, "no member has it open");

    let opened = peer.handle_command(TrameCommand::ActivateFilterView {
        view_id: id.clone(),
    });
    assert!(opened.update.is_none(), "opening writes nothing");
    assert_eq!(hidden(&mut peer), [true, true, false, false]);
    assert_eq!(
        hidden(&mut me),
        [false; 4],
        "the view is open for the peer alone"
    );

    let mut reloaded = TrameState::new();
    reloaded
        .import_snapshot(&me.export_snapshot())
        .expect("the snapshot reads");
    assert_eq!(names(&mut reloaded), ["big"]);
}

/// Saving, renaming and deleting a view are each one undo item
/// (`TRAME-FEAT-090`), and an undone save leaves the panel without it.
#[test]
fn each_write_of_a_view_is_one_undo_item() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["1", "2", "3", "4"]);
    let id = saved_id(&save(&mut state, "big", criterion("2")));
    let renamed = state.handle_command(TrameCommand::RenameFilterView {
        view_id: id.clone(),
        name: "large".to_owned(),
    });
    assert!(renamed.update.is_some());
    assert_eq!(names(&mut state), ["large"]);

    let undone = state.handle_command(TrameCommand::Undo);
    let (views, _, _) = listed(&undone.display).expect("the undo lists the views");
    assert_eq!(views.first().map(|v| v.name.as_str()), Some("big"));
    state.handle_command(TrameCommand::Undo);
    assert!(names(&mut state).is_empty(), "the save is undone whole");

    state.handle_command(TrameCommand::Redo);
    assert_eq!(names(&mut state), ["big"]);
    let deleted = state.handle_command(TrameCommand::DeleteFilterView { view_id: id });
    assert!(deleted.update.is_some());
    assert!(names(&mut state).is_empty());
    state.handle_command(TrameCommand::Undo);
    assert_eq!(names(&mut state), ["big"]);
}

/// A save without a criterion keeps what the sheet shows: the view open,
/// else the shared filter. With neither, it says why (`TRAME-FEAT-097`).
#[test]
fn a_save_without_a_criterion_keeps_what_the_sheet_shows() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["1", "2", "3", "4"]);
    let out = save(&mut state, "none", None);
    assert!(out.update.is_none());
    assert!(out.display.iter().any(|e| matches!(
        e,
        TrameEvent::Error {
            refusal: crate::message::TrameRefusal::NothingToFilter
        }
    )));

    state.filter_column(Pos::<Col>::new(0), above("3"));
    let shared = saved_id(&save(&mut state, "shared", None));
    state.unfilter();
    state.handle_command(TrameCommand::ActivateFilterView { view_id: shared });
    assert_eq!(hidden(&mut state), [true, true, true, false]);

    state.handle_command(TrameCommand::OpenTemporaryView {
        sheet_id: sheet(),
        criterion: criterion("1").expect("a criterion"),
    });
    let copy = saved_id(&save(&mut state, "copy", None));
    state.handle_command(TrameCommand::ActivateFilterView { view_id: copy });
    assert_eq!(hidden(&mut state), [true, false, false, false]);
}

/// A temporary view filters for its user alone and is never saved. It
/// writes nothing, a member who cannot write may open it, and leaving
/// forgets it (`TRAME-FEAT-098`).
#[test]
fn a_temporary_view_filters_without_a_write() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["1", "2", "3", "4"]);
    let open = TrameCommand::OpenTemporaryView {
        sheet_id: sheet(),
        criterion: criterion("2").expect("a criterion"),
    };
    assert!(!open.is_mutating(), "a reader may open one");
    let version = state.doc.oplog_vv();
    let out = state.handle_command(open);
    assert!(out.update.is_none());
    assert_eq!(state.doc.oplog_vv(), version);
    let (views, active, temporary) = listed(&out.display).expect("the list");
    assert!(views.is_empty() && active.is_none());
    assert_eq!(temporary, criterion("2"));
    assert_eq!(hidden(&mut state), [true, true, false, false]);

    let out = state.handle_command(TrameCommand::LeaveFilterView { sheet_id: sheet() });
    assert_eq!(listed(&out.display).and_then(|l| l.2), None);
    assert_eq!(hidden(&mut state), [false; 4]);

    // The writes of a view are gated; opening and leaving are not.
    let id = Id::<FilterView>::from_text("v".to_owned());
    for (command, writes) in [
        (
            TrameCommand::ActivateFilterView {
                view_id: id.clone(),
            },
            false,
        ),
        (TrameCommand::LeaveFilterView { sheet_id: sheet() }, false),
        (
            TrameCommand::SaveFilterView {
                name: String::new(),
                sheet_id: sheet(),
                criterion: None,
            },
            true,
        ),
        (
            TrameCommand::RenameFilterView {
                view_id: id.clone(),
                name: String::new(),
            },
            true,
        ),
        (TrameCommand::DeleteFilterView { view_id: id }, true),
    ] {
        assert_eq!(command.is_mutating(), writes, "{command:?}");
    }
}

/// The temporary view saved is the one its user has open from then on, and
/// the grid shows the same rows. A save of another criterion, and a save out
/// of a view, open nothing (`TRAME-FEAT-112`).
#[test]
fn a_temporary_view_once_saved_is_the_one_open() {
    let (mut me, mut peer) = pair();
    let open = |state: &mut TrameState| {
        state.handle_command(TrameCommand::OpenTemporaryView {
            sheet_id: sheet(),
            criterion: criterion("2").expect("a criterion"),
        });
    };
    open(&mut me);
    let other = save(&mut me, "other", criterion("3"));
    let (_, active, temporary) = listed(&other.display).expect("the list");
    assert_eq!((active, temporary), (None, criterion("2")));

    let out = save(&mut me, "mine", None);
    let id = saved_id(&out);
    let (_, active, temporary) = listed(&out.display).expect("the list");
    assert_eq!((active, temporary), (Some(id), None));
    assert_eq!(hidden(&mut me), [true, true, false, false]);

    peer.apply_remote(&other.update.expect("the first save"));
    let events = peer.apply_remote(&out.update.expect("the second save"));
    let (views, active, _) = listed(&events).expect("the peer's list");
    assert_eq!((views.len(), active), (2, None), "it opens for me alone");

    peer.filter_column(Pos::<Col>::new(0), above("3"));
    let shared = save(&mut peer, "shared", None);
    assert_eq!(listed(&shared.display).and_then(|l| l.1), None);
}

/// A member's rename reaches the panel, and a member's delete of the view
/// this user has open shows the shared filter again (`TRAME-FEAT-099`).
#[test]
fn a_members_delete_closes_the_view_another_has_open() {
    let (mut me, mut peer) = pair();
    let out = save(&mut me, "big", criterion("2"));
    let id = saved_id(&out);
    peer.apply_remote(&out.update.expect("the save"));
    me.handle_command(TrameCommand::ActivateFilterView {
        view_id: id.clone(),
    });
    assert_eq!(hidden(&mut me), [true, true, false, false]);

    let delta = peer
        .handle_command(TrameCommand::RenameFilterView {
            view_id: id.clone(),
            name: "large".to_owned(),
        })
        .update
        .expect("the rename");
    let events = me.apply_remote(&delta);
    let (views, active, _) = listed(&events).expect("the panel lists them again");
    assert_eq!(views.first().map(|v| v.name.as_str()), Some("large"));
    assert_eq!(active, Some(id.clone()), "a rename keeps it open");

    let delta = peer
        .handle_command(TrameCommand::DeleteFilterView { view_id: id })
        .update
        .expect("the delete");
    let events = me.apply_remote(&delta);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, TrameEvent::FilterCleared))
    );
    assert!(events.iter().any(|e| matches!(e, TrameEvent::DataReset)));
    assert_eq!(listed(&events).and_then(|l| l.1), None);
    assert_eq!(hidden(&mut me), [false; 4]);
}
