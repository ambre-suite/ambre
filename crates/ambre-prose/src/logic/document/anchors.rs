//! The anchors a body holds: a footnote call and a cross reference, each
//! on its carrier character.

use super::containers::{blocks_read, get_block_text};
use super::tree::{Live, block_type_of, live_children, live_roots};
use crate::logic::Roots;
use crate::message::{BlockType, DocChar};
use ambre_core::Count;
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

/// Whether a body keeps `c` when a typed, pasted or imported text brings
/// it. A control character is dropped, and the tab is the one kept: the
/// layout carries it to a stop (`PROSE-FEAT-341`).
#[must_use]
pub fn body_keeps(c: char) -> bool {
    c == '\t' || !c.is_control()
}

/// Every live block, in document order: the depth-first pre-order walk of the
/// tree, which is the document flow. The bands are left out.
#[must_use]
pub(crate) fn flow(tree: &LoroTree) -> Vec<TreeID> {
    live_flow(tree).into_iter().map(Live::id).collect()
}

/// The blocks of [`flow`], each with the proof of the walk that reached it.
/// The walk keeps a stack of its own, whatever the depth (`PROSE-140`).
#[must_use]
pub(crate) fn live_flow(tree: &LoroTree) -> Vec<Live> {
    let mut order = Vec::new();
    let mut stack = live_roots(tree);
    stack.reverse();
    while let Some(block) = stack.pop() {
        order.push(block);
        let mut children = live_children(tree, Some(block));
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

/// The most anchors of one kind a read yields. A peer marks the characters,
/// and each anchor copies the value of its mark (`PROSE-154`, audit `W453`).
pub(crate) const MAX_ANCHORS: Count<Anchors> = Count::<Anchors>::new(16_384);

/// The anchors one read of a body yields.
pub(crate) enum Anchors {}

impl ambre_core::NarrowCount for Anchors {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Anchors");
}

/// Every carrier character carrying the mark `root`, in document order, with
/// its value as `parse` reads it. The mark is a footnote call or a cross
/// reference, whose key is its root alone. A value `parse` refuses names
/// nothing, and its character is left out. A marked character that is not
/// a [`CARRIER`] is no anchor. The read stops at [`MAX_ANCHORS`], so a peer
/// that marks a long run pays one anchor per carrier at most (`PROSE-154`).
/// A document without the tree holds no anchor, and the read attaches
/// nothing (`PROSE-142`).
#[must_use]
pub(crate) fn anchors<V: Clone>(
    document: &LoroDoc,
    roots: &Roots,
    root: crate::logic::document::mark::MarkRoot,
    parse: impl Fn(&str) -> Option<V>,
) -> Vec<Anchor<V>> {
    let key = root.as_str();
    let Some(tree) = blocks_read(document, roots) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for block in live_flow(&tree) {
        if !block_type_of(&tree, &block).is_some_and(BlockType::has_body) {
            continue;
        }
        let id = block.id();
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
                let carriers = Span::<DocChar>::from_len(offset, length)
                    .into_iter()
                    .zip(insert.chars())
                    .filter(|&(_, c)| c == CARRIER);
                for (at, _) in carriers {
                    if Count::<Anchors>::of(out.len()) >= MAX_ANCHORS {
                        return out;
                    }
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
