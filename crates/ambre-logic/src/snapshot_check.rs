//! The snapshot check: a snapshot's operations against the signed deltas it
//! claims to fold in (`ambre-spec-op-authorship.md` section 3).
//!
//! A snapshot is built by one member and read by all. Nothing signs its
//! operations one by one, so a reader holding the deltas compares the two
//! before vouching for it (`AUTHOR-016`, `AUTHOR-017`). The check imports the
//! snapshot into a document of its own and never writes the live one
//! (`AUTHOR-018`).
//!
//! Loro keeps the sender's cut of a run of operations on every path tried, but
//! nothing promises it. A cut that differed would read as a forgery. So both
//! sides are cut at the union of their boundaries, Loro slices each piece
//! itself, and the two sides compare piece by piece.

use std::collections::BTreeSet;

use ambre_bus::{SnapshotPurpose as Purpose, SnapshotVerdict as Outcome};
use ambre_core::crdt::CrdtName as _;
use ambre_core::{Relay, Seq};
use ambre_crdt::ledger::SeqLedger;
use loro::{
    Counter, IdSpan, Lamport, LoroDoc, LoroValue, PeerID, ValueOrContainer, VersionVector,
    json::JsonChange,
};

/// Check `snapshot`, which claims to fold in every delta up to `covered`,
/// against the document `own` and what `ledger` recorded. `own` is only read.
pub(crate) fn check_snapshot(
    own: &LoroDoc,
    ledger: &SeqLedger,
    snapshot: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    covered: Seq<Relay>,
    purpose: Purpose,
) -> Outcome {
    if covered < ledger.floor() {
        return Outcome::Unchecked;
    }
    if purpose == Purpose::Confirm && ledger.contiguous_end() < covered {
        return Outcome::Unchecked;
    }
    let theirs = LoroDoc::new();
    if theirs.import(snapshot.as_bytes()).is_err() {
        return Outcome::Mismatch;
    }
    let their_vv = theirs.oplog_vv();
    let held = |vv: &VersionVector, peer: &PeerID| vv.get(peer).copied().unwrap_or(0);

    // A delta the snapshot claims to cover, and does not hold.
    let omits = ledger
        .ends_through(covered)
        .any(|(peer, end)| held(&their_vv, &peer) < end);
    if omits {
        return Outcome::Mismatch;
    }
    // What an earlier snapshot brought cannot be traced to a delta here.
    if ledger
        .base()
        .iter()
        .any(|(peer, end)| held(&their_vv, peer) < *end)
    {
        return Outcome::Unchecked;
    }

    let own_vv = own.oplog_vv();
    let peers: BTreeSet<PeerID> = own_vv.keys().chain(their_vv.keys()).copied().collect();
    let mut extras = Vec::new();
    for peer in peers {
        let ours = held(&own_vv, &peer);
        let theirs_end = held(&their_vv, &peer);
        let common = ours.min(theirs_end);
        if common > 0 {
            match same_operations(own, &theirs, peer, common) {
                Some(true) => {}
                Some(false) => return Outcome::Mismatch,
                None => return Outcome::Unchecked,
            }
        }
        if theirs_end > ours {
            match registry_entry(&theirs, peer) {
                Some(entry) => extras.push((
                    ambre_core::PeerId::new(peer),
                    ambre_core::Payload::<ambre_core::PeerEntryBytes>::new(entry),
                )),
                None => return Outcome::Unchecked,
            }
        }
    }
    Outcome::Match { extras }
}

/// The registry entry `doc` holds for `peer` (`AUTHOR-019`).
fn registry_entry(doc: &LoroDoc, peer: PeerID) -> Option<Vec<u8>> {
    match doc
        .get_map(ambre_core::crdt::FoundationRoot::Peers.as_str())
        .get(ambre_core::PeerKey::of(ambre_core::PeerId::new(peer)).as_str())
    {
        Some(ValueOrContainer::Value(LoroValue::Binary(bytes))) => Some(bytes.to_vec()),
        _ => None,
    }
}

/// One slice of operations, in a form that does not depend on how a peer
/// stored the run it belongs to.
#[derive(Debug, PartialEq)]
struct Piece {
    start: Counter,
    lamport: Lamport,
    deps: Vec<String>,
    container: String,
    content: serde_json::Value,
}

/// Whether `a` and `b` hold the same operations of `peer` below `end`. `None`
/// when Loro answers in a shape the comparison does not expect.
fn same_operations(a: &LoroDoc, b: &LoroDoc, peer: PeerID, end: Counter) -> Option<bool> {
    let span = IdSpan::new(peer, 0, end);
    let changes_a = a.export_json_in_id_span(span);
    let changes_b = b.export_json_in_id_span(span);
    let mut cuts: BTreeSet<Counter> = BTreeSet::new();
    for change in changes_a.iter().chain(&changes_b) {
        cuts.extend(change.ops.iter().map(|op| op.counter));
    }
    cuts.insert(end);
    Some(pieces(a, peer, &changes_a, &cuts)? == pieces(b, peer, &changes_b, &cuts)?)
}

/// The operations of `changes`, cut at every counter of `cuts`. An operation
/// a cut falls inside is exported again piece by piece, so Loro slices it.
fn pieces(
    doc: &LoroDoc,
    peer: PeerID,
    changes: &[JsonChange],
    cuts: &BTreeSet<Counter>,
) -> Option<Vec<Piece>> {
    let mut out = Vec::new();
    let starts: Vec<Counter> = changes
        .iter()
        .flat_map(|change| change.ops.iter().map(|op| op.counter))
        .collect();
    let mut index = 0;
    for change in changes {
        for op in &change.ops {
            index += 1;
            let op_end = match starts.get(index) {
                Some(next) => *next,
                None => *cuts.last()?,
            };
            // Loro hands the operations in counter order. A start past the
            // end names no span, and the check answers it unreadable rather
            // than panic (audit `W433`).
            let first = op.counter.checked_add(1)?;
            if first > op_end {
                return None;
            }
            let inner: Vec<Counter> = cuts.range(first..op_end).copied().collect();
            if inner.is_empty() {
                out.push(piece(change, op.counter, op)?);
                continue;
            }
            let mut from = op.counter;
            for to in inner.into_iter().chain(std::iter::once(op_end)) {
                let sliced = doc.export_json_in_id_span(IdSpan::new(peer, from, to));
                let [single] = sliced.as_slice() else {
                    return None;
                };
                let [sliced_op] = single.ops.as_slice() else {
                    return None;
                };
                out.push(piece(single, sliced_op.counter, sliced_op)?);
                from = to;
            }
        }
    }
    Some(out)
}

/// One operation of `change` as a [`Piece`].
fn piece(change: &JsonChange, start: Counter, op: &loro::json::JsonOp) -> Option<Piece> {
    let offset = u32::try_from(start.checked_sub(change.id.counter)?).ok()?;
    let deps = if start == change.id.counter {
        let mut deps: Vec<String> = change.deps.iter().map(ToString::to_string).collect();
        // Equal strings are identical, so the unstable sort gives the same
        // order, and it shares the copy of the sort Main links for strings.
        deps.sort_unstable();
        deps
    } else {
        vec![loro::ID::new(change.id.peer, start - 1).to_string()]
    };
    Some(Piece {
        start,
        lamport: change.lamport.checked_add(offset)?,
        deps,
        container: op.container.to_string(),
        content: serde_json::to_value(&op.content).ok()?,
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "snapshot_check_tests.rs"]
mod tests;
