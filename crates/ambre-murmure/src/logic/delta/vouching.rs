//! The check of the snapshot the open of a Murmure document held back
//! (`ambre-spec-op-authorship.md` section 3).
//!
//! Its author confirmed it alone, so the relay dropped the deltas of that
//! author and kept those of every other member (`SRV-130`). An open reader
//! compares such a snapshot with its copy. A reader who opens has no copy: the
//! first deltas of the document may be among the dropped ones.
//!
//! So the check writes the history of the snapshot again, in its own order. An
//! operation a kept delta carries comes from that delta, under the check of
//! every delta. Any other operation stands as one its session signed. It
//! passes the same check, and the Sync worker resolves that session to the
//! author of the snapshot. So a snapshot holds nothing of its author that a
//! signed delta of theirs could not (`MURMURE-950`).

use super::binary::operations_allowed;
use super::placing::lands_whole;
use super::{Binary, Refusal, Rules, Signer, check_binary, peer_unclaimed, range, verdict};
use crate::logic::document::schema;
use crate::logic::sequence;
use ambre_bus::SnapshotVerdict;
use ambre_core::authorship::PeerEntry;
use ambre_core::crdt::{CrdtName as _, FoundationRoot};
use ambre_core::id::{Document, Id};
use ambre_core::{
    DeltaBytes, LoroPayload, LoroPayloadRef, Payload, PeerEntryBytes, PeerId, Relay, Seq,
    SnapshotBytes,
};
use loro::json::{JsonChange, JsonSchema};
use loro::{Counter, IdSpan, Lamport, LoroDoc, LoroValue, PeerID, ValueOrContainer};
use std::collections::{BTreeMap, BTreeSet};

/// How many prefixes of its author's operations one check tries at most. An
/// honest snapshot passes in one try per change, and one more per change of a
/// segment's state (`ambre-spec-budgets.md` section 6).
const MAX_TRIES: usize = 10_000;

/// One payload an opening document kept.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Came<'a> {
    /// Loro bytes checked where they came from.
    Bytes(&'a LoroPayload),
    /// A signed delta, with the number the relay gave it.
    Signed(Seq<Relay>, Signer, Written<'a>),
}

/// What a signed delta wrote, as its document carries it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Written<'a> {
    Json(&'a JsonSchema),
    Binary(&'a Payload<DeltaBytes>),
}

impl<'a> From<&'a super::Arrival> for Came<'a> {
    fn from(arrival: &'a super::Arrival) -> Self {
        match arrival {
            super::Arrival::Bytes(bytes) => Self::Bytes(bytes),
            super::Arrival::Signed {
                seq,
                update,
                signer,
            } => Self::Signed(*seq, *signer, Written::Json(update)),
        }
    }
}

impl<'a> From<&'a super::Kept> for Came<'a> {
    fn from(kept: &'a super::Kept) -> Self {
        match kept {
            super::Kept::Bytes(bytes) => Self::Bytes(bytes),
            super::Kept::Signed {
                seq,
                payload,
                signer,
            } => Self::Signed(*seq, *signer, Written::Binary(payload)),
        }
    }
}

/// The document a check reads, and the rules its deltas obey.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Checked<'a> {
    Json(Rules<'a>),
    Binary(Binary),
}

/// A kept delta, with the operations it carries: one session, from one counter
/// to another.
struct Delta<'a> {
    seq: Seq<Relay>,
    signer: Signer,
    written: Written<'a>,
    start: Counter,
    end: Counter,
}

impl<'a> Delta<'a> {
    /// `None` for a delta that carries operations of no session, or of more
    /// than one: every client refuses it.
    fn read(seq: Seq<Relay>, signer: Signer, written: Written<'a>) -> Option<Self> {
        let (starts, ends) = match written {
            Written::Json(update) => range(update),
            Written::Binary(payload) => {
                let meta = LoroDoc::decode_import_blob_meta(payload.as_bytes(), false).ok()?;
                (meta.partial_start_vv, meta.partial_end_vv)
            }
        };
        let peer = signer.peer.get();
        if ends.len() != 1 {
            return None;
        }
        Some(Self {
            seq,
            signer,
            written,
            start: starts.get(&peer).copied().unwrap_or(0),
            end: *ends.get(&peer)?,
        })
    }
}

