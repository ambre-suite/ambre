use super::*;
use loro::{ExpandType, ExportMode, StyleConfig, StyleConfigMap};

/// Every value and every container travels.
struct Whole;

impl Rules for Whole {
    fn value(&self, _: Slot<'_>, value: LoroValue, _: &Moved) -> Option<LoroValue> {
        Some(value)
    }
    fn container(&self, _: Slot<'_>, _: &Container) -> Travels {
        Travels::Goes
    }
}

fn doc(peer: u64) -> LoroDoc {
    let doc = LoroDoc::new();
    doc.set_peer_id(peer).unwrap();
    let mut styles = StyleConfigMap::new();
    for key in ["bold", "note"] {
        styles.insert(
            key.into(),
            StyleConfig {
                expand: ExpandType::After,
            },
        );
    }
    doc.config_text_style(styles);
    doc
}

fn copy_of(source: &LoroDoc) -> LoroDoc {
    let target = doc(2);
    replant(source, &target, &Whole).unwrap();
    target.commit();
    target
}

/// `DUP-002`: each kind of container the suite stores reads the same in the
/// copy, a mergeable child, a nested list and overlapping marks included.
#[test]
fn a_copy_reads_as_its_source() {
    let source = doc(1);
    let map = source.get_map("elements");
    let entry = map.insert_container("one", LoroMap::new()).unwrap();
    entry.insert("x", 1.5).unwrap();
    entry.insert("raw", vec![1_u8, 2]).unwrap();
    entry
        .insert_container("children", LoroList::new())
        .unwrap()
        .push("two")
        .unwrap();
    map.ensure_mergeable_map("shared")
        .unwrap()
        .insert("k", true)
        .unwrap();
    let order = source.get_movable_list("order");
    for item in ["a", "b", "c"] {
        order.push(item).unwrap();
    }
    order.mov(2, 0).unwrap();
    let text = source.get_text("body");
    text.insert(0, "One h\u{e9}ros \u{1f642} here").unwrap();
    text.mark(0..6, "bold", true).unwrap();
    text.mark(4..12, "note", "n1").unwrap();
    let replies = source.get_list("replies");
    let reply = replies.push_container(LoroMap::new()).unwrap();
    reply
        .insert_container("text", LoroText::new())
        .unwrap()
        .insert(0, "yes")
        .unwrap();
    source.commit();
    let copy = copy_of(&source);
    assert_eq!(copy.get_deep_value(), source.get_deep_value());
    assert_eq!(copy.get_text("body").to_delta(), text.to_delta());
}

/// `DUP-011`: no deleted text and no session of the source is in the bytes of
/// the copy, where a snapshot of the source holds both.
#[test]
fn a_copy_holds_no_history() {
    let source = doc(1);
    let text = source.get_text("body");
    text.insert(0, "SECRETWORD kept").unwrap();
    source.commit();
    text.delete(0, 11).unwrap();
    source.commit();
    let copy = copy_of(&source);
    let bytes = copy.export(ExportMode::all_updates()).unwrap();
    let holds = |bytes: &[u8]| bytes.windows(10).any(|w| w == b"SECRETWORD");
    assert!(holds(&source.export(ExportMode::all_updates()).unwrap()));
    assert!(!holds(&bytes));
    let peers: Vec<u64> = copy.oplog_vv().keys().copied().collect();
    assert_eq!(peers, [2], "one session wrote the copy");
    assert_eq!(copy.get_text("body").to_string(), "kept");
}

