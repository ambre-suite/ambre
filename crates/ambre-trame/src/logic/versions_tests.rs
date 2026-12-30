use super::*;
use crate::TrameCommand;
use crate::logic::document::schema_shape::workbook_of_every_key;
use ambre_bus::{Col, Row};
use ambre_core::PeerId;
use ambre_core::index::Pos;
use loro::{ExportMode, Frontiers, ID};
use std::collections::BTreeMap;

fn put(state: &mut TrameState, row: u32, text: &str) {
    state.enter_text(Pos::<Row>::new(row), Pos::<Col>::ZERO, text.to_owned());
    state.handle_command(TrameCommand::CommitEdit);
}

fn select_row(state: &mut TrameState, row: u32) {
    let (row, col) = (Pos::<Row>::new(row), Pos::<Col>::ZERO);
    state.handle_command(TrameCommand::SetActiveCell {
        row,
        col,
        corner_row: row,
        corner_col: col,
        extra: Vec::new(),
        kind: crate::SelectionKind::Cells,
    });
}

/// What the first column shows, `rows` lines of it.
fn column(state: &mut TrameState, rows: u32) -> Vec<String> {
    let (row, col) = (Pos::<Row>::ZERO, Pos::<Col>::ZERO);
    let outcome = state.handle_command(TrameCommand::ScrollViewport {
        version: ambre_core::Seq::nth(1),
        row_start: row,
        row_end: Pos::<Row>::new(rows - 1),
        col_start: col,
        col_end: col,
    });
    let Some(crate::TrameEvent::ViewportData { cells, .. }) = outcome.display.first() else {
        panic!("the cells of a column: {:?}", outcome.display);
    };
    let mut lines: Vec<(u32, String)> = cells
        .iter()
        .map(|cell| (cell.row.get(), cell.text.clone()))
        .collect();
    lines.sort_unstable();
    lines.into_iter().map(|(_, text)| text).collect()
}

/// The state of `state` at `then`, with no history before it.
#[expect(
    clippy::disallowed_methods,
    reason = "the state of a version alone, as the versions module answers it"
)]
fn state_at(state: &TrameState, then: &Frontiers) -> Payload<SnapshotBytes> {
    let bytes = state
        .doc
        .export(ExportMode::state_only(Some(then)))
        .expect("the state of an earlier version");
    Payload::new(bytes)
}

/// The state of `state` at `then`, read as a version.
fn read_at(state: &TrameState, then: &Frontiers) -> TrameState {
    TrameState::over(&state_at(state, then)).expect("this build reads it")
}

fn here(state: &TrameState) -> Frontiers {
    state.doc.commit();
    state.doc.state_frontiers()
}

/// The point where the document held its scaffolding alone.
fn the_start(state: &TrameState) -> Frontiers {
    let peer = crate::logic::scaffold_identity().get();
    let end = state
        .doc
        .oplog_vv()
        .get(&peer)
        .copied()
        .expect("scaffolding");
    Frontiers::from(ID::new(peer, end - 1))
}

