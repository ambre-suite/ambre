//! The blocks an edit touched, whoever made it
//! (`features/ambre-spec-prose-pagination.md section 2`).
//!
//! The paginator re-measures only the blocks it is told about (`PROSE-083`).
//! A command knows the block it edits, but an import, an undo or a comment
//! anchor refresh does not say. So the document itself reports what changed.
//! A subscription notes the block behind every container a commit or an import
//! wrote to, and the next layout re-measures those (`PROSE-123`).

use ambre_core::index::{Delta, Len, Pos};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crate::message::DocChar;
use loro::TextDelta;
use loro::event::{ContainerDiff, Diff, DiffEvent};
use loro::{ContainerID, Index, LoroDoc, Subscription, TreeExternalDiff, TreeID, TreeParentId};

use crate::logic::document;
use ambre_core::crdt::CrdtName as _;

type Seen = Arc<Mutex<HashSet<TreeID>>>;
type Moved = Arc<Mutex<TextMoves>>;

/// What the text did since the last command answered: the runs each body
/// gained or lost, and the blocks deleted. The view shifts its draft and its
/// caret by it (`PROSE-UI-028`).
#[derive(Debug, Default)]
pub(crate) struct TextMoves {
    /// A block, where a run starts in the text the runs before it left, and
    /// its signed length in code points.
    pub(crate) edits: Vec<(TreeID, Pos<DocChar>, Delta<DocChar>)>,
    pub(crate) removed: Vec<TreeID>,
    /// The blocks a change created.
    pub(crate) created: Vec<TreeID>,
    /// The blocks an undo showed again. Their text never left them.
    pub(crate) shown: Vec<TreeID>,
}

/// The blocks written to since the last layout took them.
pub(crate) struct Touched {
    seen: Seen,
    moved: Moved,
    /// Set by any change beyond text typed or erased in a body. A tree move, a
    /// map write, a mark set or cleared and a footnote call inserted all set
    /// it. It starts set, since nothing is known of what came before.
    structural: Arc<AtomicBool>,
    /// Set by a change that may leave the flow without its block, or with a
    /// grown paragraph too many (`PROSE-094`). That is a tree move, or a
    /// write of a key that puts a root in or out of the flow or marks it
    /// grown. Erased text is read from the moves instead. It starts set.
    reshaped: Arc<AtomicBool>,
    /// Every block written in the place of a gone one, since the document
    /// opened (`PROSE-201`). It is never drained: a block that shows again may
    /// stand beside another of the same identity.
    replaced: Seen,
    /// Held so the subscription lives as long as the document state.
    _subscription: Subscription,
}

impl Touched {
    /// Tell the view `edits` in the place of the runs noted so far.
    ///
    /// A command that writes letters over letters calls it after its commit.
    /// The document reports a run deleted and another inserted, which would
    /// push the ends of a selection off the text (`PROSE-FEAT-530`).
    pub(crate) fn tell(&self, edits: Vec<(TreeID, Pos<DocChar>, Delta<DocChar>)>) {
        let mut moves = self.moved.lock().unwrap_or_else(PoisonError::into_inner);
        moves.edits = edits;
    }