/// `DUP-003`: a node takes a new identifier, and each place that spells the
/// old one follows. Such are a register, a key and the name of a root. A
/// place that names a deleted node is left out.
#[test]
fn what_names_a_node_follows_it() {
    let source = doc(1);
    let tree = source.get_tree("blocks");
    let first = tree.create(None).unwrap();
    let table = tree.create(None).unwrap();
    let cell = tree.create(table).unwrap();
    let gone = tree.create(None).unwrap();
    tree.get_meta(table).unwrap().insert("t", "table").unwrap();
    let merged = tree
        .get_meta(table)
        .unwrap()
        .insert_container("merged", LoroMap::new())
        .unwrap();
    merged.insert(&cell.to_string(), cell.to_string()).unwrap();
    source
        .get_text(format!("t:{first}"))
        .insert(0, "body")
        .unwrap();
    source
        .get_text(format!("t:{gone}"))
        .insert(0, "gone")
        .unwrap();
    source
        .get_map("meta")
        .insert("anchor", first.to_string())
        .unwrap();
    tree.delete(gone).unwrap();
    source.commit();
    let copy = copy_of(&source);
    let grown = copy.get_tree("blocks");
    let roots = grown.roots();
    let [first, table] = roots[..] else {
        panic!("two roots in their order: {roots:?}");
    };
    let cell = grown.children(table).unwrap()[0];
    assert!(roots.iter().all(|node| node.peer == 2));
    assert_eq!(
        copy.get_text(format!("t:{first}")).to_string(),
        "body",
        "the body of a block follows it"
    );
    assert_eq!(
        copy.get_map("meta")
            .get("anchor")
            .unwrap()
            .into_value()
            .unwrap(),
        LoroValue::from(first.to_string())
    );
    let meta = grown.get_meta(table).unwrap().get_deep_value();
    let expected: std::collections::HashMap<String, LoroValue> = [
        ("t".to_owned(), LoroValue::from("table")),
        (
            "merged".to_owned(),
            LoroValue::from(std::collections::HashMap::from([(
                cell.to_string(),
                LoroValue::from(cell.to_string()),
            )])),
        ),
    ]
    .into();
    assert_eq!(meta, LoroValue::from(expected));
    let bytes = copy.export(ExportMode::all_updates()).unwrap();
    assert!(!bytes.windows(4).any(|w| w == b"gone"));
}

/// `DUP-002`: a container the target already holds is filled in place, so the
/// scaffolding both peers of the new document write stays one container.
#[test]
fn the_scaffolding_of_the_target_stays() {
    let source = doc(1);
    let held = source
        .get_map("meta")
        .insert_container("page", LoroMap::new())
        .unwrap();
    held.insert("w", 210).unwrap();
    source.commit();
    let target = doc(2);
    let page = target
        .get_map("meta")
        .insert_container("page", LoroMap::new())
        .unwrap();
    page.insert("old", 1).unwrap();
    target.commit();
    replant(&source, &target, &Whole).unwrap();
    target.commit();
    let now = target.get_map("meta").get("page").unwrap();
    assert_eq!(now.into_container().unwrap().id(), page.id());
    assert_eq!(target.get_deep_value(), source.get_deep_value());
}

/// A rule that names the entry "old" of the root "media" "new".
struct Renamed;

impl Rules for Renamed {
    fn key(&self, at: Slot<'_>) -> Option<String> {
        (at.root == "media" && at.key == "old").then(|| "new".to_owned())
    }
    fn value(&self, _: Slot<'_>, value: LoroValue, _: &Moved) -> Option<LoroValue> {
        Some(value)
    }
    fn container(&self, _: Slot<'_>, _: &Container) -> Travels {
        Travels::Goes
    }
}

/// `DUP-003`: a key an application renames is written under its new name
/// alone, and the same key of another root stays.
#[test]
fn a_key_takes_the_name_its_rule_gives() {
    let source = doc(1);
    for root in ["media", "other"] {
        source.get_map(root).insert("old", root).unwrap();
    }
    source.commit();
    let target = doc(2);
    replant(&source, &target, &Renamed).unwrap();
    target.commit();
    let media = target.get_map("media");
    assert!(media.get("old").is_none());
    assert_eq!(
        media.get("new").unwrap().into_value().unwrap(),
        LoroValue::from("media")
    );
    assert!(target.get_map("other").get("old").is_some());
}

/// `DUP-002`: what a new document holds from its creation and the source
/// lost since, such as its first sheet, is not in the copy.
#[test]
fn a_root_the_source_lost_is_emptied() {
    let source = doc(1);
    source.get_map("cells:kept").insert("a", 1).unwrap();
    source.commit();
    let target = doc(2);
    target.get_map("cells:first").insert("a", 1).unwrap();
    target.get_text("title").insert(0, "Untitled").unwrap();
    target.commit();
    replant(&source, &target, &Whole).unwrap();
    target.commit();
    assert!(target.get_map("cells:first").is_empty());
    assert!(target.get_text("title").is_empty());
    assert_eq!(target.get_map("cells:kept").len(), 1);
}

/// `DUP-008`: the addresses are found at any depth, once each, and a deleted
/// one is not among them.
#[test]
fn the_texts_under_a_key_are_read_at_any_depth() {
    let source = doc(1);
    let map = source.get_map("elements");
    map.insert("hash", "b").unwrap();
    let list = map.insert_container("list", LoroList::new()).unwrap();
    for address in ["a", "b", "gone"] {
        list.push_container(LoroMap::new())
            .unwrap()
            .insert("hash", address)
            .unwrap();
    }
    list.delete(2, 1).unwrap();
    source.commit();
    let found: Vec<String> = texts_under(&source, "hash").into_iter().collect();
    assert_eq!(found, ["a", "b"]);
}
