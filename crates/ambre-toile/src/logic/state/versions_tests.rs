use super::*;
use crate::logic::command::{InitContent, ToileCommand, ToileEvent};
use crate::logic::document::values::{ElementKind, ShapeKind};
use crate::logic::state::schema_shape::board_of_every_key;
use ambre_core::PeerId;
use ambre_core::id::{Element, Id};
use kurbo::{Point, Size, Vec2};
use loro::{ExportMode, Frontiers, ID};
use std::collections::BTreeMap;

fn create(state: &mut ToileState, x: f64) -> Id<Element> {
    let outcome = state.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::new(x, 0.0),
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    outcome
        .display
        .iter()
        .find_map(|event| match event {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("a create announces its element")
}

/// The state of `state` at `then`, with no history before it.
#[expect(
    clippy::disallowed_methods,
    reason = "the state of a version alone, as the versions module answers it"
)]
fn state_at(state: &ToileState, then: &Frontiers) -> Payload<SnapshotBytes> {
    let bytes = state
        .doc
        .export(ExportMode::state_only(Some(then)))
        .expect("the state of an earlier version");
    Payload::new(bytes)
}

/// The state of `state` at `then`, read as a version.
fn read_at(state: &ToileState, then: &Frontiers) -> ToileState {
    ToileState::over(&state_at(state, then)).expect("this build reads it")
}

fn here(state: &ToileState) -> Frontiers {
    state.doc.commit();
    state.doc.state_frontiers()
}

/// Every root a restore writes, the empty ones left out.
fn content(state: &ToileState) -> BTreeMap<String, LoroValue> {
    let LoroValue::Map(roots) = state.doc.get_deep_value() else {
        panic!("a document is a map of its roots");
    };
    let empty = |value: &LoroValue| match value {
        LoroValue::Map(map) => map.is_empty(),
        LoroValue::List(list) => list.is_empty(),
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

/// What the board paints, in its order, with the box of each element.
fn painted(state: &ToileState) -> Vec<(String, Option<kurbo::Rect>)> {
    state
        .layer_order()
        .iter()
        .filter_map(|node| match node {
            crate::logic::document::values::NodeId::Element(id) => {
                Some((id.as_str().to_owned(), state.bounds_of(id)))
            }
            crate::logic::document::values::NodeId::Connector(_) => None,
        })
        .collect()
}

/// `VERSION-008`, `VERSION-011`: a moved and a deleted element come back at
/// their place, and one made since goes. A colleague reads the same, and one
/// undo takes the restore back.
#[test]
fn a_board_shows_its_version_again() {
    let mut alice = ToileState::with_peer(PeerId::new(1));
    let first = create(&mut alice, 0.0);
    let second = create(&mut alice, 20.0);
    let (then, shown) = (here(&alice), painted(&alice));
    alice.handle_command(ToileCommand::MoveElements {
        ids: vec![second],
        delta: Vec2::new(5.0, 5.0),
    });
    alice.handle_command(ToileCommand::DeleteElements { ids: vec![first] });
    create(&mut alice, 40.0);
    let edited = painted(&alice);
    let mut bob = ToileState::with_peer(PeerId::new(2));
    bob.import_snapshot(&alice.export_snapshot())
        .expect("it opens");

    let version = read_at(&alice, &then);
    assert_eq!(painted(&version), shown);
    let (outcome, written) = alice.restore(version.crdt());
    written.expect("the engine takes the restore");
    assert_eq!(painted(&alice), shown);
    let delta = outcome.update.expect("a restore travels");
    bob.apply_remote(&delta);
    assert_eq!(painted(&bob), shown);
    alice.handle_command(ToileCommand::Undo);
    assert_eq!(painted(&alice), edited);
    alice.handle_command(ToileCommand::Redo);
    assert_eq!(painted(&alice), shown);
}

/// `VERSION-008`: each key a board can hold goes with a restore to its first
/// state, and comes back with a restore to its last one. The comments and the
/// reactions stay on both ways (`VERSION-009`).
#[test]
fn every_key_of_a_board_comes_back() {
    let mut state = board_of_every_key();
    let (full, held) = (here(&state), content(&state));
    let threads = state.comment_thread_ids();
    assert!(!threads.is_empty());
    let peer = crate::logic::state::scaffold_identity().get();
    let end = state
        .doc
        .oplog_vv()
        .get(&peer)
        .copied()
        .expect("scaffolding");
    let start = Frontiers::from(ID::new(peer, end - 1));
    let empty = read_at(&state, &start);
    state.restore(empty.crdt()).1.expect("back to the start");
    assert_eq!(content(&state), content(&empty));
    assert_eq!(state.comment_thread_ids(), threads);
    let version = read_at(&state, &full);
    state.restore(version.crdt()).1.expect("back to the end");
    assert_eq!(content(&state), held);
}

/// `VERSION-002`: a board leaves with its whole history, and takes none that
/// lost the start of it. A refusal leaves it as it was.
#[test]
fn a_board_keeps_its_whole_history() {
    let alice = ToileState::with_peer(PeerId::new(1));
    let whole = alice.export_snapshot();
    assert!(ambre_crdt::versions::is_whole(&whole));
    let cut = state_at(&alice, &here(&alice));
    assert!(!ambre_crdt::versions::is_whole(&cut));
    let mut bob = ToileState::with_peer(PeerId::new(2));
    let held = here(&bob);
    let refused = Some(SchemaError::PayloadRejected);
    assert_eq!(bob.import_snapshot(&cut).err(), refused);
    assert_eq!(bob.apply_served_snapshot(&cut).err(), refused);
    assert_eq!(here(&bob), held);
    assert!(bob.import_snapshot(&whole).is_ok());
}
