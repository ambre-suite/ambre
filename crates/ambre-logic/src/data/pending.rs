//! The slices of the loop: an import or a conversion a document still holds,
//! resumed one slice per call.

use super::{AppEvent, DocState, Document, Id, LogicState, deck_export};

impl LogicState {
    /// The documents a conversion is still being applied to: a board, a
    /// workbook or a Prose document (`ARCH-030`).
    pub(crate) fn boards_with_pending_work(&self) -> Vec<Id<Document>> {
        self.docs
            .iter()
            .filter(|(_, doc)| state_has_pending_work(&doc.state))
            .map(|(id, _)| *id)
            .collect()
    }

    /// Whether any board still has an import to apply, or a deck export to
    /// record. The loop then comes back without waiting for a message
    /// (`ARCH-030`, `toile-pdf-export`).
    pub(crate) fn has_pending_work(&self) -> bool {
        self.docs.values().any(|doc| {
            !doc.replay.is_empty()
                || doc.deck_export.as_deref().is_some_and(|recording| {
                    deck_export::stage(recording) == deck_export::Stage::Recording
                })
                || state_has_pending_work(&doc.state)
        })
    }

    /// Apply the next slice of a board's running import and fan it out
    /// (`ARCH-030`). A document with nothing running answers nothing.
    pub(crate) fn resume_import(&mut self, document_id: Id<Document>) {
        match self.docs.get_mut(&document_id).map(|d| &mut d.state) {
            Some(DocState::Toile(state)) if state.has_pending_work() => {
                let outcome = state.resume();
                self.dispatch_toile_outcome(document_id, outcome);
            }
            // A sheet's PDF export, one page per pass (`ARCH-030`).
            Some(DocState::Trame(state)) if state.is_printing() => {
                self.run_trame_print(document_id, ambre_trame::PrintPace::Slice);
            }
            // An Excel import, one slice per pass.
            Some(DocState::Trame(state)) if state.has_pending_work() => {
                let outcome = state.resume();
                self.dispatch_trame_outcome(document_id, outcome);
            }
            // A Prose import or export, one slice per pass.
            Some(DocState::Prose(_)) => self.run_prose_conversion(document_id, Pace::Slice),
            _ => {}
        }
    }

    /// Take `pace` of a Prose document's running conversion, and fan it
    /// out. The module call it ends on leaves for the converter thread.
    fn run_prose_conversion(&mut self, document_id: Id<Document>, pace: Pace) {
        let Some(DocState::Prose(state)) = self.docs.get_mut(&document_id).map(|d| &mut d.state)
        else {
            return;
        };
        if !state.has_pending_work() {
            return;
        }
        let outcome = match pace {
            Pace::Slice => state.resume_conversion(),
            Pace::Whole => state.settle_conversion(),
        };
        // A layout measures the whole document, so one per slice would cost
        // the import the square of its length. The view is owed one when the
        // conversion ends, and a page it asks for meanwhile is served.
        let ended = !state.has_pending_work();
        self.dispatch_outcome(
            document_id,
            outcome.display.into_iter().map(AppEvent::Prose).collect(),
            outcome.update,
            outcome.ephemeral,
            Vec::new(),
        );
        // The walk of a text export or the pages of a PDF that ended owe the
        // converter thread their write.
        self.offload_prose_files(document_id);
        if ended {
            self.owe_layout(document_id);
        }
    }

    /// Land a board's running import whole, now (`ARCH-031`). Called
    /// before what reads the board here rather than in the engine: the exports
    /// this thread serves itself, a remote delta, and a close. A remote delta
    /// merged mid-import would also end the import's undo group in Loro.
    ///
    /// A history replay still being imported lands whole first too
    /// (`SYNC-131`).
    pub(crate) fn settle_import(&mut self, document_id: Id<Document>) {
        self.settle_replay(document_id);
        self.settle_board_import(document_id);
    }

    /// Land a board's running import whole, now: [`settle_import`] without
    /// the replay, for the import of one replay slice.
    ///
    /// [`settle_import`]: Self::settle_import
    pub(super) fn settle_board_import(&mut self, document_id: Id<Document>) {
        self.settle_trame_print(document_id);
        match self.docs.get_mut(&document_id).map(|d| &mut d.state) {
            Some(DocState::Toile(state)) if state.has_pending_work() => {
                let outcome = state.settle();
                self.dispatch_toile_outcome(document_id, outcome);
            }
            Some(DocState::Trame(state)) if state.has_pending_work() => {
                let outcome = state.settle();
                self.dispatch_trame_outcome(document_id, outcome);
            }
            Some(DocState::Prose(_)) => self.run_prose_conversion(document_id, Pace::Whole),
            _ => {}
        }
    }
}

/// How much of a Prose document's running conversion one call takes.
#[derive(Clone, Copy)]
enum Pace {
    /// One slice (`ARCH-030`).
    Slice,
    /// Every step left (`ARCH-031`).
    Whole,
}

/// Whether a document's engine holds an import still to apply, or a Prose
/// export still to walk (`ARCH-030`).
fn state_has_pending_work(state: &DocState) -> bool {
    match state {
        DocState::Toile(s) => s.has_pending_work(),
        DocState::Trame(s) => s.has_pending_work(),
        DocState::Prose(s) => s.has_pending_work(),
    }
}
