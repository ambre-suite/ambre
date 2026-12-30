//! The reader of an earlier version of a document
//! (`ambre-spec-versions.md section 3`).
//!
//! The CRDT engine reaches an earlier state by a walk over the whole history,
//! which expands it in memory. A wasm memory never shrinks, so the walk runs
//! here, in a memory that is dropped, and never in the heap of the page. The
//! answer holds the state of that moment alone, with no history.

use ambre_core::{FileRefusal, FrontierBytes, Payload, SnapshotBytes};
use loro::{ExportMode, Frontiers, LoroDoc};

/// The state `snapshot` had at `frontier`, as a snapshot with no history.
#[expect(
    clippy::disallowed_methods,
    reason = "the answer is a version to read, never the document: it needs no history"
)]
pub(super) fn read(
    snapshot: &Payload<SnapshotBytes>,
    frontier: &Payload<FrontierBytes>,
) -> Result<Payload<SnapshotBytes>, FileRefusal> {
    let frontier = Frontiers::decode(frontier.as_bytes()).map_err(|_| FileRefusal::Request)?;
    let doc = LoroDoc::new();
    let read = doc
        .import(snapshot.as_bytes())
        .map_err(|_| FileRefusal::Malformed)?;
    // An operation the snapshot names and does not hold, or a version of
    // operations this device never received.
    if read.pending.is_some() || doc.frontiers_to_vv(&frontier).is_none() {
        return Err(FileRefusal::PartMissing);
    }
    if frontier.is_empty() {
        return Err(FileRefusal::Empty);
    }
    doc.export(ExportMode::state_only(Some(&frontier)))
        .map(Payload::new)
        .map_err(|_| FileRefusal::Unwritable)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "version_tests.rs"]
mod tests;
