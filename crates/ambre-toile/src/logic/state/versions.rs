//! The versions a board keeps (`ambre-spec-versions.md`): the state an old one
//! opens in, and the restore.

use ambre_core::crdt::{CrdtName as _, FoundationRoot};
use ambre_core::schema::SchemaError;
use ambre_core::{DeltaBytes, Payload, SnapshotBytes};
use ambre_crdt::replant::{Moved, Rules, Slot, Travels};
use ambre_crdt::rewind::rewind_as_a_step;
use loro::{Container, LoroDoc, LoroResult, LoroValue};

use super::ToileState;
use super::names::Root;
use crate::logic::command::ToileOutcome;
use crate::logic::document::schema;

/// What a restore leaves as the board holds it now.
struct Restored;

impl Rules for Restored {
    fn value(&self, at: Slot<'_>, value: LoroValue, _: &Moved) -> Option<LoroValue> {
        // Both states are under the version of this build.
        let version = at.root == FoundationRoot::Meta.as_str()
            && at.key == ambre_core::schema::MetaKey::SchemaVersion.as_str();
        (!version).then_some(value)
    }

    fn container(&self, at: Slot<'_>, _: &Container) -> Travels {
        // The comments and the reactions stay (`VERSION-009`).
        let left = [
            FoundationRoot::Peers.as_str(),
            FoundationRoot::Versions.as_str(),
            Root::Comments.as_str(),
            Root::Reactions.as_str(),
        ];
        if left.contains(&at.root) {
            Travels::Stays
        } else {
            Travels::Goes
        }
    }
}

impl ToileState {
    /// The board `payload` holds, in a state no peer writes. It takes no
    /// scaffolding first: a state with no history lands in an empty document
    /// alone.
    ///
    /// # Errors
    /// Bytes this build cannot read, or a board a newer one wrote.
    pub fn over(payload: &Payload<SnapshotBytes>) -> Result<Self, SchemaError> {
        let gated = schema::gate_version(payload)?;
        let doc = LoroDoc::new();
        doc.import(gated.as_bytes())
            .map_err(|_| SchemaError::PayloadRejected)?;
        let mut state = Self::assemble(doc);
        state.import_gated(&gated)?;
        Ok(state)
    }

    /// Write back what `then` shows, a state of this board at an earlier
    /// version, as one step of the undo (`VERSION-008`). A refusal of the CRDT
    /// engine comes beside the answer, and leaves the content as it was.
    pub fn restore(&mut self, then: &LoroDoc) -> (ToileOutcome, LoroResult<()>) {
        let landed = self.finish_running_import();
        let written = self.replay(|state| {
            Some(rewind_as_a_step(
                &state.doc,
                then,
                &state.history,
                &Restored,
                None,
            ))
        });
        let (outcome, rewound) =
            written.unwrap_or_else(|| (ToileOutcome::display_only(Vec::new()), Ok(())));
        (self.answer(landed, outcome), rewound)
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

    /// The versions the board lists, the newest first.
    #[must_use]
    pub fn versions(&self) -> Vec<ambre_core::DocVersion> {
        ambre_crdt::versions::all(&self.doc, &self.binder())
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "versions_tests.rs"]
mod tests;
