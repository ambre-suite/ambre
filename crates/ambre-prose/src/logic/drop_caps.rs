//! The drop cap command: one edit written over every paragraph a selection
//! covers (`features/ambre-spec-prose-drop-caps.md section 3`).

use crate::logic::document;
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::message::{BlockId, DocChar, DropCapEdit};
use ambre_core::index::Pos;

use super::ProseState;

impl ProseState {
    /// Write the fields `edit` names on every block a selection covers, in
    /// one commit (`PROSE-FEAT-382`).
    ///
    /// Only a field whose value differs is written, so a write that changes
    /// nothing exports no delta and leaves no undo step. A distance out of
    /// range refuses the whole command before the first write
    /// (`PROSE-FEAT-381`).
    pub(super) fn set_selection_drop_cap(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        edit: &DropCapEdit,
    ) -> ProseOutcome {
        if edit
            .distance
            .is_some_and(|distance| !crate::message::DropCap::admits(distance))
        {
            return Self::err_write(document::WriteError::Refused(
                document::RefusalCause::DropCapRefused,
            ));
        }
        let blocks = self.block_spans(anchor, focus);
        if blocks.is_empty() {
            return Self::err_bad_range();
        }
        let tree = document::blocks(&self.doc);
        let mut wrote = false;
        for (block, _) in blocks {
            let id = tree_id(block);
            let Some(node) = document::node_of(&tree, &id) else {
                return Self::err_no_block(&id);
            };
            match document::write_drop_cap(&node, edit) {
                Ok(moved) => wrote |= moved,
                Err(e) => return Self::err_write(e),
            }
        }
        if !wrote {
            return ProseOutcome::nothing();
        }
        self.commit_with(Vec::new())
    }
}

/// The unit tests of the `drop_caps` module.
#[cfg(test)]
#[path = "drop_caps_tests.rs"]
mod tests;
