//! A page break and a section break set at the caret
//! (`features/ambre-spec-prose-sections.md section 3`).
//!
//! A break parts the text where the caret stands, as Enter does. It lands at
//! the root of the body, since a break in a cell or a list opens no page
//! (`PROSE-181`).

use ambre_core::index::{Len, Pos, Span};
use loro::TreeID;

use super::ProseState;
use super::document;
use super::outcome::{ProseOutcome, block_id};
use super::text::{marked_runs, write_runs};
use crate::message::{BlockInit, BlockType, BreakKind, DocChar, ProseEvent};

/// Whether a caret stands in a block of this type.
fn holds_text(block_type: Option<BlockType>) -> bool {
    matches!(
        block_type,
        Some(
            BlockType::Paragraph | BlockType::Heading | BlockType::ListItem | BlockType::CodeBlock
        )
    )
}

impl ProseState {
    /// Set a break at `pos` of the block `id`, and put the caret at the start
    /// of the text after it (`PROSE-FEAT-554`).
    ///
    /// At the start of a text the break goes before it, and an empty line goes
    /// with the caret. Inside a text the break parts it. At its end, and out
    /// of a cell or a nested item, the break goes after the block of the body.
    pub(super) fn insert_break(
        &mut self,
        id: &TreeID,
        pos: Pos<DocChar>,
        kind: BreakKind,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        if document::node_of(&tree, id).is_none() {
            return Self::err_no_block(id);
        }
        let Some(root) = document::body_root(&tree, *id) else {
            return Self::err_no_block(id);
        };
        if document::is_aside(&tree, &root) {
            return Self::err_nesting();
        }
        let body = (root == *id).then(|| self.body_of(id)).flatten();
        let end = body.as_ref().map_or(Pos::ZERO, |body| {
            Len::<DocChar>::of(body.len_unicode()).as_end()
        });
        if body.is_some() && pos > end {
            return Self::err_bad_range();
        }
        let block_type = match kind {
            BreakKind::Page => BlockType::PageBreak,
            BreakKind::Section => BlockType::SectionBreak,
        };
        let Some(break_id) = document::create_block(&self.doc, None, block_type) else {
            return Self::err_write(document::WriteError::Refused(
                document::RefusalCause::TreeRefusedBlock,
            ));
        };
        let landed = match &body {
            Some(_) if pos == Pos::ZERO => tree
                .mov_before(break_id, *id)
                .map(|()| *id)
                .map_err(document::WriteError::from),
            Some(body) if pos < end => tree
                .mov_after(break_id, *id)
                .map_err(document::WriteError::from)
                .and_then(|()| self.part_text(id, body, Span::<DocChar>::new(pos, end), &break_id)),
            _ => tree
                .mov_after(break_id, root)
                .map_err(document::WriteError::from)
                .and_then(|()| self.text_after(&break_id)),
        };
        let init = match kind {
            BreakKind::Page => BlockInit::PageBreak,
            BreakKind::Section => BlockInit::SectionBreak,
        };
        let caret = match landed.and_then(|caret| self.write_init(&break_id, &init).map(|()| caret))
        {
            Ok(caret) => caret,
            Err(e) => return Self::err_write(e),
        };
        self.commit_with(vec![ProseEvent::CaretPlaced {
            block: block_id(caret),
            offset: Pos::ZERO,
        }])
    }

    /// Move the text of `tail` out of the block `id`, into a new block of its
    /// type after the break.
    fn part_text(
        &self,
        id: &TreeID,
        body: &loro::LoroText,
        tail: Span<DocChar>,
        break_id: &TreeID,
    ) -> Result<TreeID, document::WriteError> {
        let refused = document::WriteError::Refused(document::RefusalCause::TreeRefusedBlock);
        let tree = document::blocks(&self.doc);
        let runs = marked_runs(body, tail);
        let new_block = document::block_type_of(&tree, id)
            .and_then(|block_type| document::create_block(&self.doc, None, block_type))
            .ok_or(refused)?;
        tree.mov_after(new_block, *break_id)?;
        self.carry_style(id, &new_block)?;
        body.delete(
            tail.start.to_usize(),
            tail.end.len_from(tail.start).to_usize(),
        )?;
        write_runs(
            &document::get_block_text(&self.doc, &new_block),
            Pos::<DocChar>::ZERO,
            &runs,
        )?;
        Ok(new_block)
    }

    /// The text the caret goes to after the break: the next block of the body
    /// when it holds one, else a new paragraph.
    fn text_after(&self, break_id: &TreeID) -> Result<TreeID, document::WriteError> {
        let tree = document::blocks(&self.doc);
        let next = document::roots(&tree)
            .into_iter()
            .skip_while(|root| root != break_id)
            .skip(1)
            .find(|root| !document::is_aside(&tree, root));
        if let Some(next) = next.filter(|next| holds_text(document::block_type_of(&tree, next))) {
            return Ok(next);
        }
        let new_block = document::create_block(&self.doc, None, BlockType::Paragraph).ok_or(
            document::WriteError::Refused(document::RefusalCause::TreeRefusedBlock),
        )?;
        tree.mov_after(new_block, *break_id)?;
        Ok(new_block)
    }
}

/// The tests of the two breaks: where each lands, and its undo.
#[cfg(test)]
#[path = "breaks_tests.rs"]
mod tests;
