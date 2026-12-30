//! The walk back to an earlier version: what it writes, what it leaves, and
//! what a colleague who edits meanwhile reads.

use super::*;
use crate::history::{Replayed, UndoHistory};
use ambre_core::HistoryStep;
use loro::{ExpandType, ExportMode, Frontiers, StyleConfig, StyleConfigMap};
use proptest::prelude::*;

/// Every root goes back but `notes`, and so does every mark but `note`.
struct ButNotes;

impl Rules for ButNotes {
    fn value(&self, at: Slot<'_>, value: LoroValue, _: &Moved) -> Option<LoroValue> {
        (at.key != "note").then_some(value)
    }
    fn container(&self, at: Slot<'_>, _: &Container) -> Travels {
        ambre_core::Flag::from_bool(at.root != "notes")
    }
}

fn hiding() -> Nodes {
    Nodes {
        hide: Hide {
            key: "hidden".into(),
            value: |_| LoroValue::from(true),
            body: |node| {
                let name = format!("body:{node}");
                Some(ContainerID::new_root(&name, ContainerType::Text))
            },
        },
        replaces: "replaces".into(),
    }
}

fn doc(peer: u64) -> LoroDoc {
    let doc = LoroDoc::new();
    doc.set_peer_id(peer).unwrap();
    let mut styles = StyleConfigMap::new();
    for key in ["bold", "note"] {
        let expand = ExpandType::After;
        styles.insert(key.into(), StyleConfig { expand });
    }
    doc.config_text_style(styles);
    doc
}

/// `now` as it was at `then`, read out of a state with no history.
#[expect(
    clippy::disallowed_methods,
    reason = "the state of a version alone, as the versions module answers it"
)]
fn past(now: &LoroDoc, then: &Frontiers) -> LoroDoc {
    let bytes = now.export(ExportMode::state_only(Some(then))).unwrap();
    let past = doc(9);
    past.import(&bytes).unwrap();
    past
}

fn back(now: &LoroDoc, then: &Frontiers, marks: Option<&Nodes>) {
    rewind(now, &past(now, then), &ButNotes, marks).unwrap();
    now.commit();
}

fn merge(a: &LoroDoc, b: &LoroDoc) {
    a.import(&b.export(ExportMode::Snapshot).unwrap()).unwrap();
    b.import(&a.export(ExportMode::Snapshot).unwrap()).unwrap();
}

/// A document of each kind of container.
fn every_kind() -> LoroDoc {
    let doc = doc(1);
    let map = doc.get_map("elements");
    let one = map.insert_container("one", LoroMap::new()).unwrap();
    one.insert("x", 1.5).unwrap();
    one.insert_container("text", LoroText::new())
        .unwrap()
        .insert(0, "hello world")
        .unwrap();
    one.insert_container("children", LoroList::new())
        .unwrap()
        .push("a")
        .unwrap();
    let order = doc.get_movable_list("order");
    for item in ["a", "b", "c", "d"] {
        order.push(item).unwrap();
    }
    let text = doc.get_text("body");
    text.insert(0, "one two three").unwrap();
    text.mark(4..7, "bold", true).unwrap();
    doc.commit();
    doc
}

/// `VERSION-008`: every kind of container shows again what it showed.
#[test]
fn a_document_goes_back_to_what_it_showed() {
    let doc = every_kind();
    let (then, shown) = (doc.state_frontiers(), doc.get_deep_value());
    let map = doc.get_map("elements");
    map.delete("one").unwrap();
    map.insert("two", 2).unwrap();
    let order = doc.get_movable_list("order");
    order.mov(0, 3).unwrap();
    order.delete(0, 1).unwrap();
    order.push("e").unwrap();
    let text = doc.get_text("body");
    text.unmark(4..7, "bold").unwrap();
    text.mark(0..3, "bold", true).unwrap();
    text.insert(3, " and a half").unwrap();
    doc.get_map("later").insert("k", 1).unwrap();
    doc.commit();
    back(&doc, &then, None);
    let mut now = doc.get_deep_value().into_map().unwrap().unwrap();
    let mut shown = shown.into_map().unwrap().unwrap();
    now.remove("later").unwrap();
    shown.remove("later");
    assert_eq!(now, shown);
    assert!(
        doc.get_map("later").is_empty(),
        "a root made since is emptied"
    );
    let delta = doc.get_text("body").to_delta();
    assert_eq!(delta, past(&doc, &then).get_text("body").to_delta());
}

