//! The versions a workbook keeps (`ambre-spec-versions.md`): the state an old
//! one opens in, and the restore.

use ambre_core::crdt::{CrdtName as _, FoundationRoot};
use ambre_core::schema::SchemaError;
use ambre_core::{DeltaBytes, HistoryStep, LoroPayloadRef, Payload, SnapshotBytes};
use ambre_crdt::replant::{Moved, Rules, Slot, Travels};
use ambre_crdt::rewind::rewind_as_a_step;
use loro::{Container, LoroDoc, LoroResult, LoroValue};

use super::TrameState;
use super::document::schema::{self, SheetContainer, SheetRoot};
use super::document::{ListAxis, axis_list};
use super::pivot::After;
use super::remote::LocalNote;
use super::sync::MergeOrigin;
use crate::logic::TrameOutcome;

/// What a restore leaves as the workbook holds it now.
struct Restored;

impl Rules for Restored {
    fn value(&self, at: Slot<'_>, value: LoroValue, _: &Moved) -> Option<LoroValue> {
        // Both states are under the version of this build.
        let version = at.root == FoundationRoot::Meta.as_str()
            && at.key == ambre_core::schema::MetaKey::SchemaVersion.as_str();
        (!version).then_some(value)
    }

    fn container(&self, at: Slot<'_>, _: &Container) -> Travels {
        let foundation = [FoundationRoot::Peers, FoundationRoot::Versions]
            .iter()
            .any(|root| at.root == root.as_str());
        // The comments stay (`VERSION-009`), and the record of the lines ever
        // written only grows (`TRAME-271`).
        let stays = SheetContainer::parse(at.root).is_some_and(|(root, _)| {
            root == SheetRoot::Comments || axis_list(root) == Some(ListAxis::Generations)
        });
        if foundation || stays {
            Travels::Stays
        } else {
            Travels::Goes
        }
    }
}

impl TrameState {
    /// The workbook `payload` holds, in a state no peer writes. It takes no
    /// scaffolding first: a state with no history lands in an empty document
    /// alone.
    ///
    /// # Errors
    /// Bytes this build cannot read, or a workbook a newer one wrote.
    pub fn over(payload: &Payload<SnapshotBytes>) -> Result<Self, SchemaError> {
        let gated = schema::gate_version(payload)?;
        let doc = LoroDoc::new();
        doc.import(gated.as_bytes())
            .map_err(|_| SchemaError::PayloadRejected)?;
        let mut state = Self::assemble(doc);
        state.import_and_reseed(LoroPayloadRef::Snapshot(&gated), MergeOrigin::Import);
        Ok(state)
    }

    /// Write back what `then` shows, a state of this workbook at an earlier
    /// version, as one step of the undo (`VERSION-008`). A refusal of the CRDT
    /// engine comes beside the answer, and leaves the content as it was.
    pub fn restore(&mut self, then: &LoroDoc) -> (TrameOutcome, LoroResult<()>) {
        self.engine.changed.clear();
        let mut rewound = Ok(());
        let mut landed = self.settle_xlsx();
        let mut outcome = self.answer(After::Other, |state| {
            let (outcome, end) = state.write_version(then);
            rewound = end;
            state.report_undo(outcome)
        });
        landed.append(&mut outcome.display);
        outcome.display = landed;
        (outcome, rewound)
    }

    fn write_version(&mut self, then: &LoroDoc) -> (TrameOutcome, LoroResult<()>) {
        self.seal_history();
        let order = self.sheet_order_ids();
        drop(self.take_imported());
        self.note_local(LocalNote::Noted);
        let rewound = rewind_as_a_step(&self.doc, then, &self.history, &Restored, None);
        self.note_local(LocalNote::Ignored);
        let written = self.take_imported();
        // A restore writes back what the workbook held, as a redo does.
        (
            self.after_history(HistoryStep::Redo, &written, &order),
            rewound,
        )
    }

    /// Run `write` over the list of versions, and answer the delta it leaves.
    /// The list is no content, so no cache reads it.
    pub fn write_versions<T>(
        &mut self,
        write: impl FnOnce(&LoroDoc) -> T,
    ) -> (T, Option<Payload<DeltaBytes>>) {
        self.doc.commit();
        let written = write(&self.doc);
        (written, self.flush_delta())
    }

    /// The versions the workbook lists, the newest first.
    #[must_use]
    pub fn versions(&self) -> Vec<ambre_core::DocVersion> {
        ambre_crdt::versions::all(&self.doc, &self.binder())
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "versions_tests.rs"]
mod tests;
