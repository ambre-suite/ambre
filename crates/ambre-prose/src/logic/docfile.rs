//! The `.ambre` native container, Prose side (`ambre-spec-docfile.md`).
//!
//! Prose's half of the pair: the payload is this document's `LoroDoc`
//! snapshot, and nothing else. The header is not built here. The layout, the
//! version registry and both read rules live once in `ambre_client_core::docfile`
//! (`PROSE-IO-049`).

use ambre_client_core::docfile::{
    AmbreHeader, DocFileError, read_ambre_plaintext_as, write_ambre_plaintext,
};
use ambre_core::DocType;
use ambre_core::id::{Document, Id};
use ambre_core::schema::SchemaError;
use loro::{ExportMode, LoroDoc};

use crate::message::ProseEvent;

use super::ProseState;

/// Plaintext `.ambre` bytes for a Prose document: the current-version header
/// over an uncompressed, unencrypted Loro snapshot.
///
/// The payload is the snapshot itself, never a conversion of it
/// (`PROSE-IO-059`). `None` when the document cannot be read: a header over
/// nothing would open as a document the user emptied.
#[must_use]
pub fn export_ambre_plaintext(
    doc: &LoroDoc,
    doc_id: Id<Document>,
) -> Option<ambre_core::Payload<ambre_core::PlaintextContainer>> {
    let payload = doc
        .export(ExportMode::Snapshot)
        .inspect_err(|e| tracing::error!("Prose: .ambre export failed, writing no file: {e:?}"))
        .ok()?;
    Some(write_ambre_plaintext(
        DocType::Prose,
        doc_id,
        &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(payload),
    ))
}

/// Validate a plaintext `.ambre` as a Prose document and hand back the header
/// and the payload.
///
/// The whole read policy is inherited: an older container migrates, a newer
/// one is refused. A valid file of another application comes back as
/// [`DocFileError::WrongDocType`], so the caller re-dispatches the same bytes
/// rather than reading them as prose (`PROSE-IO-013`).
///
/// # Errors
/// Every error of [`read_ambre_plaintext_as`].
pub fn import_ambre_plaintext(
    data: &ambre_core::Payload<ambre_core::PlaintextContainer>,
) -> Result<AmbreHeader, DocFileError> {
    read_ambre_plaintext_as(DocType::Prose, data)
}

impl ProseState {
    /// Export this document as plaintext `.ambre` bytes.
    ///
    /// The caller supplies `doc_id`: the registry holds the document's
    /// identity, not the engine. It reads through `&self`, so an export
    /// changes nothing and emits no delta (`PROSE-IO-017`).
    #[must_use]
    pub fn export_ambre_plaintext(
        &self,
        doc_id: Id<Document>,
    ) -> Option<ambre_core::Payload<ambre_core::PlaintextContainer>> {
        export_ambre_plaintext(&self.doc, doc_id)
    }

    /// Load a plaintext `.ambre` into this state, returning the document id
    /// it carried and the display events the view needs.
    ///
    /// Nothing is applied until the header and the schema register have both
    /// validated, so a refused file leaves the state as it was.
    ///
    /// # Errors
    /// Every error of the free [`import_ambre_plaintext`], plus
    /// [`DocFileError::PayloadRejected`] when the CRDT engine refuses the
    /// payload and [`DocFileError::PayloadSchema`] when the schema gate does.
    pub fn import_ambre_plaintext(
        &mut self,
        data: &ambre_core::Payload<ambre_core::PlaintextContainer>,
    ) -> Result<(Id<Document>, Vec<ProseEvent>), DocFileError> {
        let header = import_ambre_plaintext(data)?;
        let events = self.import_snapshot(&header.payload).map_err(|e| match e {
            // Bytes the engine will not read already have a name in the
            // container taxonomy.
            SchemaError::PayloadRejected => DocFileError::PayloadRejected,
            other => DocFileError::PayloadSchema(other),
        })?;
        Ok((header.document_id, events))
    }
}

/// The unit tests of the `docfile` module.
#[cfg(test)]
#[path = "docfile_tests.rs"]
mod tests;
