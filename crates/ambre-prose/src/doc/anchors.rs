//! The anchors a body holds: a footnote call and a cross reference, each
//! on its carrier character.

use super::containers::{blocks_read, get_block_text};
use super::tree::{block_type_of, children_of, roots};
use crate::logic::Roots;
use crate::message::{BlockType, DocChar};
use ambre_core::crdt::CrdtName;
use ambre_core::index::{Pos, Span};
use loro::{LoroDoc, LoroTree, LoroValue, TreeID};

// -----------------------------------------------------------------------------
// Anchors: a footnote call and a cross reference
// -----------------------------------------------------------------------------

/// The character an anchor occupies in a body: a footnote call, a cross
/// reference, a band field. The mark on it says which, and one deletion takes
/// it whole.
pub const CARRIER: char = '\u{fffc}';

/// Every live block, in document order: the depth-first pre-order walk of the
/// tree, which is the document flow. The bands are left out.
#[must_use]
pub(crate) fn flow(tree: &LoroTree) -> Vec<TreeID> {
    let mut order = Vec::new();
    let mut stack = roots(tree);
    stack.reverse();
    while let Some(id) = stack.pop() {
        order.push(id);
        let mut children = children_of(tree, Some(id));
        children.reverse();
        stack.extend(children);
    }
    order
}

/// One character carrying an anchor mark: where it sits and the mark's value,
/// parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Anchor<V> {
    pub block: TreeID,
    /// A count of code points into the block's body.
    pub offset: Pos<DocChar>,
    pub value: V,
}

/// Every character carrying the mark `root`, in document order, with its
/// value as `parse` reads it. The mark is a footnote call or a cross
/// reference, whose key is its root alone. A value `parse` refuses names
/// nothing, and its character is left out. A document without the tree holds
/// no anchor, and the read attaches nothing (`PROSE-142`).
#[must_use]
pub(crate) fn anchors<V: Clone>(
    document: &LoroDoc,
    roots: &Roots,
    root: crate::mark::MarkRoot,
    parse: impl Fn(&str) -> Option<V>,
) -> Vec<Anchor<V>> {
    let key = root.as_str();
    let Some(tree) = blocks_read(document, roots) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for id in flow(&tree) {
        if !block_type_of(&tree, &id).is_some_and(BlockType::has_body) {
            continue;
        }
        let mut offset = Pos::<DocChar>::ZERO;
        for span in get_block_text(document, &id).to_delta() {
            let loro::TextDelta::Insert { insert, attributes } = span else {
                continue;
            };
            let length = ambre_core::char_len(&insert).as_axis::<DocChar>();
            let value = attributes
                .as_ref()
                .and_then(|attributes| attributes.get(key))
                .and_then(|value| match value {
                    LoroValue::String(value) => parse(value),
                    _ => None,
                });
            if let Some(value) = value {
                for at in Span::<DocChar>::from_len(offset, length) {
                    out.push(Anchor {
                        block: id,
                        offset: at,
                        value: value.clone(),
                    });
                }
            }
            offset += length;
        }
    }
    out
}