/// What did not change takes no operation.
#[test]
fn a_document_that_did_not_change_takes_no_operation() {
    let doc = every_kind();
    let before = doc.oplog_vv();
    back(&doc, &doc.state_frontiers(), None);
    assert_eq!(doc.oplog_vv(), before);
}

/// `VERSION-009`: the roots and the marks a rule leaves stay as they are.
#[test]
fn what_the_rules_leave_stays_as_it_is_now() {
    let doc = every_kind();
    let then = doc.state_frontiers();
    doc.get_map("notes").insert("a", "today").unwrap();
    let text = doc.get_text("body");
    text.mark(8..13, "note", "a").unwrap();
    text.insert(0, "zero ").unwrap();
    doc.commit();
    back(&doc, &then, None);
    assert_eq!(doc.get_map("notes").len(), 1);
    let text = doc.get_text("body");
    assert_eq!(text.to_string(), "one two three");
    let noted: String = text
        .to_delta()
        .into_iter()
        .filter_map(|run| match run {
            TextDelta::Insert { insert, attributes } => {
                attributes?.contains_key("note").then_some(insert)
            }
            _ => None,
        })
        .collect();
    assert_eq!(noted, "three", "the comment stands on its words still");
}

/// `VERSION-012`: a node hidden since shows again under its own identity,
/// one made since hides, and one gone for good comes back with its text.
#[test]
fn the_nodes_of_a_tree_come_back() {
    let doc = doc(1);
    let hide = hiding();
    let tree = doc.get_tree("blocks");
    let nodes: Vec<TreeID> = (0..4)
        .map(|at| {
            let node = tree.create(TreeParentId::Root).unwrap();
            tree.get_meta(node).unwrap().insert("at", at).unwrap();
            let body = doc.get_text(format!("body:{node}").as_str());
            body.insert(0, &format!("text {at}")).unwrap();
            node
        })
        .collect();
    let [first, second, third, fourth] = nodes.try_into().unwrap();
    doc.commit();
    let then = doc.state_frontiers();
    tree.get_meta(second)
        .unwrap()
        .insert("hidden", true)
        .unwrap();
    tree.delete(third).unwrap();
    tree.mov_after(first, fourth).unwrap();
    let since = tree.create(TreeParentId::Node(fourth)).unwrap();
    doc.commit();
    back(&doc, &then, Some(&hide));
    let shown: Vec<TreeID> = tree.roots();
    assert_eq!(shown.len(), 4);
    assert_eq!((shown[0], shown[1], shown[3]), (first, second, fourth));
    let texts: Vec<String> = shown
        .iter()
        .map(|node| doc.get_text(format!("body:{node}").as_str()).to_string())
        .collect();
    assert_eq!(texts, ["text 0", "text 1", "text 2", "text 3"]);
    let hidden = |node| tree.get_meta(node).unwrap().get("hidden").is_some();
    assert!(shown.iter().all(|node| !hidden(*node)));
    assert!(hidden(since), "a node made since hides");
}

/// `VERSION-017`: two members bring one gone node back, each with a node of
/// their own, and both carry the identity it had. A later walk takes the node
/// that stands for it in place of a third.
#[test]
fn a_node_brought_back_names_the_one_it_replaces() {
    let alice = doc(1);
    let marks = hiding();
    let tree = alice.get_tree("blocks");
    let gone = tree.create(TreeParentId::Root).unwrap();
    alice.commit();
    let then = alice.state_frontiers();
    tree.delete(gone).unwrap();
    alice.commit();
    let bob = doc(2);
    merge(&alice, &bob);
    back(&alice, &then, Some(&marks));
    back(&bob, &then, Some(&marks));
    merge(&alice, &bob);
    let nodes = tree.roots();
    assert_eq!(nodes.len(), 2);
    for node in &nodes {
        assert_eq!(replaced(&tree, *node, "replaces"), Some(gone));
    }
    back(&alice, &then, Some(&marks));
    let hidden = |node| tree.get_meta(node).unwrap().get("hidden").is_some();
    assert_eq!(tree.roots().len(), 2, "no third node");
    assert_eq!(nodes.iter().filter(|node| !hidden(**node)).count(), 1);
}

