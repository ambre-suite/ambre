use super::*;
use crate::logic::outcome::tree_id;
use crate::logic::schema_shape::document_of_every_key;
use crate::message::{
    BlockId, BlockInit, CrossRefKind, CrossRefTarget, DocChar, EditMode, ProseCommand,
    SuggestionVerdict,
};
use ambre_core::index::{Pos, Span};
use ambre_core::{Authored, DisplayName, FixedBytes, Instant, PeerId, Validated};
use loro::{ExportMode, Frontiers, ID, LoroTree, TextDelta, TreeID};

const ALICE: Id<User> = Id::from_bytes([1; 16]);
const BOB: Id<User> = Id::from_bytes([2; 16]);

fn signed_in(peer: u64, user: Id<User>, name: &str) -> ProseState {
    let mut state = ProseState::with_peer(PeerId::new(peer)).expect("a document");
    state.set_user_id(user);
    state.set_display_name(Validated::<DisplayName>::parse(name).expect("a name"));
    state
}

/// Bob opens the document of Alice, whose session he verified.
fn opened_by_bob(alice: &ProseState) -> ProseState {
    let mut bob = signed_in(2, BOB, "Bob");
    bob.import_snapshot(&alice.export_snapshot())
        .expect("it opens");
    let nonce = FixedBytes::from_array([0; 16]);
    bob.admit_signer(alice.peer, Some(ALICE), nonce);
    bob
}

fn type_at(state: &mut ProseState, block_id: BlockId, at: u32, text: &str) {
    state.handle_command(ProseCommand::InsertText {
        block_id,
        pos: Pos::<DocChar>::new(at),
        text: text.to_owned(),
    });
}

fn paragraph_after(state: &mut ProseState, after: BlockId, text: &str) -> BlockId {
    let held = state.root_blocks();
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(after),
        init: BlockInit::Paragraph,
        style_id: None,
    });
    let new = state
        .root_blocks()
        .into_iter()
        .find(|block| !held.contains(block))
        .expect("a new block");
    type_at(state, new, 0, text);
    new
}

/// The state of `state` at `then`, with no history before it.
#[expect(
    clippy::disallowed_methods,
    reason = "the state of a version alone, as the versions module answers it"
)]
fn state_at(state: &ProseState, then: &Frontiers) -> Payload<SnapshotBytes> {
    let bytes = state
        .doc
        .export(ExportMode::state_only(Some(then)))
        .expect("the state of an earlier version");
    Payload::new(bytes)
}

/// The state of `state` at `then`, read as a version.
fn read_at(state: &ProseState, then: &Frontiers) -> ProseState {
    ProseState::over(&state_at(state, then)).expect("this build reads it")
}

fn here(state: &ProseState) -> Frontiers {
    state.doc.commit();
    state.doc.state_frontiers()
}

/// The text of each block a reader sees, in the order of the page.
fn page(state: &ProseState) -> Vec<String> {
    state
        .root_blocks()
        .into_iter()
        .map(|block| document::get_block_text(&state.doc, &tree_id(block)).to_string())
        .collect()
}

/// `value` with the keys of each map in order.
fn spelled(value: &LoroValue) -> String {
    match value {
        LoroValue::Map(map) => {
            let mut keys: Vec<String> = map
                .iter()
                .map(|(key, value)| format!("{key}={}", spelled(value)))
                .collect();
            keys.sort_unstable();
            format!("{{{}}}", keys.join(","))
        }
        value => format!("{value:?}"),
    }
}

/// One block a reader sees: its depth, its settings, and its runs with the
/// marks a restore writes.
type Shown = (usize, String, Vec<(String, String)>);

fn shown(state: &ProseState) -> Vec<Shown> {
    fn walk(state: &ProseState, tree: &LoroTree, node: TreeID, depth: usize, out: &mut Vec<Shown>) {
        if document::is_hidden(tree, &node) {
            return;
        }
        let meta = tree.get_meta(node).expect("a node has a map");
        let deep = meta.get_deep_value().into_map().expect("a map");
        let mut settings: Vec<String> = deep
            .iter()
            .map(|(key, value)| format!("{key}={}", spelled(value)))
            .collect();
        settings.sort_unstable();
        let runs = document::get_block_text(&state.doc, &node)
            .to_delta()
            .into_iter()
            .filter_map(|run| match run {
                TextDelta::Insert { insert, attributes } => {
                    let mut marks: Vec<String> = attributes
                        .into_iter()
                        .flatten()
                        .filter(|(key, _)| !key.starts_with("cm:"))
                        .map(|(key, value)| format!("{key}={value:?}"))
                        .collect();
                    marks.sort_unstable();
                    Some((insert, marks.join(" ")))
                }
                _ => None,
            })
            // A run a comment cut in two reads as one.
            .fold(Vec::<(String, String)>::new(), |mut runs, (text, marks)| {
                match runs.last_mut() {
                    Some((held, same)) if *same == marks => held.push_str(&text),
                    _ => runs.push((text, marks)),
                }
                runs
            });
        out.push((depth, settings.join(";"), runs));
        for child in tree.children(node).unwrap_or_default() {
            walk(state, tree, child, depth + 1, out);
        }
    }
    let tree = document::blocks(&state.doc);
    let mut out = Vec::new();
    for root in tree.roots() {
        walk(state, &tree, root, 0, &mut out);
    }
    out
}

