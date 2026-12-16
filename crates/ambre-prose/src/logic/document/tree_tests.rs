use super::*;
use crate::message::BlockType;

/// The markers checked on this thread since the last call.
fn checks() -> u64 {
    CHECKS.with(|checks| checks.replace(0))
}

/// `PROSE-158`, audit `W455`: two thousand nested blocks, each read by a
/// bare id, cost one check of each block, not one per parent.
/// A hidden block then hides each block under it, and its undo shows them.
#[test]
fn a_read_by_bare_id_checks_each_block_once_per_state() {
    let doc = LoroDoc::new();
    let mut chain = Vec::new();
    let mut parent = None;
    for _ in 0..2_000 {
        parent = create_block(&doc, parent, BlockType::Paragraph);
        chain.extend(parent);
    }
    doc.commit();
    let tree = blocks(&doc);
    checks();
    for id in chain.iter().rev() {
        assert!(node_of(&tree, id).is_some());
    }
    assert!(checks() <= 2_000, "each block is checked once");
    for id in &chain {
        assert!(node_of(&tree, id).is_some());
    }
    assert_eq!(checks(), 0, "a second read of one state checks nothing");

    hide_block(&doc, &tree, &chain[1_000]).expect("the block hides");
    assert!(node_of(&tree, &chain[999]).is_some());
    assert!(node_of(&tree, &chain[1_000]).is_none());
    assert!(node_of(&tree, &chain[1_999]).is_none());
    doc.commit();
    assert!(is_hidden(&tree, &chain[1_500]));
    Fields::new(tree.get_meta(chain[1_000]).expect("the node"))
        .delete(NodeKey::Hidden)
        .expect("the marker goes");
    assert!(!is_hidden(&tree, &chain[1_999]));
}
