//! The close of each command: the undo and redo steps, and the repair of
//! the root block the tree is never without. It also holds the commit that
//! turns a change into its outcome (`features/ambre-spec-prose-engine.md`).

use super::state::ProseState;
use super::{catchup, history};
use crate::logic::document;
use crate::logic::outcome::{ProseOutcome, block_id};
use crate::message::BlockType;
use crate::message::{ProseError, ProseEvent, ProseRefusal, RefusedAction};
use ambre_core::HistoryStep;
use loro::{ExportMode, TreeID};

impl ProseState {
    // -- undo and redo -----------------------------------------------------

    /// One undo or one redo step. It commits the inverse operations under the
    /// replay origin, so they record no step, and the delta they produce is
    /// broadcast like any other mutation.
    pub(super) fn apply_history(&mut self, step: HistoryStep) -> ProseOutcome {
        self.doc.commit();
        let before = self.doc.state_frontiers();
        if self.history.write(&self.doc, step) == ambre_crdt::history::Replayed::Nothing {
            return ProseOutcome::nothing();
        }
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Recorded.as_str());
        self.doc.commit();
        self.after_a_step(&before)
    }

    /// Bring the document in order after a step the views drew nothing of, and
    /// answer it. `before` is where the document stood.
    pub(super) fn after_a_step(&mut self, before: &loro::Frontiers) -> ProseOutcome {
        // `regrow_root` leaves its writes to the caller, and the export cursor
        // is about to move past them: an uncommitted repair would never reach a
        // peer. The repair commits under the replay origin too, so it records
        // no step and leaves the redo side whole.
        let mut events = Vec::new();
        if self.may_need_repair() {
            events = self.regrow_root();
            self.doc
                .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Recorded.as_str());
            self.doc.commit();
        }
        if let Some((block, offset)) = history::edit_point(&self.doc, before) {
            events.push(ProseEvent::CaretPlaced { block, offset });
        }
        self.outcome_of(events)
    }

    // -- the root block the tree is never without --------------------------

    /// Whether the writes since the last check may need the tree repaired.
    ///
    /// The repair reads which roots the flow holds and which a peer grew,
    /// empty and childless (`PROSE-094`). A tree move or a write of a key that
    /// decides either may change them. Erased text can only empty a block,
    /// and the repair drops nothing but an empty grown paragraph. Any other
    /// write, such as a style or a mark, skips the walk over the roots, which
    /// reads every root block.
    pub(super) fn may_need_repair(&self) -> bool {
        if self.touched.take_reshaped() {
            return true;
        }
        let erased = self.touched.shrunk();
        let tree = document::blocks(&self.doc);
        erased.iter().any(|block| {
            document::node_of(&tree, block).is_some_and(|node| {
                document::read_bool(&node, document::NodeKey::Regrown) == Some(true)
            })
        })
    }

    /// Keep the tree to exactly the blocks the document asked for, and never
    /// to none (`PROSE-027`, `PROSE-094`).
    ///
    /// Called after each write and each import that [`may_need_repair`], and
    /// at every opening. The write that empties the tree may be a peer's.
    ///
    /// [`may_need_repair`]: Self::may_need_repair
    ///
    /// Loro refuses to raise a tombstone, so a peer that empties the tree grows
    /// a paragraph of its own. Two peers that did so concurrently, and two that
    /// each opened the document with their own scaffolding, therefore merge to
    /// several empty paragraphs. This drops the surplus and keeps the one whose
    /// `TreeID` sorts first. Both halves read only the document, so every peer
    /// reaches the same tree.
    ///
    /// **What it does not repair.** A peer that joins a document whose own grown
    /// paragraph already holds text keeps its empty one. The two are no longer
    /// both empty, and dropping a paragraph a user may have meant to leave
    /// blank is the worse answer. Every peer still reads the same tree.
    ///
    /// The caller commits, so the repair rides the same delta as the write that
    /// caused it.
    pub(super) fn regrow_root(&mut self) -> Vec<ProseEvent> {
        let tree = document::blocks(&self.doc);
        self.drop_doubles(&tree);
        self.regrow_cells(&tree);
        // The first grown paragraph stays, whatever else the tree holds: it is
        // the block a document that has nothing else is never without
        // (`PROSE-027`). Only the peers that grew one too many lose theirs.
        for id in document::grown_empty_roots(&self.doc, &tree)
            .into_iter()
            .skip(1)
        {
            if let Err(e) = tree.delete(id) {
                tracing::warn!("Prose: the tree refused to drop a grown paragraph: {e:?}");
            }
        }
        if !document::roots(&tree).is_empty() {
            return Vec::new();
        }
        if document::grow_root(&self.doc).is_none() {
            return vec![ProseEvent::Error(ProseError::new(
                RefusedAction::KeepingBlock,
                ProseRefusal::WriteFailed,
            ))];
        }
        Vec::new()
    }

    /// Keep one block of those written in the place of one gone block
    /// (`PROSE-201`): the one whose `TreeID` sorts first. The groups nearest
    /// the root go first, so a block that leaves takes its own subtree with it
    /// before that subtree is read.
    fn drop_doubles(&self, tree: &loro::LoroTree) {
        let mut groups: std::collections::BTreeMap<TreeID, Vec<TreeID>> = Default::default();
        for block in self.touched.replaced() {
            if let Some(identity) = document::replaced(tree, block) {
                groups.entry(identity).or_default().push(block);
            }
        }
        let depth = |block: &TreeID| {
            let (mut block, mut depth) = (*block, 0_usize);
            while let Some(loro::TreeParentId::Node(parent)) = tree.parent(block) {
                (block, depth) = (parent, depth + 1);
            }
            depth
        };
        let mut groups: Vec<(usize, Vec<TreeID>)> = groups
            .into_values()
            .filter(|blocks| blocks.len() > 1)
            .map(|blocks| (blocks.iter().map(depth).min().unwrap_or(0), blocks))
            .collect();
        groups.sort_by_key(|(depth, _)| *depth);
        for (_, mut blocks) in groups {
            blocks.retain(|block| document::node_of(tree, block).is_some());
            blocks.sort_unstable();
            for block in blocks.into_iter().skip(1) {
                if let Err(e) = tree.delete(block) {
                    tracing::warn!("Prose: the tree refused to drop a second block: {e:?}");
                }
            }
        }
    }

    /// Give a paragraph to each cell that holds none, by the rule of the root
    /// (`PROSE-FEAT-490`). A caret stands in a paragraph, so such a cell
    /// would take no letter. Two peers can empty a cell between them, each
    /// one taking a paragraph the other left.
    fn regrow_cells(&self, tree: &loro::LoroTree) {
        let is = |id: &TreeID, kind| document::block_type_of(tree, id) == Some(kind);
        let cells = document::roots(tree)
            .into_iter()
            .filter(|id| is(id, BlockType::Table))
            .flat_map(|table| document::children_of(tree, Some(table)))
            .flat_map(|row| document::children_of(tree, Some(row)))
            .filter(|id| is(id, BlockType::TableCell));
        for cell in cells {
            let held = document::children_of(tree, Some(cell));
            if held.is_empty() {
                if document::grow(&self.doc, Some(cell)).is_none() {
                    tracing::warn!("Prose: the tree refused a paragraph to an empty cell");
                }
            } else if held.len() > 1 {
                for id in document::grown_empty(&self.doc, tree, held)
                    .into_iter()
                    .skip(1)
                {
                    if let Err(e) = tree.delete(id) {
                        tracing::warn!("Prose: the tree refused to drop a grown paragraph: {e:?}");
                    }
                }
            }
        }
    }

    // -- outcome plumbing --------------------------------------------------

    /// Commit the command's writes, re-grow the tree if the command emptied it,
    /// and wrap the delta into the outcome.
    ///
    /// Every mutating handler ends here, so the confirmed-change event carries
    /// the bytes that were exported and never a re-export (`PROSE-023`).
    pub(super) fn commit_with(&mut self, mut display: Vec<ProseEvent>) -> ProseOutcome {
        self.doc.commit();
        // The anchor cache follows the edit in a commit of its own, out of the
        // undo stack. An undo takes the edit back, and the next commit
        // re-reads the mark (`PROSE-FEAT-076`).
        if self.refresh_anchors() {
            self.doc
                .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Comment.as_str());
            self.doc.commit();
        }
        // Typed text grows a block and never empties one. A write of a style
        // or a mark moves no root. Either skips the walk over the roots.
        if self.may_need_repair() {
            display.extend(self.regrow_root());
            self.doc.commit();
        }
        self.outcome_of(display)
    }

    /// Commit the command's writes, then answer the event `read` builds.
    ///
    /// An author is known once the write is committed. A list read before
    /// the commit misses what the command just wrote (`PROSE-FEAT-502`).
    pub(super) fn commit_then(&mut self, read: impl FnOnce(&Self) -> ProseEvent) -> ProseOutcome {
        let mut outcome = self.commit_with(Vec::new());
        outcome.display.push(read(self));
        outcome
    }

    /// The outcome of a committed change: the delta it exports, first in
    /// `display`, then the moves of the text, then those of the peers' carets.
    fn outcome_of(&mut self, mut display: Vec<ProseEvent>) -> ProseOutcome {
        let update = self.flush_delta();
        if let Some(delta) = update.clone() {
            display.insert(
                0,
                ProseEvent::DocUpdated {
                    payload: ambre_core::LoroPayload::Delta(delta),
                },
            );
        }
        // The view drew none of it, and shifts its caret and its draft by it.
        // Left for the next edit, it would shift the caret away from the text
        // typed there (`PROSE-UI-182`).
        if let Some(moved) = self.text_changed(catchup::ChangeSource::Command, None) {
            display.insert(usize::from(update.is_some()), moved);
            self.follow_peers(&mut display);
        }
        ProseOutcome {
            display,
            update,
            ephemeral: None,
        }
    }

    /// What the text did since the last answer, for the view that follows it
    /// (`PROSE-UI-028`). `None` when the change touched no text and deleted
    /// no block. `source` tells a command's change, which the view may have
    /// drawn, from an import. `before` is the version an import started from:
    /// a paragraph a peer parted or joined is read against it
    /// (`PROSE-UI-584`).
    pub(super) fn text_changed(
        &mut self,
        source: catchup::ChangeSource,
        before: Option<&loro::Frontiers>,
    ) -> Option<ProseEvent> {
        let mut moves = self.touched.take_moves();
        let removed = self.gone(std::mem::take(&mut moves.removed));
        if let Some(before) = before.filter(|_| !removed.is_empty()) {
            self.keep_unseen(before, &mut moves, &removed);
        }
        let edits: Vec<crate::message::TextEdit> = moves
            .edits
            .into_iter()
            .map(|(block, at, delta)| crate::message::TextEdit {
                block_id: block_id(block),
                at,
                delta,
            })
            .collect();
        let edits = crate::logic::document::rebase::joined(edits);
        let steps = match before {
            Some(before) => super::carried::steps(
                &self.doc,
                before,
                edits,
                &super::carried::Turnover {
                    created: &moves.created,
                    shown: &moves.shown,
                    removed: &removed,
                },
            ),
            None => edits.into_iter().map(Into::into).collect(),
        };
        let (origin, seq, acked, edits) = self.catchup.stamp(source, steps);
        if edits.is_empty() && removed.is_empty() {
            return None;
        }
        Some(ProseEvent::TextChanged {
            origin,
            seq,
            acked,
            edits,
            removed: removed.into_iter().map(block_id).collect(),
        })
    }

    /// Move the letters this session wrote in a paragraph a peer hid without
    /// seeing them (`PROSE-UI-598`). `moves` takes what that wrote, so the
    /// view hears one change.
    fn keep_unseen(
        &mut self,
        before: &loro::Frontiers,
        moves: &mut super::touched::TextMoves,
        removed: &[TreeID],
    ) {
        let turnover = super::carried::Turnover {
            created: &moves.created,
            shown: &moves.shown,
            removed,
        };
        let kept = super::unseen::keep(&self.doc, before, &turnover);
        if !kept.is_empty() {
            self.doc.commit();
            moves.edits.extend(self.touched.take_moves().edits);
            self.kept.extend(kept);
        }
    }

    /// The write that put a letter back after an import, for the relay. `None`
    /// when no import made one. The caller sends it at once: the user may type
    /// nothing more (`PROSE-UI-598`).
    #[must_use]
    pub fn take_kept_text(&mut self) -> ProseOutcome {
        if std::mem::take(&mut self.kept).is_empty() {
            return ProseOutcome::nothing();
        }
        let update = self.flush_delta();
        let display = update.clone().map(|delta| ProseEvent::DocUpdated {
            payload: ambre_core::LoroPayload::Delta(delta),
        });
        ProseOutcome {
            display: display.into_iter().collect(),
            update,
            ephemeral: None,
        }
    }

    /// The blocks a change deleted, out of those it reported, with every
    /// block inside them.
    ///
    /// A tree diff reports a delete for a node an import re-creates or
    /// moves, so only a block that is gone now counts. Deleting a table hides
    /// the table alone, and its cells go with it.
    fn gone(&self, reported: Vec<TreeID>) -> Vec<TreeID> {
        let tree = document::blocks(&self.doc);
        let mut out = Vec::new();
        // A set marks each block met. A hidden subtree of n blocks a peer
        // wrote cost n squared through a scan of the list (audit
        // `W456`).
        let mut met: ambre_core::hash::HashSet<TreeID> = ambre_core::hash::HashSet::default();
        let mut stack: Vec<TreeID> = reported
            .into_iter()
            .filter(|id| document::node_of(&tree, id).is_none())
            .collect();
        while let Some(id) = stack.pop() {
            if !met.insert(id) {
                continue;
            }
            out.push(id);
            stack.extend(tree.children(id).unwrap_or_default());
        }
        out.sort_unstable();
        out
    }

    /// Export every operation past the export cursor, and advance the cursor
    /// only when the export succeeded (`PROSE-050`, `PROSE-098`).
    ///
    /// Exporting reads and never writes (`PROSE-052`). A second export from the
    /// same vector yields the same bytes (`PROSE-051`), because the cursor is a
    /// stored version vector rather than a drain. An extra call therefore
    /// cannot truncate the stream. An export that fails leaves the cursor where
    /// it is, so the next flush offers the same range again.
    pub(super) fn flush_delta(&mut self) -> Option<ambre_core::Payload<ambre_core::DeltaBytes>> {
        let current = self.doc.oplog_vv();
        if current == self.last_exported_vv {
            return None;
        }
        // The registry entry alone is no edit: it waits for the first one and
        // travels with it (`AUTHOR-009`).
        if let Some(end) = self.entry_end {
            if current.get(&self.peer.get()) == Some(&end.get()) {
                return None;
            }
            self.entry_end = None;
        }
        match self.doc.export(ExportMode::updates(&self.last_exported_vv)) {
            Ok(delta) => {
                self.last_exported_vv = current;
                (!delta.is_empty())
                    .then_some(ambre_core::Payload::<ambre_core::DeltaBytes>::new(delta))
            }
            Err(e) => {
                tracing::error!("Prose: the export failed, the range is kept: {e:?}");
                None
            }
        }
    }

    /// Take the export cursor past everything the document now holds, keeping
    /// this peer's own counter where it was.
    ///
    /// The imported operations are not ours to broadcast. The cursor must clear
    /// them, or the next local edit sends a peer its own work back. Our own
    /// counter is the exception. A document opens by committing its scaffolding
    /// under a fresh peer id. Swallowing those operations would make the next
    /// local delta depend on operations no other peer holds.
    pub(super) fn absorb_imported(&mut self) {
        // The layout survives a delta: the document reports the blocks it
        // wrote, and the next layout re-measures those alone.
        // A collaborator can bring a mark back, so no orphan is taken on trust.
        self.orphans.clear();
        let ours = self.last_exported_vv.get(&self.peer.get()).copied();
        self.last_exported_vv = self.doc.oplog_vv();
        match ours {
            Some(counter) => {
                self.last_exported_vv.insert(self.peer.get(), counter);
            }
            None => {
                self.last_exported_vv.remove(&self.peer.get());
            }
        }
    }
}
