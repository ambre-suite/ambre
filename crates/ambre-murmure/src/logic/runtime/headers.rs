//! The snapshot of a document that holds no message: the `meta` of a channel
//! and the document of a space (`features/ambre-spec-murmure-segments.md`
//! section 3).
//!
//! Both keep their whole history, and the ledger of the relay's numbers says
//! which version a horizon stands for. So a member seals that version and no
//! more, and another member reads the same one from their copy.

use super::Runtime;
use crate::logic::channel::reader_view;
use crate::logic::sequence;
use ambre_bus::{Relay, Seq, SnapshotVerdict};
use ambre_core::id::{Document, Id, Space};
use ambre_core::{LoroPayloadRef, Payload, SnapshotBytes};
use ambre_crdt::ledger::SeqLedger;
use loro::{ExportMode, LoroDoc, VersionVector};

/// Whether `version` holds every operation of `other`.
fn holds(version: &VersionVector, other: &VersionVector) -> bool {
    other
        .iter()
        .all(|(peer, end)| version.get(peer).copied().unwrap_or(0) >= *end)
}

/// The snapshot of `doc` at `version`. `None` when `version` is empty, or is
/// no version `doc` ever stood at.
fn sealed_at(doc: &LoroDoc, version: &VersionVector) -> Option<Payload<SnapshotBytes>> {
    if version.is_empty() || !holds(&doc.oplog_vv(), version) {
        return None;
    }
    let frontiers = doc.vv_to_frontiers(version);
    if doc.frontiers_to_vv(&frontiers).as_ref() != Some(version) {
        return None;
    }
    doc.export(ExportMode::snapshot_at(&frontiers))
        .map_err(|e| tracing::warn!("Logic: export of a header document failed: {e}"))
        .ok()
        .map(Payload::<SnapshotBytes>::new)
}

/// The verdict on `snapshot`, which claims to fold in every delta up to
/// `covered`, against the copy `own` and what `ledger` recorded.
fn check(
    own: &LoroDoc,
    ledger: &SeqLedger,
    covered: Seq<Relay>,
    snapshot: &Payload<SnapshotBytes>,
) -> SnapshotVerdict {
    if covered < ledger.floor() || ledger.contiguous_end() < covered {
        return SnapshotVerdict::Unchecked;
    }
    let theirs = LoroDoc::new();
    if sequence::import(&theirs, LoroPayloadRef::Snapshot(snapshot)).is_err() {
        return SnapshotVerdict::Mismatch;
    }
    let version = theirs.oplog_vv();
    // What an earlier snapshot brought is traced to no delta here, so its
    // absence accuses nobody. An operation unknown here can be one this
    // client refused and a newer one accepts.
    if !holds(&version, ledger.base()) || !holds(&own.oplog_vv(), &version) {
        return SnapshotVerdict::Unchecked;
    }
    if !holds(&version, &ledger.version_at(covered)) {
        return SnapshotVerdict::Mismatch;
    }
    match own.fork_at(&own.vv_to_frontiers(&version)) {
        Ok(copy) if reader_view(&copy) == reader_view(&theirs) => {
            SnapshotVerdict::Match { extras: Vec::new() }
        }
        Ok(_) => SnapshotVerdict::Mismatch,
        Err(_) => SnapshotVerdict::Unchecked,
    }
}

impl<D> Runtime<D> {
    /// The open `meta` or space document of `document_id`. `None` for any
    /// other document.
    fn header_doc(&self, document_id: Id<Document>) -> Option<&LoroDoc> {
        let space = self.spaces.get(&Id::<Space>::from_document(document_id));
        space.map(|space| space.state.doc()).or_else(|| {
            self.channels
                .values()
                .find(|channel| channel.meta_id().document_id() == document_id)
                .and_then(|channel| channel.doc(document_id))
        })
    }

    /// The snapshot of a `meta` or a space document for the relay's
    /// compaction, with the last delta it folds in (`SRV-083`). It holds what
    /// the relay numbered up to there and nothing else (`MURMURE-952`).
    pub(super) fn header_snapshot(
        &self,
        document_id: Id<Document>,
    ) -> Option<(Payload<SnapshotBytes>, Seq<Relay>)> {
        let doc = self.header_doc(document_id)?;
        let ledger = self.channel_ledgers.get(&document_id)?;
        let covered = ledger.contiguous_end();
        Some((sealed_at(doc, &ledger.version_at(covered))?, covered))
    }

    /// The verdict on a snapshot another member uploaded of a `meta` or a
    /// space document held open here (`MURMURE-954`). A match folds the deltas
    /// it covers. `None` for any other document.
    pub(super) fn check_header_snapshot(
        &mut self,
        document_id: Id<Document>,
        covered: Seq<Relay>,
        snapshot: &Payload<SnapshotBytes>,
    ) -> Option<SnapshotVerdict> {
        let doc = self.header_doc(document_id)?;
        let Some(ledger) = self.channel_ledgers.get(&document_id) else {
            return Some(SnapshotVerdict::Unchecked);
        };
        let verdict = check(doc, ledger, covered, snapshot);
        if matches!(verdict, SnapshotVerdict::Match { .. })
            && let Some(ledger) = self.channel_ledgers.get_mut(&document_id)
        {
            ledger.fold_through(covered);
        }
        Some(verdict)
    }
}
