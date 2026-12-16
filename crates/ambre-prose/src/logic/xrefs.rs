//! The two cross-reference commands
//! (`features/ambre-spec-prose-cross-references.md`).
//!
//! A reference is written as one carrier character in the block that holds
//! it. Nothing is written at the target (`PROSE-FEAT-135`), and following a
//! reference writes nothing at all (`PROSE-UI-086`).

use ambre_core::index::Pos;
use loro::TreeID;

use crate::message::DocChar;

use crate::logic::document;
use crate::logic::document::xref;
use crate::logic::outcome::{ProseOutcome, block_id};
use crate::message::{CrossRefKind, ProseEvent, ProseRefusal};

use super::ProseState;

impl ProseState {
    /// A reference to `target` at `pos` in `block` (`PROSE-FEAT-134`).
    pub(super) fn insert_cross_ref(
        &mut self,
        block: &TreeID,
        pos: Pos<DocChar>,
        target: &TreeID,
        kind: &CrossRefKind,
    ) -> ProseOutcome {
        if document::node_of(&document::blocks(&self.doc), target).is_none() {
            return Self::err_no_block(target);
        }
        let Some(body) = self.body_of(block) else {
            return Self::err_no_block(block);
        };
        let at = pos;
        if at.to_usize() > body.len_unicode() {
            return Self::err_bad_range();
        }
        let value = xref::encode(*target, kind);
        // A label past the bound would read back as no reference (`PROSE-154`).
        if !value.fits() {
            return Self::err_bad_range();
        }
        let anchor = super::notes::OwnedAnchor::CrossRef(&value);
        if let Err(e) = Self::write_carrier(&body, at, &anchor) {
            return Self::err_write(e);
        }
        let mut outcome = self.commit_with(Vec::new());
        outcome.display.push(self.cross_refs_event());
        outcome
    }

    /// Bring the target of the reference at `pos` in `block` into view
    /// (`PROSE-UI-085`). A broken reference has nowhere to go and says so.
    pub(super) fn follow_cross_ref(&mut self, block: &TreeID, pos: Pos<DocChar>) -> ProseOutcome {
        let found = document::anchors(
            &self.doc,
            &self.roots,
            crate::logic::document::mark::MarkRoot::CrossRef,
            xref::decode,
        )
        .into_iter()
        .find(|anchor| anchor.block == *block && anchor.offset == pos)
        .map(|anchor| anchor.value);
        let Some((target, _)) = found else {
            return ProseOutcome::refused(ProseRefusal::NoCrossRef);
        };
        if document::node_of(&document::blocks(&self.doc), &target).is_none() {
            return Self::err_no_block(&target);
        }
        let page = self
            .paginate(&[])
            .blocks
            .iter()
            .find(|placed| placed.block_id == target)
            .map_or(Pos::<crate::message::Page>::ZERO, |placed| {
                placed.page_start
            });
        ProseOutcome::display_only(vec![ProseEvent::RevealBlock {
            block: block_id(target),
            page,
        }])
    }

    /// Every reference, resolved against the layout on hand.
    pub(super) fn cross_refs_event(&self) -> ProseEvent {
        let layout = self.paginator.as_ref().map(|paginator| paginator.layout());
        ProseEvent::CrossRefsUpdated {
            refs: xref::resolve_all(&self.doc, &self.roots, layout),
        }
    }
}

/// The unit tests of the `xrefs` module.
#[cfg(test)]
#[path = "xrefs_tests.rs"]
mod tests;
