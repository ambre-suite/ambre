//! Auto-layout spec register for [`ToileState`](super::ToileState)
//! (`toile-auto-layout`). A frame can carry an [`AutoLayout`] spec so its
//! children are positioned by the pure `solve_layout` solver
//! ([`crate::logic::autolayout`]) rather than by absolute coordinates.
//!
//! The **spec is CRDT**: one key per field in the map of the frame, so two
//! peers that change two fields keep both (`TOILE-FEAT-009`). The **solved
//! positions are derived on render, never persisted**. Persisting them would be
//! redundant derived state that could desync from the spec, exactly like
//! connector routing (`toile-connectors`).

use crate::logic::autolayout::AutoLayout;
use crate::logic::command::{ToileError, ToileEvent, ToileOutcome};
use ambre_core::id::{Element, Frame, Id};

use super::ToileState;
use super::codec::has_type;
use crate::logic::document::layout_keys;
use crate::logic::document::values::ElementKind;

impl ToileState {
    /// Set (or clear, with `None`) a frame's auto-layout spec, as one undo item.
    /// A missing element or a non-frame element is a rejected no-op, mirroring
    /// `edit_notes` / `set_text`'s kind guard. A write that changes nothing
    /// produces neither a commit nor a delta.
    pub(super) fn set_auto_layout(
        &mut self,
        frame: &Id<Frame>,
        layout: Option<AutoLayout>,
    ) -> ToileOutcome {
        let element = Id::<Element>::from(frame.clone());
        let Some(em) = self.element_map(&element) else {
            return self.err_no_element(&element);
        };
        // Only a frame carries an auto-layout spec. A group also has `children`,
        // so the guard is on the concrete `type`, not on membership.
        if !has_type(&em, ElementKind::Frame) {
            return ToileOutcome::display_only(vec![ToileEvent::Error(
                ToileError::ContentKindMismatch,
            )]);
        }

        let before = self.doc.oplog_vv();
        if let Err(e) = layout_keys::write(&em, layout.as_ref()) {
            tracing::warn!("Toile: a layout rule was not written: {e}");
        }
        self.doc.commit();
        // A rule already stored writes nothing (`TOILE-FEAT-052`).
        if self.doc.oplog_vv() == before {
            return ToileOutcome::display_only(Vec::new());
        }
        // No dedicated event: the solved positions are re-derived on the next
        // viewport pass (Phase 1/2 wiring). A layout edit repaints via the
        // ordinary viewport event.
        self.emit_with_update(vec![self.viewport_event()])
    }

    /// The current auto-layout spec of `frame`, or `None` if it has none / is not
    /// a frame / does not exist. Test / derivation accessor.
    pub fn auto_layout(&self, frame: &Id<Frame>) -> Option<AutoLayout> {
        let em = self.element_map(&frame.clone().into())?;
        layout_keys::read(&em)
    }
}
