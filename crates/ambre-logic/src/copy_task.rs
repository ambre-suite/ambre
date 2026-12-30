//! The long part of the copy of a document, which the converter thread runs
//! (`ambre-spec-duplicate.md section 3`, `DUP-012`).
//!
//! The Logic thread hands over bytes and takes bytes back. A state of a
//! document never leaves the thread that made it.

use super::*;
use crate::delta_cut::cut;
use ambre_bus::ContentHash;
use ambre_core::authorship::SessionNonce;
use ambre_core::{DeltaBytes, Payload, PeerId, SnapshotBytes, Validated};
use ambre_crdt::authored::Signers;
use ambre_crdt::replant::Pictures;

/// What a copy reads, and where it goes. It names no type of the CRDT engine:
/// the page holds the queue the task crosses (`UI-THREAD-020`).
pub struct CopyTask {
    /// The kind of the source and of the copy.
    pub doc_type: DocType,
    /// The source as one export read it. An edit made after is not in it.
    pub source: Payload<SnapshotBytes>,
    /// The signers of the source, which its snapshot does not name.
    pub signers: Vec<(PeerId, Option<Id<User>>, FixedBytes<SessionNonce>)>,
    /// The member who copies.
    pub reader: Id<User>,
    /// Each picture of the source, with the address it took in the copy.
    pub pictures: Vec<(Validated<ContentHash>, Validated<ContentHash>)>,
    /// The copy to write into, once it has its session.
    pub target: Option<CopyTarget>,
}

/// The document a copy is written into.
pub struct CopyTarget {
    /// The session of the copy.
    pub peer: PeerId,
    /// The copy as it stands, with the registry entry of that session.
    pub blank: Payload<SnapshotBytes>,
}

/// What a [`CopyTask`] answers.
pub enum Copied {
    /// No target yet: the pictures to seal again, in one order.
    Pictures(Vec<Validated<ContentHash>>),
    /// The content is written.
    Written {
        /// The whole copy, for the local store.
        snapshot: Payload<SnapshotBytes>,
        /// The operations of the session, for the relay.
        deltas: Vec<Payload<DeltaBytes>>,
    },
}

impl CopyTask {
    /// Read the source, then list its pictures or write the copy. `None` when
    /// this build cannot read the source, or the CRDT engine refused a write.
    pub fn run(&self) -> Option<Copied> {
        // The state of an old version has no history, and lands in an empty
        // document alone.
        let mut from = DocState::over(self.doc_type, &self.source).ok()?;
        let mut signers = Signers::default();
        for (peer, user, nonce) in &self.signers {
            signers.admit(*peer, *user, *nonce);
        }
        from.clean_for_copy(signers);
        let Some(target) = &self.target else {
            return Some(Copied::Pictures(from.picture_addresses()));
        };
        let copy = self.open(&target.blank)?;
        let doc = copy.crdt();
        doc.set_peer_id(target.peer.get()).ok()?;
        let mut pictures = Pictures::default();
        for (address, copy) in &self.pictures {
            pictures.moved(address.clone(), copy.clone());
        }
        from.write_copy(doc, self.reader, &pictures)
            .inspect_err(|e| tracing::error!("a copy was refused by the engine: {e}"))
            .ok()?;
        doc.commit();
        let end = doc.oplog_vv().get(&target.peer.get()).copied()?;
        let written = loro::IdSpan::new(target.peer.get(), 0, end);
        Some(Copied::Written {
            snapshot: copy.export_snapshot(),
            deltas: cut(doc, written).ok()?,
        })
    }

    /// The document `snapshot` holds, in a state no view shows.
    fn open(&self, snapshot: &Payload<SnapshotBytes>) -> Option<DocState> {
        let mut state = DocState::new(self.doc_type)?;
        state.import_snapshot(snapshot).ok()?;
        Some(state)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "copy_task_tests.rs"]
mod tests;