/// The next step of the history the check writes again.
enum Step {
    /// The kept delta of that index.
    Kept(usize),
    /// A change no kept delta carries.
    Alone(JsonChange),
}

/// Check `snapshot`, which claims to fold in every delta up to `covered`,
/// against what the open of `document_id` kept (`AUTHOR-022`).
///
/// The match names each session whose operations no kept delta carries, with
/// its registry entry. The Sync worker accepts them only when every one
/// resolves to the author of the snapshot.
///
/// A final snapshot holds no history, so nothing says who wrote what: it stays
/// unchecked.
pub(crate) fn vouch<'a>(
    document_id: Id<Document>,
    checked: Checked<'_>,
    kept: impl Iterator<Item = Came<'a>>,
    covered: Seq<Relay>,
    snapshot: &Payload<SnapshotBytes>,
) -> SnapshotVerdict {
    let theirs = LoroDoc::new();
    if sequence::import(&theirs, LoroPayloadRef::Snapshot(snapshot)).is_err() {
        return SnapshotVerdict::Mismatch;
    }
    if theirs.is_shallow() {
        return SnapshotVerdict::Unchecked;
    }
    // What the check writes again, from what the open trusts already.
    let copy = LoroDoc::new();
    let mut deltas = Vec::new();
    for came in kept {
        match came {
            Came::Bytes(bytes) => {
                if sequence::import(&copy, bytes.borrowed()).is_err() {
                    return SnapshotVerdict::Unchecked;
                }
            }
            Came::Signed(seq, signer, written) => deltas.extend(Delta::read(seq, signer, written)),
        }
    }
    let mut check = Check {
        document_id,
        checked,
        copy,
        tries: MAX_TRIES,
    };
    let extras = match check.replay(&theirs, &deltas) {
        Ok(extras) => extras,
        Err(verdict) => return verdict,
    };
    // A delta the snapshot claims to cover, does not hold, and that every
    // client would accept.
    let omits = deltas
        .iter()
        .filter(|delta| delta.seq <= covered)
        .filter(|delta| {
            let held = check.copy.oplog_vv();
            held.get(&delta.signer.peer.get()).copied().unwrap_or(0) < delta.end
        })
        .any(|delta| check.land(delta).is_ok());
    if omits {
        return SnapshotVerdict::Mismatch;
    }
    SnapshotVerdict::Match { extras }
}

/// The registry entry `doc` holds for `peer`.
fn entry_of(doc: &LoroDoc, peer: PeerID) -> Option<(PeerEntry, Payload<PeerEntryBytes>)> {
    let ValueOrContainer::Value(LoroValue::Binary(bytes)) =
        schema::held_root_map(doc, FoundationRoot::Peers.as_str())?
            .get(ambre_core::PeerKey::of(PeerId::new(peer)).as_str())?
    else {
        return None;
    };
    Some((
        PeerEntry::from_bytes(&bytes)?,
        Payload::<PeerEntryBytes>::new(bytes.to_vec()),
    ))
}

/// One check: the copy it fills, and the rules of the document.
struct Check<'a> {
    document_id: Id<Document>,
    checked: Checked<'a>,
    copy: LoroDoc,
    tries: usize,
}