/// `VERSION-011`: one undo gives back what the restore replaced, and one redo
/// writes the version again.
#[test]
fn one_undo_takes_a_restore_back() {
    let doc = every_kind();
    let then = doc.state_frontiers();
    let history = UndoHistory::watch(&doc, &[], None);
    doc.get_text("body").insert(0, "zero ").unwrap();
    doc.get_map("elements").delete("one").unwrap();
    doc.commit();
    let edited = doc.get_deep_value();
    rewind_as_a_step(&doc, &past(&doc, &then), &history, &ButNotes, None).unwrap();
    let restored = doc.get_deep_value();
    assert_ne!(edited, restored);
    for (step, shown) in [(HistoryStep::Undo, &edited), (HistoryStep::Redo, &restored)] {
        assert_ne!(history.write(&doc, step), Replayed::Nothing);
        doc.set_next_commit_origin(CommitOrigin::Recorded.as_str());
        doc.commit();
        assert_eq!(&doc.get_deep_value(), shown);
    }
}

/// A container the walk cannot write stops it: the document and the undo
/// steps before it stand as they were.
#[test]
fn a_walk_the_engine_refuses_leaves_the_document_as_it_was() {
    let doc = every_kind();
    let history = UndoHistory::watch(&doc, &[], None);
    let items = doc.get_movable_list("zz");
    items.push_container(LoroMap::new()).unwrap();
    doc.commit();
    let then = doc.state_frontiers();
    history.seal();
    doc.get_text("body").insert(0, "zero ").unwrap();
    items.push(1).unwrap();
    doc.commit();
    let shown = doc.get_deep_value();
    let depth = history.depth();
    let rewound = rewind_as_a_step(&doc, &past(&doc, &then), &history, &ButNotes, None);
    assert!(rewound.is_err());
    assert_eq!(doc.get_deep_value(), shown);
    assert_eq!(history.depth(), depth);
}

/// `VERSION-015`: a colleague types in a text both hold, and keeps the words.
#[test]
fn the_words_of_a_colleague_stay_in_a_restored_text() {
    let alice = every_kind();
    let then = alice.state_frontiers();
    alice.get_text("body").insert(0, "zero ").unwrap();
    alice.commit();
    let bob = doc(2);
    merge(&alice, &bob);
    let text = bob.get_text("body");
    text.insert(text.len_unicode(), " four").unwrap();
    bob.commit();
    back(&alice, &then, None);
    merge(&alice, &bob);
    assert_eq!(alice.get_text("body").to_string(), "one two three four");
    assert_eq!(alice.get_deep_value(), bob.get_deep_value());
}

fn edit(doc: &LoroDoc, (kind, at, value): (u8, usize, u8)) {
    let order = doc.get_movable_list("order");
    let list = doc.get_list("list");
    let text = doc.get_text("body");
    let letter = char::from(b'a' + value % 4).to_string();
    match kind % 8 {
        0 => order.insert(at % (order.len() + 1), letter).unwrap(),
        1 if !order.is_empty() => order.delete(at % order.len(), 1).unwrap(),
        2 if order.len() > 1 => {
            let to = usize::from(value) % order.len();
            order.mov(at % order.len(), to).unwrap();
        }
        3 => list.insert(at % (list.len() + 1), letter).unwrap(),
        4 if !list.is_empty() => list.delete(at % list.len(), 1).unwrap(),
        5 => text.insert(at % (text.len_unicode() + 1), &letter).unwrap(),
        6 if text.len_unicode() > 0 => text.delete(at % text.len_unicode(), 1).unwrap(),
        7 if text.len_unicode() > 0 => {
            let from = at % text.len_unicode();
            text.mark(from..text.len_unicode(), "bold", i64::from(value % 2))
                .unwrap();
        }
        _ => {}
    }
}

proptest! {
    /// `VERSION-008`: after any run of edits, the lists and the text read as
    /// they did, marks included.
    #[test]
    fn any_run_of_edits_goes_back(
        before in prop::collection::vec((0u8..8, 0usize..40, 0u8..8), 0..25),
        since in prop::collection::vec((0u8..8, 0usize..40, 0u8..8), 0..25),
    ) {
        let doc = doc(1);
        doc.get_text("body").insert(0, "start").unwrap();
        before.into_iter().for_each(|e| edit(&doc, e));
        doc.commit();
        let then = doc.state_frontiers();
        since.into_iter().for_each(|e| edit(&doc, e));
        doc.commit();
        back(&doc, &then, None);
        let past = past(&doc, &then);
        prop_assert_eq!(
            doc.get_movable_list("order").get_deep_value(),
            past.get_movable_list("order").get_deep_value()
        );
        prop_assert_eq!(doc.get_list("list").get_deep_value(), past.get_list("list").get_deep_value());
        prop_assert_eq!(doc.get_text("body").to_delta(), past.get_text("body").to_delta());
    }
}