    /// Start noting what `document` is written, from now on.
    pub(crate) fn watch(document: &LoroDoc) -> Self {
        let seen: Seen = Arc::default();
        let moved: Moved = Arc::default();
        let sink = Arc::clone(&seen);
        let moves = Arc::clone(&moved);
        let structural = Arc::new(AtomicBool::new(true));
        let flag = Arc::clone(&structural);
        let reshaped = Arc::new(AtomicBool::new(true));
        let shape = Arc::clone(&reshaped);
        let replaced: Seen = Arc::default();
        let stands_for = Arc::clone(&replaced);
        let subscription = document.subscribe_root(Arc::new(move |event: DiffEvent<'_>| {
            let mut blocks = sink.lock().unwrap_or_else(PoisonError::into_inner);
            let mut text = moves.lock().unwrap_or_else(PoisonError::into_inner);
            for change in &event.events {
                note(change, &mut blocks);
                record(change, &mut text);
                if !plain_text(change) {
                    flag.store(true, Ordering::Relaxed);
                }
                if let Diff::Map(map) = &change.diff
                    && map
                        .updated
                        .contains_key(document::NodeKey::Replaces.as_str())
                {
                    let mut replaced = stands_for.lock().unwrap_or_else(PoisonError::into_inner);
                    replaced.extend(node_under(change));
                }
                if reshapes(change) {
                    shape.store(true, Ordering::Relaxed);
                }
            }
        }));
        Self {
            seen,
            moved,
            structural,
            reshaped,
            replaced,
            _subscription: subscription,
        }
    }

    /// The blocks written to since the last call, each with its ancestors.
    ///
    /// A table is measured whole, so an edit in one of its cells re-measures
    /// the table: the ancestors carry the edit up to it.
    pub(crate) fn take(&self, document: &LoroDoc) -> Vec<TreeID> {
        let noted: Vec<TreeID> = {
            let mut blocks = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
            blocks.drain().collect()
        };
        if noted.is_empty() {
            return noted;
        }
        let tree = document::blocks(document);
        let mut out: HashSet<TreeID> = HashSet::with_capacity(noted.len());
        for id in noted {
            let mut current = Some(id);
            while let Some(block) = current {
                if !out.insert(block) {
                    break;
                }
                current = match tree.parent(block) {
                    Some(TreeParentId::Node(parent)) => Some(parent),
                    _ => None,
                };
            }
        }
        out.into_iter().collect()
    }
}