impl Check<'_> {
    /// The counter past the last operation `doc` holds of `peer`.
    fn end_of(&self, doc: &LoroDoc, peer: PeerID) -> Counter {
        doc.oplog_vv().get(&peer).copied().unwrap_or(0)
    }

    /// Write the history of `theirs` again in the copy. Returns the sessions
    /// whose operations no delta of `deltas` carries.
    ///
    /// # Errors
    /// The verdict that ends the check.
    fn replay(
        &mut self,
        theirs: &LoroDoc,
        deltas: &[Delta<'_>],
    ) -> Result<Vec<(PeerId, Payload<PeerEntryBytes>)>, SnapshotVerdict> {
        let mut entries = BTreeMap::new();
        for step in self.steps(theirs, deltas)? {
            match step {
                Step::Kept(index) => {
                    let delta = deltas.get(index).ok_or(SnapshotVerdict::Unchecked)?;
                    self.land(delta).map_err(|refusal| {
                        tracing::warn!(
                            "[Murmure] a snapshot of {} holds a delta refused: {refusal}",
                            self.document_id
                        );
                        SnapshotVerdict::Mismatch
                    })?;
                }
                Step::Alone(change) => {
                    let peer = change.id.peer;
                    let (entry, bytes) =
                        entry_of(theirs, peer).ok_or(SnapshotVerdict::Unchecked)?;
                    let signer = Signer {
                        peer: PeerId::new(peer),
                        user: Some(entry.user),
                        nonce: entry.nonce,
                    };
                    self.land_alone(change, signer)?;
                    entries.insert(peer, bytes);
                }
            }
        }
        // Loro holds the content of an operation, not its signer. What a kept
        // delta wrote must read the same in the snapshot.
        let signers: BTreeSet<PeerID> = deltas.iter().map(|d| d.signer.peer.get()).collect();
        for peer in signers {
            let end = self.end_of(theirs, peer);
            if end > 0
                && ambre_crdt::operations::same_operations(&self.copy, theirs, peer, end)
                    != Some(true)
            {
                return Err(SnapshotVerdict::Mismatch);
            }
        }
        Ok(entries
            .into_iter()
            .map(|(peer, bytes)| (PeerId::new(peer), bytes))
            .collect())
    }

    /// The steps that bring the copy to `theirs`, each after every step it
    /// rests on.
    ///
    /// The order is the one of the Lamport clocks: an operation is later than
    /// each one it depends on. A change stands where it starts, since all it
    /// depends on comes before it. A delta stands where it ends. Each of its
    /// changes may rest on what its author received meanwhile, and nobody
    /// builds on half a delta.
    ///
    /// # Errors
    /// [`SnapshotVerdict::Unchecked`] when Loro answers in a shape the check
    /// does not expect.
    fn steps(
        &self,
        theirs: &LoroDoc,
        deltas: &[Delta<'_>],
    ) -> Result<impl Iterator<Item = Step> + use<>, SnapshotVerdict> {
        let mut steps: Vec<(Lamport, PeerID, Step)> = Vec::new();
        for (peer, end) in theirs.oplog_vv().iter() {
            let (peer, end) = (*peer, *end);
            let mut from = self.end_of(&self.copy, peer);
            let mut carried: Vec<(usize, &Delta<'_>)> = deltas
                .iter()
                .enumerate()
                .filter(|(_, delta)| delta.signer.peer.get() == peer && delta.end <= end)
                .collect();
            carried.sort_by_key(|(_, delta)| delta.start);
            let mut alone = |from: Counter, to: Counter| {
                for change in theirs.export_json_in_id_span(IdSpan::new(peer, from, to)) {
                    steps.push((change.lamport, peer, Step::Alone(change)));
                }
            };
            let mut landed = Vec::new();
            for (index, delta) in carried {
                if delta.end <= from {
                    continue;
                }
                if delta.start > from {
                    alone(from, delta.start);
                }
                landed.push((index, delta.end));
                from = delta.end;
            }
            if from < end {
                alone(from, end);
            }
            for (index, end) in landed {
                let last = theirs.export_json_in_id_span(IdSpan::new(peer, end - 1, end));
                let [change] = last.as_slice() else {
                    return Err(SnapshotVerdict::Unchecked);
                };
                steps.push((change.lamport, peer, Step::Kept(index)));
            }
        }
        steps.sort_by_key(|(lamport, peer, _)| (*lamport, *peer));
        Ok(steps.into_iter().map(|(_, _, step)| step))
    }

    /// Import a kept delta in the copy, once its check passed there.
    ///
    /// # Errors
    /// The [`Refusal`] the delta earns.
    fn land(&self, delta: &Delta<'_>) -> Result<(), Refusal> {
        match (self.checked, delta.written) {
            (Checked::Json(rules), Written::Json(update)) => {
                verdict(&self.copy, self.document_id, rules, update, delta.signer)?;
                self.copy.import_json_updates(update.clone())
            }
            (Checked::Binary(kind), Written::Binary(payload)) => {
                check_binary(&self.copy, kind, payload, delta.signer)?;
                self.copy.import(payload.as_bytes())
            }
            _ => return Err(Refusal::Malformed),
        }
        .map(|_| ())
        .map_err(|_| Refusal::Malformed)
    }

    /// Import a change no delta carries, as the deltas `signer` could have
    /// signed for it.
    ///
    /// Loro merges the changes one session wrote in a row, so one change may
    /// hold several deltas, and no longer says where each ended. The check
    /// takes the longest part the rules accept as one delta, then the next. A
    /// change with no such cut holds an operation no delta could carry.
    ///
    /// # Errors
    /// [`SnapshotVerdict::Mismatch`] for such a change, and
    /// [`SnapshotVerdict::Unchecked`] past [`MAX_TRIES`].
    fn land_alone(&mut self, change: JsonChange, signer: Signer) -> Result<(), SnapshotVerdict> {
        let mut rest = change;
        while !rest.ops.is_empty() {
            let mut size = rest.ops.len();
            let update = loop {
                if self.tries == 0 {
                    return Err(SnapshotVerdict::Unchecked);
                }
                self.tries -= 1;
                let update = part(&rest, size);
                match self.allowed(&update, signer) {
                    Ok(()) => break update,
                    Err(refusal) if size == 1 => {
                        tracing::warn!(
                            "[Murmure] a snapshot of {} holds an operation no delta carries: \
                             {refusal}",
                            self.document_id
                        );
                        return Err(SnapshotVerdict::Mismatch);
                    }
                    Err(_) => size -= 1,
                }
            };
            self.copy
                .import_json_updates(update)
                .map_err(|_| SnapshotVerdict::Unchecked)?;
            rest = after(rest, size).ok_or(SnapshotVerdict::Unchecked)?;
        }
        Ok(())
    }

    /// Whether `signer` could have signed `update` as one delta.
    fn allowed(&self, update: &JsonSchema, signer: Signer) -> Result<(), Refusal> {
        let kind = match self.checked {
            Checked::Json(rules) => {
                return verdict(&self.copy, self.document_id, rules, update, signer);
            }
            Checked::Binary(kind) => kind,
        };
        if !peer_unclaimed(&self.copy, signer) {
            return Err(Refusal::PeerClaimed);
        }
        if !lands_whole(update, &self.copy.oplog_vv()) {
            return Err(Refusal::Waiting);
        }
        let user = signer.user.ok_or(Refusal::Unattributed)?;
        operations_allowed(&self.copy, kind, update, signer.peer, user, || {
            let after = self.copy.fork();
            after.import_json_updates(update.clone()).ok()?;
            Some(after)
        })
    }
}

/// The first `size` operations of `change`, as an update of their own.
fn part(change: &JsonChange, size: usize) -> JsonSchema {
    JsonSchema {
        schema_version: super::JSON_SCHEMA_VERSION.get(),
        start_version: loro::Frontiers::from(change.deps.clone()),
        peers: None,
        changes: vec![JsonChange {
            ops: change.ops.iter().take(size).cloned().collect(),
            ..change.clone()
        }],
    }
}

/// What `change` holds past its first `size` operations. `None` when its
/// counters do not follow.
fn after(change: JsonChange, size: usize) -> Option<JsonChange> {
    let ops = change.ops.get(size..)?.to_vec();
    let Some(first) = ops.first().map(|op| op.counter) else {
        return Some(JsonChange { ops, ..change });
    };
    let peer = change.id.peer;
    let passed = u32::try_from(first.checked_sub(change.id.counter)?).ok()?;
    Some(JsonChange {
        id: loro::ID::new(peer, first),
        lamport: change.lamport.checked_add(passed)?,
        deps: vec![loro::ID::new(peer, first.checked_sub(1)?)],
        ops,
        ..change
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "vouching_tests.rs"]
mod tests;
