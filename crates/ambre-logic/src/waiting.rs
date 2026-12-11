//! The deltas that wait on an operation this client does not hold
//! (`ambre-spec-op-authorship.md`, `AUTHOR-025`).
//!
//! The CRDT engine keeps a change whose dependencies it lacks, and applies it
//! once they arrive. A dependency in a later delta arrives with it. One under a
//! PeerID no session signs, such as another build's scaffolding, never does.
//! Nothing then tells the user why the document stopped short.
//!
//! So each delta's missing dependencies are noted at its import, and dropped as
//! the document grows. One still missing once every delta below it is held
//! can only be an operation no delta carries, and the document is reported.

use std::collections::BTreeMap;

use ambre_core::{Relay, Seq};
use loro::{ID, LoroDoc};

/// The relay's number of each imported delta still missing a dependency, and
/// the dependencies it misses.
#[derive(Debug, Default)]
pub(crate) struct Waiting {
    deps: BTreeMap<Seq<Relay>, Vec<ID>>,
    /// Set once the document was reported, so the user is told once per open.
    reported: bool,
}

impl Waiting {
    /// Note what the delta numbered `seq` waits on, read after its import.
    /// A seq of 0 is no relay's number and is ignored.
    pub(crate) fn note(
        &mut self,
        seq: Seq<Relay>,
        payload: &ambre_core::Payload<ambre_core::DeltaBytes>,
        doc: &LoroDoc,
    ) {
        if seq == Seq::<Relay>::ZERO {
            return;
        }
        let missing = missing(payload, doc);
        if !missing.is_empty() {
            self.deps.insert(seq, missing);
        }
    }

    /// Drop every dependency the document now holds, and every delta left
    /// with none.
    pub(crate) fn settle(&mut self, doc: &LoroDoc) {
        let held = doc.oplog_vv();
        self.deps.retain(|_, ids| {
            ids.retain(|id| !held.includes_id(*id));
            !ids.is_empty()
        });
    }

    /// `true` the first time a delta at or below `held_through` still waits.
    /// Every delta below it is held, so what it waits on never arrives.
    pub(crate) fn stalled(&mut self, held_through: Seq<Relay>) -> bool {
        if self.reported || self.deps.range(..=held_through).next().is_none() {
            return false;
        }
        self.reported = true;
        true
    }
}

/// The dependencies of a delta the document does not hold.
fn missing(payload: &ambre_core::Payload<ambre_core::DeltaBytes>, doc: &LoroDoc) -> Vec<ID> {
    let Ok(meta) = LoroDoc::decode_import_blob_meta(payload.as_bytes(), false) else {
        return Vec::new();
    };
    let held = doc.oplog_vv();
    meta.start_frontiers
        .iter()
        .filter(|id| !held.includes_id(*id))
        .collect()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "waiting_tests.rs"]
mod tests;
