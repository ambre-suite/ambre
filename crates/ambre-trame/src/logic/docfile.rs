// ambre-trame/src/logic/docfile.rs The `.ambre` native container, Trame side
// (`ambre-spec-docfile.md`).
//
// Trame's half of the pair: the payload is this workbook's `LoroDoc` snapshot.
// The header is not built here. Layout, version registry and both normative read
// rules live once in `ambre_client_core::docfile` and are called from here. That is I5:
// one container, every app, and no per-app header variant.
//
// Part of the `TrameState` impl, split out by concern like `sync` and `interop`.
// Submodule of `logic`, so it reaches the private fields of the parent module
// through the `use super::*` glob.

use ambre_client_core::docfile::{
    AmbreHeader, DocFileError, read_ambre_plaintext_as, write_ambre_plaintext,
};
use ambre_core::{
    DocType,
    id::{Document, Id},
    schema::SchemaError,
};

use super::*;

/// Plaintext `.ambre` bytes for a Trame document: the current-version header
/// followed by an uncompressed, unencrypted Loro snapshot.
///
/// Pure and crypto-free (`FIXTURE-007`). Protection, when it applies, is a
/// separate stage owned by `ambre-sync` (`docfile`).
pub fn export_ambre_plaintext(
    doc: &LoroDoc,
    doc_id: Id<Document>,
) -> Option<ambre_core::Payload<ambre_core::PlaintextContainer>> {
    // `None` rather than a header over nothing, as the board half answers
    // (`TOILE-IO-069`). A valid file that opens empty reads as a document the
    // user emptied.
    let payload = doc
        .export(ExportMode::Snapshot)
        .inspect_err(|e| tracing::error!("[Trame] .ambre export failed, writing no file: {e:?}"))
        .ok()?;
    Some(write_ambre_plaintext(
        DocType::Trame,
        doc_id,
        &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(payload),
    ))
}

/// Validate a plaintext `.ambre` as a *Trame* document and hand back the header
/// plus the payload.
///
/// The whole read policy is inherited. An older container migrates, and a newer
/// one is refused non-destructively. A valid file belonging to another app comes
/// back as [`DocFileError::WrongDocType`] carrying the type. The caller then
/// re-dispatches those same bytes rather than coercing the document into a
/// spreadsheet (dispatch rule, `docfile`).
///
/// # Errors
///
/// Every error of [`read_ambre_plaintext_as`], including
/// [`DocFileError::WrongDocType`] for a valid file of another app.
pub fn import_ambre_plaintext(
    data: &ambre_core::Payload<ambre_core::PlaintextContainer>,
) -> Result<AmbreHeader, DocFileError> {
    read_ambre_plaintext_as(DocType::Trame, data)
}

impl TrameState {
    /// Export this workbook as plaintext `.ambre` bytes.
    ///
    /// `doc_id` is supplied by the caller because the engine does not hold the
    /// document's identity. The registry does (`ambre-logic`), and a fixture
    /// generator pins it from its seed (`ambre-spec-fixtures.md`).
    /// `None` when the document could not be read, so no file is written.
    pub fn export_ambre_plaintext(
        &self,
        doc_id: Id<Document>,
    ) -> Option<ambre_core::Payload<ambre_core::PlaintextContainer>> {
        export_ambre_plaintext(&self.doc, doc_id)
    }

    /// Load a plaintext `.ambre` into this state, returning the document id it
    /// carried and the display events the UI needs to repaint.
    ///
    /// Nothing is applied until the header and the schema register have both
    /// validated. A payload the CRDT engine refuses leaves the state as it was.
    /// The two failure modes are distinct, and [`DocFileError::PayloadRejected`]
    /// is the only one this layer adds to the container taxonomy.
    ///
    /// # Errors
    ///
    /// Every error of the free [`import_ambre_plaintext`], plus
    /// [`DocFileError::PayloadRejected`] when the schema register or the CRDT
    /// engine refuses the payload. The state is unchanged in either case.
    pub fn import_ambre_plaintext(
        &mut self,
        data: &ambre_core::Payload<ambre_core::PlaintextContainer>,
    ) -> Result<(Id<Document>, Vec<TrameEvent>), DocFileError> {
        let header = import_ambre_plaintext(data)?;
        // The container has said its piece; the schema register inside the
        // payload is a separate gate and it runs before any container is used
        // (`SCHEMA-006`). A file this build cannot read leaves the workbook
        // alone.
        let payload = document::schema::gate(&header.payload).map_err(|e| match e {
            // Bytes the engine will not read already have a name in the
            // container taxonomy; the gate only happens to be where they were
            // discovered.
            SchemaError::PayloadRejected => DocFileError::PayloadRejected,
            other => DocFileError::PayloadSchema(other),
        })?;
        let order = self.sheet_order_ids();
        self.doc.import(payload.as_bytes()).map_err(|e| {
            tracing::warn!("[Trame] .ambre payload rejected by the CRDT engine: {e:?}");
            DocFileError::PayloadRejected
        })?;
        // Same tail as a snapshot restore: rebuild the derived caches and reseed
        // the formula engine so formula cells evaluate instead of showing their
        // source (`sync::import_snapshot`).
        let events = self.reseed_after_merge(super::sync::MergeOrigin::Plaintext, &order);
        Ok((header.document_id, events))
    }
}

/// The unit tests of the docfile module.
#[cfg(test)]
#[path = "docfile_tests.rs"]
mod tests;
