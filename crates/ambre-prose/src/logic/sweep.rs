//! The removal for good of a hidden block whose session has ended
//! (`ambre-spec-prose-schema.md` section 2, `PROSE-121`).
//!
//! A deletion hides a block, so the session that hid it can undo it. Once that
//! session has ended, no undo can bring the block back, and the node only
//! weighs on the document. A compaction runs this pass: it deletes every such
//! node from the tree and empties the bodies under it.
//!
//! A session runs when it is this peer's own, or when its user has a session
//! open on the document. The registry names the user behind a PeerID. Every
//! session announces itself once the document is ready and answers each
//! newcomer once, so a silent session is known. It leaves on the relay's word
//! (`PRESENCE-014`). A user's two sessions read as one, so one of them closing
//! may let the other's hidden block go: its undo then brings back nothing.

use loro::{LoroValue, TreeID, ValueOrContainer};

use crate::logic::document;
use crate::logic::outcome::ProseOutcome;
use crate::message::ProseEvent;

use super::ProseState;

impl ProseState {
    /// Remove for good every hidden block whose session has ended, and every
    /// block under it (`PROSE-121`).
    ///
    /// A subtree that still holds a marker of a running session stays whole.
    /// The removal is an ordinary delta of this session, so the next snapshot
    /// folds it in like any other edit.
    pub fn sweep_hidden(&mut self) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let ended: Vec<TreeID> = tree
            .nodes()
            .into_iter()
            .filter(|id| !tree.is_node_deleted(id).unwrap_or(true))
            .filter(|id| {
                self.marker_of(id)
                    .is_some_and(|peer| !self.session_runs(peer))
            })
            .filter(|id| {
                Self::subtree(&tree, *id).iter().all(|node| {
                    self.marker_of(node)
                        .is_none_or(|peer| !self.session_runs(peer))
                })
            })
            .collect();
        if ended.is_empty() {
            return ProseOutcome::nothing();
        }
        for id in ended {
            // An ancestor removed earlier in the loop took this node with it.
            if tree.is_node_deleted(&id).unwrap_or(true) {
                continue;
            }
            for node in Self::subtree(&tree, id) {
                let body = document::get_block_text(&self.doc, &node);
                let len = body.len_unicode();
                if len > 0
                    && let Err(e) = body.delete(0, len)
                {
                    tracing::warn!("Prose: a removed block kept its body: {e:?}");
                }
            }
            if let Err(e) = tree.delete(id) {
                tracing::warn!("Prose: the tree refused to remove a hidden block: {e:?}");
            }
        }
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Sweep.as_str());
        self.doc.commit();
        let update = self.flush_delta();
        let display = update
            .clone()
            .map(|delta| {
                vec![ProseEvent::DocUpdated {
                    payload: ambre_core::LoroPayload::Delta(delta),
                }]
            })
            .unwrap_or_default();
        ProseOutcome {
            display,
            update,
            ephemeral: None,
        }
    }

    /// The PeerID a block's own hiding marker names, or `None` when the block
    /// carries no marker or one that reads as no PeerID.
    fn marker_of(&self, id: &TreeID) -> Option<ambre_core::PeerId> {
        let node = document::Fields::new(document::blocks(&self.doc).get_meta(*id).ok()?);
        match node.get(document::NodeKey::Hidden)? {
            ValueOrContainer::Value(LoroValue::String(peer)) => {
                peer.parse().ok().map(ambre_core::PeerId::new)
            }
            _ => None,
        }
    }

    /// Whether the session behind `peer` runs: it is this one, or the user the
    /// registry names for it has a session open on this document. The rule is
    /// the suite's ([`ambre_crdt::session::session_runs`]).
    fn session_runs(&self, peer: ambre_core::PeerId) -> bool {
        ambre_crdt::session::session_runs(&self.doc, self.peer, peer, |user| self.is_live(user))
    }

    /// The node and every node under it, in no promised order.
    fn subtree(tree: &loro::LoroTree, id: TreeID) -> Vec<TreeID> {
        let mut out = Vec::new();
        let mut stack = vec![id];
        while let Some(node) = stack.pop() {
            out.push(node);
            stack.extend(tree.children(node).unwrap_or_default());
        }
        out
    }
}

/// The unit tests of the `sweep` module.
#[cfg(test)]
#[path = "sweep_tests.rs"]
mod tests;