/// `VERSION-008`, `VERSION-011`, `VERSION-012`: a deleted paragraph shows
/// again under its own identity, and one made since hides. A colleague reads
/// the same, and one undo takes the restore back.
#[test]
fn a_document_shows_its_version_again() {
    let mut alice = signed_in(1, ALICE, "Alice");
    let first = alice.root_blocks()[0];
    type_at(&mut alice, first, 0, "One two");
    let second = paragraph_after(&mut alice, first, "Three");
    let (then, blocks) = (here(&alice), alice.root_blocks());
    type_at(&mut alice, first, 3, " and a half");
    alice.handle_command(ProseCommand::DeleteBlock { block_id: second });
    paragraph_after(&mut alice, first, "Later");
    let edited = page(&alice);
    let mut bob = opened_by_bob(&alice);

    let version = read_at(&alice, &then);
    assert_eq!(page(&version), ["One two", "Three"]);
    let (outcome, written) = alice.restore(version.crdt());
    written.expect("the engine takes the restore");
    assert_eq!(page(&alice), ["One two", "Three"]);
    assert_eq!(alice.root_blocks(), blocks);
    let delta = outcome.update.expect("a restore travels");
    bob.apply_remote(&delta);
    assert_eq!(page(&bob), ["One two", "Three"]);
    alice.handle_command(ProseCommand::Undo);
    assert_eq!(page(&alice), edited);
    alice.handle_command(ProseCommand::Redo);
    assert_eq!(page(&alice), ["One two", "Three"]);
}

/// `VERSION-008`: each key a document can hold goes with a restore to its
/// first state, and comes back with a restore to its last one. The comments
/// stay on both ways (`VERSION-009`).
#[test]
fn every_key_of_a_document_comes_back() {
    let mut state = document_of_every_key();
    let (full, held) = (here(&state), shown(&state));
    let threads = comment::all(&state.doc, &state.roots);
    assert!(!threads.is_empty());
    let roots = |state: &ProseState| {
        let deep = state.doc.get_deep_value().into_map().expect("a map");
        [document::Root::Styles, document::Root::Meta].map(|root| {
            let LoroValue::Map(map) = deep.get(root.as_str()).expect("a root").clone() else {
                panic!("a map");
            };
            let mut keys: Vec<(String, LoroValue)> = map
                .iter()
                .filter(|(key, _)| key.as_str() != "updated_at")
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            keys.sort_by(|a, b| a.0.cmp(&b.0));
            keys
        })
    };
    let settings = roots(&state);
    let peer = crate::logic::state::scaffold_identity()
        .expect("an identity")
        .get();
    let end = state
        .doc
        .oplog_vv()
        .get(&peer)
        .copied()
        .expect("scaffolding");
    let start = Frontiers::from(ID::new(peer, end - 1));
    let empty = read_at(&state, &start);
    state.restore(empty.crdt()).1.expect("back to the start");
    assert_eq!(shown(&state), shown(&empty));
    assert_eq!(comment::all(&state.doc, &state.roots), threads);
    let version = read_at(&state, &full);
    state.restore(version.crdt()).1.expect("back to the end");
    assert_eq!(shown(&state), held);
    assert_eq!(roots(&state), settings);
}

/// Alice writes two paragraphs and deletes the second. The session of Bob
/// removes it for good. Answers the point before the deletion.
fn swept_by_bob() -> (ProseState, Frontiers, BlockId) {
    let mut alice = signed_in(1, ALICE, "Alice");
    let first = alice.root_blocks()[0];
    type_at(&mut alice, first, 0, "See ");
    let second = paragraph_after(&mut alice, first, "Total");
    alice.handle_command(ProseCommand::InsertCrossRef {
        block_id: first,
        pos: Pos::<DocChar>::new(4),
        target: CrossRefTarget::Block(second),
        kind: CrossRefKind::PageNumber,
    });
    let then = here(&alice);
    alice.handle_command(ProseCommand::DeleteBlock { block_id: second });
    let mut bob = opened_by_bob(&alice);
    drop(bob.sweep_hidden());
    assert_eq!(
        document::blocks(&bob.doc).is_node_deleted(&tree_id(second)),
        Ok(true)
    );
    (bob, then, second)
}

