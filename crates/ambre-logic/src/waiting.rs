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

use ambre_core::{DeltaBytes, Payload, Relay, Seq};
use loro::{ID, LoroDoc};

/// The relay's number of each imported delta still missing a dependency, and
/// the dependencies it misses.
#[derive(Debug, Default)]
pub(crate) struct Waiting {
    deps: BTreeMap<Seq<Relay>, Held>,
    /// Set once the document was reported, so the user is told once per open.
    reported: bool,
}

/// One delta that waits. Loro names none of its operations until it lands, so
/// a snapshot check reads its bytes (`AUTHOR-049`).
#[derive(Debug)]
struct Held {
    missing: Vec<ID>,
    payload: Payload<DeltaBytes>,
}

impl Waiting {
    /// Note what the delta numbered `seq` waits on, read after its import.
    /// A seq of 0 is no relay's number and is ignored.
    pub(crate) fn note(&mut self, seq: Seq<Relay>, payload: &Payload<DeltaBytes>, doc: &LoroDoc) {
        if seq == Seq::<Relay>::ZERO {
            return;
        }
        let missing = missing(payload, doc);
        if !missing.is_empty() {
            let payload = payload.clone();
            self.deps.insert(seq, Held { missing, payload });
        }
    }

    /// Drop every dependency the document now holds, and every delta left
    /// with none.
    pub(crate) fn settle(&mut self, doc: &LoroDoc) {
        let held = doc.oplog_vv();
        self.deps.retain(|_, delta| {
            delta.missing.retain(|id| !held.includes_id(*id));
            !delta.missing.is_empty()
        });
    }

    /// The deltas at or below `covered` that still wait, in the order of the
    /// relay.
    pub(crate) fn through(
        &self,
        covered: Seq<Relay>,
    ) -> impl Iterator<Item = &Payload<DeltaBytes>> {
        self.deps.range(..=covered).map(|(_, delta)| &delta.payload)
    }

    /// The first delta that still waits, `None` when none does.
    pub(crate) fn first(&self) -> Option<Seq<Relay>> {
        self.deps.first_key_value().map(|(seq, _)| *seq)
    }

    /// `true` the first time a delta at or below `settled` still waits. No
    /// delta is left to come below it, so what it waits on never arrives.
    pub(crate) fn stalled(&mut self, settled: Seq<Relay>) -> bool {
        if self.reported || self.deps.range(..=settled).next().is_none() {
            return false;
        }
        self.reported = true;
        true
    }

    /// Whether `doc` holds all that the waiting deltas lack.
    pub(crate) fn supplied_by(&self, doc: &LoroDoc) -> Supply {
        let held = doc.oplog_vv();
        let mut missing = self.deps.values().flat_map(|delta| &delta.missing);
        if !self.deps.is_empty() && missing.all(|id| held.includes_id(*id)) {
            Supply::Whole
        } else {
            Supply::Short
        }
    }

    /// Who wrote what the waiting deltas lack. A session that lost a delta
    /// signed another one of them. A scaffolding or a migration of a newer
    /// build is under a PeerID that signed none (`SCHEMA-020`).
    pub(crate) fn lacks(&self) -> Lacks {
        let signed = |peer| {
            self.deps.values().any(|held| {
                LoroDoc::decode_import_blob_meta(held.payload.as_bytes(), false)
                    .is_ok_and(|meta| meta.partial_end_vv.contains_key(&peer))
            })
        };
        let mut missing = self.deps.values().flat_map(|held| &held.missing);
        if missing.any(|id| !signed(id.peer)) {
            Lacks::NewerBuild
        } else {
            Lacks::Delta
        }
    }
}

/// Whether a copy of the device holds what the waiting deltas lack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Supply {
    /// All of it: each delta lands on that copy.
    Whole,
    /// Not all of it, or no delta waits.
    Short,
}

/// What the deltas that wait for good lack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lacks {
    /// What a newer build writes as it opens or migrates a document.
    NewerBuild,
    /// A delta of a session, which was lost.
    Delta,
}

/// The dependencies of a delta the document does not hold.
fn missing(payload: &Payload<DeltaBytes>, doc: &LoroDoc) -> Vec<ID> {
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
