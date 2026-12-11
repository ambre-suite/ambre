use super::*;
use ambre_core::crdt::FoundationRoot;

/// Runs `work` on a stack of 1 MiB, the size the tests of a deep walk use.
fn on_small_stack<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(work)
        .expect("a thread")
        .join()
        .expect("no stack overflow")
}

/// A document past its first operation, with a tree a peer nested ten
/// thousand deep under `name`.
fn deep_tree_under(name: &str) -> LoroDoc {
    let doc = LoroDoc::new();
    let _ = doc.get_map(Root::Header.as_str()).insert("kind", "segment");
    let tree = doc.get_tree(name);
    let mut parent = None;
    for _ in 0..10_000 {
        parent = tree.create(parent).ok();
    }
    doc.commit();
    doc
}

/// `MURMURE-683`: a tree ten thousand deep sits under the name of each map
/// root the check reads. The read stays on a small stack, and the map root
/// the document holds reads whole.
#[test]
fn a_deep_tree_under_each_map_root_name_reads_on_a_small_stack() {
    for name in [
        Root::Header.as_str(),
        FoundationRoot::Meta.as_str(),
        FoundationRoot::Peers.as_str(),
        Root::Threads.as_str(),
    ] {
        let read = on_small_stack(move || {
            let doc = deep_tree_under(name);
            let _ = doc.get_map(name).insert("held", "yes");
            held_root_map(&doc, name)
                .and_then(|map| map.get("held"))
                .and_then(|value| value.into_value().ok())
        });
        assert_eq!(read, Some(LoroValue::from("yes")), "the root {name}");
    }
}

/// `MURMURE-683`: a tree ten thousand deep under the name `messages` leaves
/// the read of the list on a small stack.
#[test]
fn a_deep_tree_under_the_messages_name_reads_on_a_small_stack() {
    let length = on_small_stack(|| {
        let doc = deep_tree_under(Root::Messages.as_str());
        let _ = root_list(&doc, Root::Messages).push("held");
        held_root_list(&doc, Root::Messages).map(|list| list.len())
    });
    assert_eq!(length, Some(1));
}

/// A blank document holds no root, and a read of one attaches none.
#[test]
fn a_blank_document_reads_no_root_and_attaches_none() {
    let doc = LoroDoc::new();
    assert!(held_root_map(&doc, Root::Header.as_str()).is_none());
    assert!(held_root_list(&doc, Root::Messages).is_none());
    assert_eq!(doc.get_deep_value(), LoroDoc::new().get_deep_value());
}
