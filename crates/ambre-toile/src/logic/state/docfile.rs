//! `ToileState` <-> `.ambre` container (`ambre-spec-docfile.md`).
//!
//! The state-side half of the pair. The container functions themselves live in
//! [`crate::logic::interop::docfile`], since they need only a `LoroDoc`. These
//! two methods bind them to a live board: the snapshot on the way out, the cache
//! rebuild on the way in.

use ambre_client_core::docfile::DocFileError;
use ambre_core::id::{Document, Id};
use ambre_core::schema::SchemaError;

use crate::logic::interop::docfile::{export_ambre_plaintext, import_ambre_plaintext};

use super::*;

impl ToileState {
    /// Export this board as plaintext `.ambre` bytes.
    ///
    /// `doc_id` is supplied by the caller because the engine does not hold the
    /// document's identity. The registry does (`ambre-logic`), and a fixture
    /// generator pins it from its seed (`ambre-spec-fixtures.md`).
    /// `None` when the board could not be read: no file is better than a file
    /// that opens empty (`TOILE-IO-069`).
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
    /// validated. A payload the CRDT engine refuses leaves the board as it was.
    /// The two failure modes are distinct, and [`DocFileError::PayloadRejected`]
    /// is the only one this layer adds to the container taxonomy.
    ///
    /// # Errors
    ///
    /// Every error of the free [`import_ambre_plaintext`], plus
    /// [`DocFileError::PayloadRejected`] when the schema register or the CRDT
    /// engine refuses the payload. The board is unchanged in either case.
    pub fn import_ambre_plaintext(
        &mut self,
        data: &ambre_core::Payload<ambre_core::PlaintextContainer>,
    ) -> Result<(Id<Document>, Vec<ToileEvent>), DocFileError> {
        let header = import_ambre_plaintext(data)?;
        // The container has said its piece; the schema register inside the
        // payload is a separate gate and it runs before any container is used
        // (`SCHEMA-006`). A file this build cannot read leaves the board alone.
        let payload = schema::gate(&header.payload).map_err(|e| match e {
            // Bytes the engine will not read already have a name in the
            // container taxonomy; the gate only happens to be where they were
            // discovered.
            SchemaError::PayloadRejected => DocFileError::PayloadRejected,
            other => DocFileError::PayloadSchema(other),
        })?;
        self.doc.import(payload.as_bytes()).map_err(|e| {
            tracing::warn!("[Toile] .ambre payload rejected by the CRDT engine: {e:?}");
            DocFileError::PayloadRejected
        })?;
        // Same tail as `apply_remote`: the derived caches (index, bounds, layers)
        // are rebuilt from the merged document before anything reads them.
        self.rebuild_caches();
        Ok((header.document_id, vec![self.viewport_event()]))
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "docfile_tests.rs"]
mod tests;
