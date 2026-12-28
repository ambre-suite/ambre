//! A selection of blocks moved by one place, or deleted whole
//! (`features/ambre-spec-prose-block-moves.md section 3`).

use ambre_core::index::Pos;
use loro::{LoroTree, TreeID};

use super::ProseState;
use super::lists::parent_of;
use super::outcome::{ProseOutcome, tree_id};
use crate::logic::document;
use crate::message::{BlockId, BlockInit, BlockType, DocChar, MoveStep};

/// The blocks that move together, and the ones on each side of them.
struct Moved {
    /// The blocks that move, in document order.
    blocks: Vec<TreeID>,
    /// The block before them under the same parent, if any.
    before: Option<TreeID>,
    /// The block after them under the same parent, if any.
    after: Option<TreeID>,
}

impl ProseState {
    /// Move the blocks a selection touches past the block before them, or the
    /// one after them, in one commit (`PROSE-192`). Each block keeps its id,
    /// so its comments, its references and the caret go with it. With no
    /// block on that side, nothing is written (`PROSE-193`).
    pub(super) fn move_selection(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        step: MoveStep,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let spans = self.block_spans(anchor, focus);
        let (Some((first, _)), Some((last, _))) = (spans.first(), spans.last()) else {
            return Self::err_bad_range();
        };
        let Some(moved) = moved_blocks(&tree, tree_id(*first), tree_id(*last)) else {
            return ProseOutcome::nothing();
        };
        let past = match step {
            MoveStep::Up => moved.before,
            MoveStep::Down => moved.after,
        };
        let Some(past) = past else {
            return ProseOutcome::nothing();
        };
        let mut blocks = moved.blocks.iter();
        let written = match step {
            MoveStep::Up => blocks.try_for_each(|id| tree.mov_before(*id, past)),
            // The last one first, so each lands before the one moved ahead
            // of it.
            MoveStep::Down => blocks.rev().try_for_each(|id| tree.mov_after(*id, past)),
        };
        match written {
            Ok(()) => self.commit_with(Vec::new()),
            Err(e) => Self::err_write(e),
        }
    }
}

impl ProseState {
    /// Delete the blocks a selection touches, each with the blocks under it,
    /// in one commit (`PROSE-196`). A document left with no block takes an
    /// empty paragraph, so the caret always has a place.
    pub(super) fn delete_blocks(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let spans = self.block_spans(anchor, focus);
        let (Some((first, _)), Some((last, _))) = (spans.first(), spans.last()) else {
            return Self::err_bad_range();
        };
        let Some(gone) = moved_blocks(&tree, tree_id(*first), tree_id(*last)) else {
            return ProseOutcome::nothing();
        };
        for id in &gone.blocks {
            if let Err(e) = document::hide_block(&self.doc, &tree, id) {
                return Self::err_write(e);
            }
        }
        if document::roots(&tree).is_empty() {
            return self.insert_block(None, None, &BlockInit::Paragraph, None);
        }
        self.commit_with(Vec::new())
    }
}

/// The blocks a selection from `first` to `last` moves: the children of the
/// nearest parent both share. A table moves whole, whatever cell holds an end
/// (`PROSE-194`). `None` in a header, a footer or a note, whose one line has
/// no place to go.
fn moved_blocks(tree: &LoroTree, first: TreeID, last: TreeID) -> Option<Moved> {
    let (ups, downs) = (line_of(tree, first), line_of(tree, last));
    // The two lines start at the root. They part where the selection spreads,
    // or end together on the one block that holds both.
    let shared = ups.iter().zip(&downs).take_while(|(a, b)| a == b).count();
    let shared = shared.min(ups.len().min(downs.len()).checked_sub(1)?);
    let parent = shared.checked_sub(1).and_then(|at| ups.get(at)).copied();
    let siblings = match parent {
        Some(parent) => document::children_of(tree, Some(parent)),
        None => document::roots(tree),
    };
    let place = |id: &TreeID| siblings.iter().position(|sibling| sibling == id);
    let (a, b) = (place(ups.get(shared)?)?, place(downs.get(shared)?)?);
    let (from, to) = (a.min(b), a.max(b));
    Some(Moved {
        blocks: siblings.get(from..=to)?.to_vec(),
        before: from.checked_sub(1).and_then(|at| siblings.get(at)).copied(),
        after: to.checked_add(1).and_then(|at| siblings.get(at)).copied(),
    })
}

/// The blocks that hold `id`, from the root to `id` itself, or to the first
/// table on the way.
fn line_of(tree: &LoroTree, id: TreeID) -> Vec<TreeID> {
    let mut line: Vec<TreeID> =
        std::iter::successors(Some(id), |held| parent_of(tree, held)).collect();
    line.reverse();
    let table = line
        .iter()
        .position(|held| document::block_type_of(tree, held) == Some(BlockType::Table));
    if let Some(table) = table {
        line.truncate(table.saturating_add(1));
    }
    line
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "block_moves_tests.rs"]
mod tests;
