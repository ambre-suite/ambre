//! The writes on a body: what an editor commits, and one change of the look
//! of whole texts (`toile-text-editing`).

use ambre_core::id::{Element, Id};

use crate::logic::body_merge::merge_body;
use crate::logic::command::{ToileError, ToileEvent, ToileOutcome};
use crate::logic::document::{body_marks, style_keys};
use crate::message::{Body, TextEdit};

use super::codec::{body_text_or_seed, kind_of};
use super::names::ElementKey;
use super::{ToileState, write_edits};

impl ToileState {
    /// Write the body of a sticky / text element, or the label of a shape
    /// (`TOILE-309`). The editor hands the body it
    /// opened on and the whole body it closes with. The write merges that
    /// change into the stored body, then writes the merge's edits into its
    /// `LoroText`.
    /// So two authors editing one note each keep the characters they typed
    /// (`TOILE-030`), even when one edit lands while the other's editor is
    /// open (`TOILE-UI-381`). Only the kinds that carry a body hold that
    /// field; a request against any other kind (or a missing element) is a
    /// rejected no-op.
    /// The looks the editor changed merge as the letters do (`TOILE-327`),
    /// and land in the same commit.
    pub(super) fn set_text(&mut self, id: &Id<Element>, base: &Body, typed: &Body) -> ToileOutcome {
        let Some(em) = self.element_map(id) else {
            return self.err_no_element(id);
        };
        if self.lock_over(id).is_locked() {
            return ToileOutcome::display_only(Vec::new());
        }
        // The `"text"` field exists only on the kinds that carry a body,
        // seeded at creation or by the step to version 3. Reject a SetText
        // aimed at any other kind.
        if em.get(ElementKey::Body).is_none() {
            return ToileOutcome::display_only(vec![ToileEvent::Error(
                ToileError::ContentKindMismatch,
            )]);
        }
        let Some(body) = body_text_or_seed(&em) else {
            return ToileOutcome::display_only(Vec::new());
        };
        let stored = body_marks::read(&body);
        let (merged, edits) = merge_body(base, &stored, typed);
        if merged == stored {
            return ToileOutcome::display_only(Vec::new());
        }
        let _ = write_edits(&body, &edits);
        // Even between two plain bodies: a mark outlives its last letter, and
        // a letter typed there takes it.
        let _ = body_marks::write(&body, &merged);
        self.doc.commit();
        self.emit_with_update(vec![self.viewport_event()])
    }

    /// Change one field of the look of each text of `ids`, in one commit
    /// (`TOILE-UI-502`). A group stands for the texts it holds (`TOILE-UI-589`).
    /// An element that carries no body, or is locked, is left as it is.
    pub(super) fn format_text(&mut self, ids: &[Id<Element>], edit: &TextEdit) -> ToileOutcome {
        for id in ids {
            if self.element_map(id).is_none() {
                return self.err_no_element(id);
            }
        }
        let mut touched = false;
        let mut texts = ids.to_vec();
        for id in self.grouped_texts(ids) {
            if !texts.contains(&id) {
                texts.push(id);
            }
        }
        let held = self.under_lock(&texts);
        for (id, em) in texts
            .iter()
            .filter_map(|id| Some((id, self.element_map(id)?)))
        {
            if held.contains(id) || !kind_of(&em).carries_body() {
                continue;
            }
            let held = self.style_read(&em);
            let mut style = held.clone();
            edit.on_element(&mut style);
            if style != held {
                touched |= style_keys::write(&em, &style).is_ok();
            }
            let Some(text) = body_text_or_seed(&em) else {
                continue;
            };
            let held = body_marks::read(&text);
            let mut body = held.clone();
            edit.on_body(&mut body);
            if body != held {
                touched |= body_marks::write(&text, &body).is_ok();
            }
        }
        if !touched {
            return ToileOutcome::display_only(Vec::new());
        }
        self.doc.commit();
        self.emit_with_update(vec![self.viewport_event()])
    }
}

/// The unit tests of this module.
// Host-only: the tests drive two engines and a clock-free undo.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "bodies_tests.rs"]
mod tests;