/// `VERSION-012`, `PROSE-201`: a paragraph gone for good comes back as a new
/// block that names the one it stands for. The reference to it follows.
#[test]
fn a_swept_paragraph_comes_back() {
    let (mut bob, then, second) = swept_by_bob();
    let version = read_at(&bob, &then);
    bob.restore(version.crdt()).1.expect("the restore");
    let blocks = bob.root_blocks();
    assert_eq!(page(&bob)[1], "Total");
    assert_ne!(blocks[1], second);
    let tree = document::blocks(&bob.doc);
    assert_eq!(
        document::replaced(&tree, tree_id(blocks[1])),
        Some(tree_id(second))
    );
    let runs = document::get_block_text(&bob.doc, &tree_id(blocks[0])).to_delta();
    let target = runs.iter().find_map(|run| match run {
        TextDelta::Insert { attributes, .. } => {
            let mark = attributes.as_ref()?.get(MarkRoot::CrossRef.as_str())?;
            document::xref::decode(mark.as_string()?).map(|(target, _)| target)
        }
        _ => None,
    });
    assert_eq!(target, Some(CrossRefTarget::Block(blocks[1])));
}

/// `VERSION-017`, `PROSE-201`: two members bring the same gone paragraph back
/// at the same time, and every reader keeps one.
#[test]
fn a_paragraph_two_members_bring_back_shows_once() {
    let (mut bob, then, _) = swept_by_bob();
    let mut carol = signed_in(3, Id::from_bytes([3; 16]), "Carol");
    carol
        .import_snapshot(&bob.export_snapshot())
        .expect("it opens");
    let version = read_at(&bob, &then);
    let from_bob = bob.restore(version.crdt()).0.update.expect("a delta");
    let from_carol = carol.restore(version.crdt()).0.update.expect("a delta");
    let shown = page(&bob);
    bob.apply_remote(&from_carol);
    carol.apply_remote(&from_bob);
    assert_eq!(page(&bob), shown);
    assert_eq!(page(&carol), shown);
    assert_eq!(bob.root_blocks(), carol.root_blocks());
}

/// `VERSION-009`, `VERSION-018`: a thread keeps its anchor on the words that
/// stay and takes it back on words that come back. A suggestion refused since
/// comes back under the name of its author, as a write of the restorer.
#[test]
fn the_review_after_a_restore() {
    let mut alice = signed_in(1, ALICE, "Alice");
    let block_id = alice.root_blocks()[0];
    type_at(&mut alice, block_id, 0, "Net amount");
    alice.handle_command(ProseCommand::AddComment {
        block_id,
        range: Span::<DocChar>::new(Pos::<DocChar>::ZERO, Pos::<DocChar>::new(3)),
        text: "Net or gross?".to_owned(),
        now: Instant::<Authored>::new(10),
    });
    alice.handle_command(ProseCommand::EnableTrackChanges {
        mode: EditMode::Suggesting,
    });
    type_at(&mut alice, block_id, 10, " due");
    alice.handle_command(ProseCommand::EnableTrackChanges {
        mode: EditMode::Editing,
    });
    let then = here(&alice);
    let suggestion = alice.suggestions()[0].suggestion_id;
    alice.handle_command(ProseCommand::Suggestion(SuggestionVerdict::Reject {
        suggestion_id: suggestion,
    }));
    alice.handle_command(ProseCommand::DeleteText {
        block_id,
        range: Span::<DocChar>::new(Pos::<DocChar>::ZERO, Pos::<DocChar>::new(4)),
    });
    assert_eq!(page(&alice), ["amount"]);
    let mut bob = opened_by_bob(&alice);
    let version = read_at(&bob, &then);
    bob.restore(version.crdt()).1.expect("the restore");
    assert_eq!(page(&bob), ["Net amount due"]);
    let threads = bob.comments();
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].replies[0].text, "Net or gross?");
    let runs = document::get_block_text(&bob.doc, &tree_id(block_id)).to_delta();
    let commented: String = runs
        .into_iter()
        .filter_map(|run| match run {
            TextDelta::Insert { insert, attributes } => attributes?
                .keys()
                .any(|key| key.starts_with("cm:"))
                .then_some(insert),
            _ => None,
        })
        .collect();
    assert_eq!(commented, "Net");
    let suggestions = bob.suggestions();
    assert_eq!(suggestions.len(), 1);
    assert_eq!(suggestions[0].user_id, BOB);
    assert_eq!(
        suggestions[0].author.as_ref().map(|name| name.as_str()),
        Some("Alice")
    );
}

/// `VERSION-002`: a document leaves with its whole history, and takes none that
/// lost the start of it. A refusal leaves it as it was.
#[test]
fn a_document_keeps_its_whole_history() {
    let alice = ProseState::with_peer(PeerId::new(1)).expect("a document");
    let whole = alice.export_snapshot();
    assert!(ambre_crdt::versions::is_whole(&whole));
    let cut = state_at(&alice, &here(&alice));
    assert!(!ambre_crdt::versions::is_whole(&cut));
    let mut bob = ProseState::with_peer(PeerId::new(2)).expect("a document");
    let held = here(&bob);
    let refused = Some(SchemaError::PayloadRejected);
    assert_eq!(bob.import_snapshot(&cut).err(), refused);
    assert_eq!(bob.apply_served_snapshot(&cut).err(), refused);
    assert_eq!(here(&bob), held);
    assert!(bob.import_snapshot(&whole).is_ok());
}