impl Touched {
    /// What the text did since the last call.
    pub(crate) fn take_moves(&self) -> TextMoves {
        std::mem::take(&mut *self.moved.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Whether anything but plain body text changed since the last call.
    pub(crate) fn take_structural(&self) -> bool {
        self.structural.swap(false, Ordering::Relaxed)
    }

    /// Whether a change since the last call moved the tree. A write of a key
    /// that puts a root in or out of the flow, or marks it grown, counts.
    pub(crate) fn take_reshaped(&self) -> bool {
        self.reshaped.swap(false, Ordering::Relaxed)
    }

    /// The blocks written in the place of a gone one, as far as this session
    /// saw them written.
    pub(crate) fn replaced(&self) -> Vec<TreeID> {
        let replaced = self.replaced.lock().unwrap_or_else(PoisonError::into_inner);
        replaced.iter().copied().collect()
    }

    /// The blocks whose body lost characters since the moves were last
    /// taken, whatever else changed.
    pub(crate) fn shrunk(&self) -> Vec<TreeID> {
        let moved = self.moved.lock().unwrap_or_else(PoisonError::into_inner);
        moved
            .edits
            .iter()
            .filter(|&&(_, _, delta)| delta < Delta::<DocChar>::ZERO)
            .map(|&(block, _, _)| block)
            .collect()
    }
}

/// Whether one container change may change which roots the flow holds, or
/// which of them a peer grew. A tree move does, and so does a write of the
/// band, note, hidden, grown or type key of a node.
fn reshapes(change: &ContainerDiff<'_>) -> bool {
    match &change.diff {
        Diff::Tree(_) => true,
        Diff::Map(map) => [
            document::NodeKey::Band,
            document::NodeKey::Note,
            document::NodeKey::Hidden,
            document::NodeKey::Regrown,
            document::NodeKey::Replaces,
            document::NodeKey::Type,
        ]
        .iter()
        .any(|key| map.updated.contains_key(key.as_str())),
        _ => false,
    }
}

/// Whether one container change is text typed or erased in a body, and
/// nothing else: no mark set or cleared, and no footnote call inserted.
///
/// Such a change leaves the tree, the settings and the note numbering as they
/// were. It may still have written into a band or a note, which the paginator
/// checks against the blocks it names.
fn plain_text(change: &ContainerDiff<'_>) -> bool {
    let Diff::Text(delta) = &change.diff else {
        return false;
    };
    let ContainerID::Root { name, .. } = change.target else {
        return false;
    };
    if document::parse_body_key(name).is_none() {
        return false;
    }
    delta.iter().all(|item| match item {
        TextDelta::Retain { attributes, .. } => attributes.as_ref().is_none_or(|a| a.is_empty()),
        TextDelta::Insert { attributes, .. } => attributes.as_ref().is_none_or(|a| {
            !a.contains_key(crate::logic::document::mark::MarkRoot::Footnote.as_str())
        }),
        TextDelta::Delete { .. } => true,
    })
}

/// The runs a body text gained or lost, and the blocks a change deleted or
/// hid: a candidate the caller checks against the tree.
fn record(change: &ContainerDiff<'_>, moves: &mut TextMoves) {
    match &change.diff {
        Diff::Text(delta) => {
            let ContainerID::Root { name, .. } = change.target else {
                return;
            };
            let Some(block) = document::parse_body_key(name) else {
                return;
            };
            // The walk counts positions in the text as the runs before
            // leave it, so each run reads after the previous one.
            let mut at = Pos::<DocChar>::ZERO;
            for item in delta {
                match item {
                    TextDelta::Retain { retain, .. } => {
                        at += Len::<DocChar>::of(*retain);
                    }
                    TextDelta::Insert { insert, .. } => {
                        let len = ambre_core::char_len(insert).as_axis::<DocChar>();
                        moves
                            .edits
                            .push((block, at, Delta::<DocChar>::from_len(len)));
                        at += len;
                    }
                    TextDelta::Delete { delete } => {
                        let len = Len::<DocChar>::of(*delete);
                        moves
                            .edits
                            .push((block, at, Delta::<DocChar>::from_len(len).reversed()));
                    }
                }
            }
        }
        Diff::Tree(tree) => {
            for item in &tree.diff {
                match item.action {
                    TreeExternalDiff::Delete { .. } => moves.removed.push(item.target),
                    TreeExternalDiff::Create { .. } => moves.created.push(item.target),
                    TreeExternalDiff::Move { .. } => {}
                }
            }
        }
        // Deleting a block hides it: its node map gains the marker. An undo
        // that shows it again takes the marker off.
        Diff::Map(map) if map.updated.contains_key(document::NodeKey::Hidden.as_str()) => {
            let owner = node_under(change);
            let shown = map.updated.get(document::NodeKey::Hidden.as_str());
            if matches!(shown, Some(None)) {
                moves.shown.extend(owner);
            } else {
                moves.removed.extend(owner);
            }
        }
        _ => {}
    }
}

/// The node whose map one container change sits under.
fn node_under(change: &ContainerDiff<'_>) -> Option<TreeID> {
    change.path.iter().rev().find_map(|(_, index)| match index {
        Index::Node(id) => Some(*id),
        _ => None,
    })
}

/// The block one container change belongs to. A body text names it in its
/// key, and a node's own map sits under it in the path. A tree change names
/// the block it moved, with both its parents.
fn note(change: &ContainerDiff<'_>, blocks: &mut HashSet<TreeID>) {
    if let ContainerID::Root { name, .. } = change.target
        && let Some(id) = document::parse_body_key(name)
    {
        blocks.insert(id);
        return;
    }
    if let Diff::Tree(tree) = &change.diff {
        for item in &tree.diff {
            blocks.insert(item.target);
            let parents = match &item.action {
                TreeExternalDiff::Create { parent, .. } => [Some(*parent), None],
                TreeExternalDiff::Move {
                    parent, old_parent, ..
                } => [Some(*parent), Some(*old_parent)],
                TreeExternalDiff::Delete { old_parent, .. } => [Some(*old_parent), None],
            };
            for parent in parents.into_iter().flatten() {
                if let TreeParentId::Node(parent) = parent {
                    blocks.insert(parent);
                }
            }
        }
        return;
    }
    if let Some(id) = node_under(change) {
        blocks.insert(id);
    }
}
