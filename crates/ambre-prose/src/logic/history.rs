//! Where the caret lands after an undo or a redo
//! (`features/ambre-spec-prose-undo.md section 2`).
//!
//! The edit point is read from the change the step committed, never stored:
//! the caret is this author's view state (`PROSE-UI-074`). The engine reads it
//! because the view holds no document to read it from (`PROSE-UI-001`).

use crate::message::DocChar;
use ambre_core::index::Pos;
use loro::event::Diff;
use loro::{ContainerID, Frontiers, LoroDoc, TextDelta, TreeExternalDiff, TreeID};

use crate::logic::document;
use crate::logic::outcome::block_id;
use crate::logic::tables;
use crate::message::BlockId;
use ambre_core::crdt::CrdtName as _;

/// The block and the code-point offset an undo or a redo just changed, from
/// the diff between `before` and the current state (`PROSE-UI-045`).
///
/// A text edit wins over a structural one. The caret goes to the end of what
/// was put back, or to where text was taken out. A step that only created a
/// block, or showed again a block it had hidden, puts the caret at the start
/// of its first text. `None` when the step touched no
/// live block, which leaves the caret where it was.
pub(super) fn edit_point(
    document: &LoroDoc,
    before: &Frontiers,
) -> Option<(BlockId, Pos<DocChar>)> {
    let after = document.state_frontiers();
    let diff = document.diff(before, &after).ok()?;
    let tree = document::blocks(document);
    let mut created = None;
    for (container, change) in diff.iter() {
        match change {
            Diff::Text(deltas) => {
                let ContainerID::Root { name, .. } = container else {
                    continue;
                };
                let Some(id) = document::parse_body_key(name) else {
                    continue;
                };
                if document::node_of(&tree, &id).is_none() {
                    continue;
                }
                if let Some(offset) = text_point(deltas) {
                    return Some((block_id(id), offset));
                }
            }
            // A redo of an insertion takes the hiding marker off the node the
            // insertion created (`PROSE-134`): the block shows again.
            Diff::Map(delta) if created.is_none() => {
                let ContainerID::Normal { peer, counter, .. } = container else {
                    continue;
                };
                let shown = delta.updated.iter().any(|(key, value)| {
                    AsRef::<str>::as_ref(key) == document::NodeKey::Hidden.as_str()
                        && value.is_none()
                });
                let id = TreeID::new(*peer, *counter);
                if shown && id.associated_meta_container() == *container {
                    created = document::node_of(&tree, &id).map(|_| id);
                }
            }
            Diff::Tree(tree_diff) if created.is_none() => {
                created = tree_diff.diff.iter().find_map(|item| match item.action {
                    TreeExternalDiff::Create { .. } | TreeExternalDiff::Move { .. } => {
                        document::node_of(&tree, &item.target).map(|_| item.target)
                    }
                    TreeExternalDiff::Delete { .. } => None,
                });
            }
            _ => {}
        }
    }
    // A row, a cell or a table holds no text of its own, and a caret on it
    // types nothing. The caret goes to the first text inside.
    created.map(|id| {
        let text = tables::first_text_block(&tree, &id).unwrap_or(id);
        (block_id(text), Pos::<DocChar>::ZERO)
    })
}

/// The offset one text diff leaves the caret at. That is after the first
/// insertion, at the first deletion, or at the start of the first restyled run.
/// A run put back in place of another reads as a deletion, then an insertion
/// at one offset: the caret goes after the insertion.
fn text_point(deltas: &[TextDelta]) -> Option<Pos<DocChar>> {
    let mut at: usize = 0;
    let mut deltas = deltas.iter().peekable();
    while let Some(delta) = deltas.next() {
        match delta {
            TextDelta::Delete { .. } if matches!(deltas.peek(), Some(TextDelta::Insert { .. })) => {
            }
            TextDelta::Retain { retain, attributes } => {
                if attributes.is_some() {
                    return Pos::<DocChar>::from_index(at);
                }
                at = at.saturating_add(*retain);
            }
            TextDelta::Insert { insert, .. } => {
                return Pos::<DocChar>::from_index(at.saturating_add(insert.chars().count()));
            }
            TextDelta::Delete { .. } => return Pos::<DocChar>::from_index(at),
        }
    }
    None
}

/// The unit tests of the `history` module.
#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
