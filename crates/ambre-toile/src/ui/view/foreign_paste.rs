//! The paste on the bare board, and what the view does with its answers
//! (`toile-clipboard`). The decisions are in [`crate::ui::paste`].

use super::*;
use crate::ui::paste::{self, BoardPaste, PasteStep};

impl ToileView {
    /// Land `paste` at the pointer.
    pub(super) fn paste_on_board(&mut self, paste: BoardPaste) {
        let at = self.cam.screen_to_world() * self.last_pointer;
        match paste {
            BoardPaste::Elements(payload) => {
                self.send_edit(ToileCommand::PasteElements { payload, at });
            }
            BoardPaste::Foreign(content) => {
                let token = self.next_create_token;
                self.next_create_token = token.next();
                let sent = self.send_edit(ToileCommand::PasteForeign {
                    content,
                    at,
                    correlate: Some(token),
                });
                if sent {
                    self.paste_step(PasteStep::Sent(token));
                }
            }
            BoardPaste::Nothing => self.notice_refused_paste(&ToileError::NothingToPaste),
        }
    }

    /// Move the moment after a paste on by `step`.
    pub(super) fn paste_step(&mut self, step: PasteStep<'_>) {
        self.just_pasted = std::mem::take(&mut self.just_pasted).step(step);
    }

    /// Select the note a paste just made (`TOILE-UI-534`).
    pub(super) fn claim_pasted(
        &mut self,
        id: &Id<Element>,
        correlate: Option<ambre_bus::Token<ElementCreation>>,
    ) {
        self.paste_step(PasteStep::Created(id, correlate));
        if self.just_pasted == paste::JustPasted::Note(id.clone()) {
            self.select_landed(vec![id.clone()]);
        }
    }

    /// Select the notes of a split, unless the user selected something else
    /// meanwhile (`TOILE-UI-529`).
    pub(super) fn claim_split(&mut self, notes: Vec<Id<Element>>) {
        if matches!(self.selection.as_slice(), [alone] if notes.first() == Some(alone)) {
            self.select_landed(notes);
        }
    }

    /// Select the copies a duplicate or a paste made, unless the user selected
    /// something else since they asked (`TOILE-UI-548`). The copies then stand
    /// for that selection, so the answer to a second paste takes their place.
    pub(super) fn claim_copies(&mut self, copies: Vec<Id<Element>>) {
        if self.copied_over.as_ref() == Some(&self.selection) {
            self.copied_over = Some(copies.clone());
            self.select_landed(copies);
        }
    }

    /// Select `into` in the place of `from`, after a group or an ungroup
    /// (`TOILE-UI-546`). A selection that holds none of `from` is one the user
    /// made meanwhile, and stands.
    pub(super) fn claim_regrouped(&mut self, from: &[Id<Element>], into: Vec<Id<Element>>) {
        let from: ambre_core::hash::HashSet<&Id<Element>> = from.iter().collect();
        let mut next = self.selection.clone();
        next.retain(|id| !from.contains(id));
        if next.len() == self.selection.len() {
            return;
        }
        next.extend(into);
        self.select_landed(next);
    }

    fn select_landed(&mut self, ids: Vec<Id<Element>>) {
        self.arrows.clear();
        self.selection = ids;
        self.overlay_dirty = true;
    }

    /// Tell the user why a paste or a split landed nothing.
    pub(super) fn notice_refused_paste(&self, error: &ToileError) {
        if let Some(words) = paste::refusal(error) {
            self.notices.publish(ambre_commands::shown(words));
        }
    }
}
