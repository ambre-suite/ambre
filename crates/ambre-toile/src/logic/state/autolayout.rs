//! Auto-layout spec register for [`ToileState`](super::ToileState)
//! (`toile-auto-layout`). A frame can carry an [`AutoLayout`] spec so its
//! children are positioned by the pure `solve_layout` solver
//! ([`crate::logic::autolayout`]) rather than by absolute coordinates.
//!
//! The **spec is CRDT**: one key per field in the map of the frame, so two
//! peers that change two fields keep both (`TOILE-FEAT-009`). The **solved
//! positions are derived in `layout_solve`, never persisted**. Persisting them would be
//! redundant derived state that could desync from the spec, exactly like
//! connector routing (`toile-connectors`).

use crate::logic::autolayout::{AutoLayout, Sizing};
use crate::logic::command::{ToileError, ToileEvent, ToileOutcome};
use crate::message::LayoutEdit;
use ambre_core::id::{Element, Frame, Id};

use super::ToileState;
use super::codec::{has_type, store_size};
use crate::logic::document::layout_keys;
use crate::logic::document::values::ElementKind;

impl ToileState {
    /// Change one field of the rule of `frame`. A peer that changed another
    /// field meanwhile keeps its change. The edit starts from the rule the
    /// board holds, not from the one the surface showed (`CHROME-688`).
    pub(super) fn edit_layout(&mut self, frame: &Id<Element>, edit: LayoutEdit) -> ToileOutcome {
        let rule = edit.over(self.rules.get(frame).copied());
        self.set_auto_layout(frame, rule)
    }

    /// Set (or clear, with `None`) a frame's auto-layout spec, as one undo item.
    /// A missing element or a non-frame element is a rejected no-op, mirroring
    /// `edit_notes` / `set_text`'s kind guard. A write that changes nothing
    /// produces neither a commit nor a delta.
    pub(super) fn set_auto_layout(
        &mut self,
        element: &Id<Element>,
        layout: Option<AutoLayout>,
    ) -> ToileOutcome {
        let Some(em) = self.element_map(element) else {
            return self.err_no_element(element);
        };
        // Only a frame carries an auto-layout spec. A group also has `children`,
        // so the guard is on the concrete `type`, not on membership.
        if !has_type(&em, ElementKind::Frame) {
            return ToileOutcome::display_only(vec![ToileEvent::Error(
                ToileError::ContentKindMismatch,
            )]);
        }

        if self.lock_over(element).is_locked() {
            return ToileOutcome::display_only(Vec::new());
        }

        let before = self.doc.oplog_vv();
        let held = self.rules.get(element).copied();
        match (held, layout) {
            // The rule takes the elements in the order the user reads them.
            (None, Some(new)) => self.order_as_read(element, new.direction),
            // Each element stays where the user sees it.
            (Some(_), None) => self.store_solved(element),
            (Some(old), Some(new)) if old.sizing == Sizing::Hug && new.sizing != Sizing::Hug => {
                store_size(&em, self.drawn_box(element, &em).size());
            }
            _ => {}
        }
        if let Err(e) = layout_keys::write(&em, layout.as_ref()) {
            tracing::warn!("Toile: a layout rule was not written: {e}");
        }
        self.doc.commit();
        // A rule already stored writes nothing (`TOILE-FEAT-052`).
        if self.doc.oplog_vv() == before {
            return ToileOutcome::display_only(Vec::new());
        }
        self.note_rule(element);
        self.settle_layouts();
        self.emit_with_update(vec![self.viewport_event()])
    }

    /// Give `frame` a whole rule, as a command does. Test helper: a surface
    /// writes one field at a time.
    #[cfg(test)]
    pub(crate) fn lay_out(
        &mut self,
        frame: &Id<Frame>,
        layout: Option<AutoLayout>,
    ) -> ToileOutcome {
        let outcome = self.set_auto_layout(&frame.clone().into(), layout);
        self.forget_touched();
        self.announce_write(outcome)
    }

    /// The current auto-layout spec of `frame`, or `None` if it has none / is not
    /// a frame / does not exist. Test / derivation accessor.
    pub fn auto_layout(&self, frame: &Id<Frame>) -> Option<AutoLayout> {
        let em = self.element_map(&frame.clone().into())?;
        layout_keys::read(&em)
    }
}