/// Every root a restore writes, the empty ones left out.
fn content(state: &TrameState) -> BTreeMap<String, LoroValue> {
    let LoroValue::Map(roots) = state.doc.get_deep_value() else {
        panic!("a document is a map of its roots");
    };
    let empty = |value: &LoroValue| match value {
        LoroValue::Map(map) => map.is_empty(),
        LoroValue::List(list) => list.is_empty(),
        LoroValue::String(text) => text.is_empty(),
        _ => false,
    };
    roots
        .iter()
        .filter(|(name, value)| {
            let slot = Slot {
                root: name,
                key: "",
            };
            let root = Container::Map(loro::LoroMap::new());
            Restored.container(slot, &root) == Travels::Goes && !empty(value)
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

/// `VERSION-008`, `VERSION-011`: the values, a deleted row and a formula come
/// back, a colleague reads the same, and one undo takes the restore back.
#[test]
fn a_workbook_shows_its_version_again() {
    let mut alice = TrameState::with_peer(PeerId::new(1));
    put(&mut alice, 0, "10");
    put(&mut alice, 1, "20");
    put(&mut alice, 2, "=A1+A2");
    let then = here(&alice);
    put(&mut alice, 0, "99");
    select_row(&mut alice, 1);
    alice.handle_command(TrameCommand::DeleteSelectedRows);
    put(&mut alice, 4, "later");
    let edited = column(&mut alice, 6);
    let mut bob = TrameState::with_peer(PeerId::new(2));
    bob.import_snapshot(&alice.export_snapshot())
        .expect("it opens");

    let mut version = read_at(&alice, &then);
    let shown = column(&mut version, 6);
    assert_eq!(shown[..3], ["10", "20", "30"]);
    let (outcome, written) = alice.restore(version.crdt());
    written.expect("the engine takes the restore");
    assert_eq!(column(&mut alice, 6), shown);
    let delta = outcome.update.expect("a restore travels");
    bob.apply_remote(&delta);
    assert_eq!(column(&mut bob, 6), shown);
    alice.handle_command(TrameCommand::Undo);
    assert_eq!(column(&mut alice, 6), edited);
    alice.handle_command(TrameCommand::Redo);
    assert_eq!(column(&mut alice, 6), shown);
}

/// `VERSION-008`: each key a workbook can hold goes with a restore to its
/// first state, and comes back with a restore to its last one. The comments
/// stay on both ways (`VERSION-009`).
#[test]
fn every_key_of_a_workbook_comes_back() {
    let mut state = workbook_of_every_key();
    let (full, held) = (here(&state), content(&state));
    let comments = |state: &TrameState| {
        let deep = state.doc.get_deep_value().into_map().expect("a map");
        let mut found: Vec<(String, LoroValue)> = deep
            .iter()
            .filter(|(name, _)| name.starts_with("comments_"))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found
    };
    let threads = comments(&state);
    let start = the_start(&state);
    let empty = read_at(&state, &start);
    state.restore(empty.crdt()).1.expect("back to the start");
    assert_eq!(content(&state), content(&empty));
    assert_eq!(comments(&state), threads);
    let version = read_at(&state, &full);
    state.restore(version.crdt()).1.expect("back to the end");
    assert_eq!(content(&state), held);
}

/// `VERSION-008`: a row whose session ended is gone for good, and a restore
/// writes its line again under the same identity.
#[test]
fn a_swept_row_comes_back() {
    let mut alice = TrameState::with_peer(PeerId::new(1));
    put(&mut alice, 0, "kept");
    put(&mut alice, 1, "gone");
    let then = here(&alice);
    select_row(&mut alice, 1);
    alice.handle_command(TrameCommand::DeleteSelectedRows);
    let mut bob = TrameState::with_peer(PeerId::new(2));
    bob.import_snapshot(&alice.export_snapshot())
        .expect("it opens");
    bob.start_sweep();
    while bob.has_pending_work() {
        drop(bob.resume());
    }
    assert_eq!(column(&mut bob, 2), ["kept", ""]);
    let version = read_at(&bob, &then);
    bob.restore(version.crdt()).1.expect("the restore");
    assert_eq!(column(&mut bob, 2), ["kept", "gone"]);
}

/// `VERSION-002`: a workbook leaves with its whole history, and takes none that
/// lost the start of it. A refusal leaves it as it was.
#[test]
fn a_workbook_keeps_its_whole_history() {
    let alice = TrameState::with_peer(PeerId::new(1));
    let whole = alice.export_snapshot();
    assert!(ambre_crdt::versions::is_whole(&whole));
    let cut = state_at(&alice, &here(&alice));
    assert!(!ambre_crdt::versions::is_whole(&cut));
    let mut bob = TrameState::with_peer(PeerId::new(2));
    let held = here(&bob);
    let refused = Some(SchemaError::PayloadRejected);
    assert_eq!(bob.import_snapshot(&cut).err(), refused);
    assert_eq!(bob.apply_served_snapshot(&cut).err(), refused);
    assert_eq!(here(&bob), held);
    assert!(bob.import_snapshot(&whole).is_ok());
}
