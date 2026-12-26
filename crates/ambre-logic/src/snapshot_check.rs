//! The snapshot check: a snapshot's operations against the signed deltas it
//! claims to fold in (`ambre-spec-op-authorship.md` section 3).
//!
//! A snapshot is built by one member and read by all. Nothing signs its
//! operations one by one, so a reader holding the deltas compares the two
//! before vouching for it (`AUTHOR-016`, `AUTHOR-017`). The check imports the
//! snapshot into a document of its own and never writes the live one
//! (`AUTHOR-018`).
//!
//! The relay may have dropped the deltas of the author of the snapshot, which
//! that author confirmed alone (`SRV-130`). A delta another member wrote on
//! top of them then waits in the document, and Loro shows none of it. The
//! check reads such a delta on a copy, over the operations it waits on as the
//! snapshot holds them (`AUTHOR-049`).

use std::collections::BTreeSet;

use ambre_bus::{SnapshotPurpose as Purpose, SnapshotVerdict as Outcome};
use ambre_core::crdt::CrdtName as _;
use ambre_core::{Relay, Seq};
use ambre_crdt::ledger::SeqLedger;
use ambre_crdt::operations::same_operations;
use loro::{ExportMode, IdSpan, LoroDoc, LoroValue, PeerID, ValueOrContainer, VersionVector};

use crate::waiting::Waiting;

/// Check `snapshot`, which claims to fold in every delta up to `covered`,
/// against the document `own`, what `ledger` recorded and the deltas that
/// wait. `own` is only read.
pub(crate) fn check_snapshot(
    own: &LoroDoc,
    ledger: &SeqLedger,
    waiting: &Waiting,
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

    let (landed, own_vv) = match land(own, &theirs, waiting, covered) {
        Ok(None) => (None, own.oplog_vv()),
        Ok(Some((copy, signed))) => (Some(copy), signed),
        Err(()) => return Outcome::Unchecked,
    };
    let own = landed.as_ref().unwrap_or(own);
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

/// A copy of `own` where each delta of `waiting` up to `covered` landed, with
/// how far a signed delta accounts for each PeerID there. `None` when no such
/// delta waits.
///
/// `theirs` lends the operations a delta waits on, and they count as signed by
/// no one: the check still names them as extras. So a snapshot gains nothing
/// by moving an operation of another member into what it lends.
///
/// # Errors
/// When Loro refuses an export or an import of what it handed out itself.
fn land(
    own: &LoroDoc,
    theirs: &LoroDoc,
    waiting: &Waiting,
    covered: Seq<Relay>,
) -> Result<Option<(LoroDoc, VersionVector)>, ()> {
    let mut deltas = waiting.through(covered).peekable();
    if deltas.peek().is_none() {
        return Ok(None);
    }
    let copy = own.fork();
    let mut signed = own.oplog_vv();
    for delta in deltas {
        let meta = LoroDoc::decode_import_blob_meta(delta.as_bytes(), false).map_err(|_| ())?;
        let held = copy.oplog_vv();
        // The snapshot lacks what the delta waits on, so the delta stays
        // unread, and its operations stay extras.
        let Some(needed) = theirs.frontiers_to_vv(&meta.start_frontiers) else {
            continue;
        };
        let lent: Vec<IdSpan> = needed
            .iter()
            .map(|(peer, end)| (*peer, held.get(peer).copied().unwrap_or(0), *end))
            .filter(|(_, from, end)| from < end)
            .map(|(peer, from, end)| IdSpan::new(peer, from, end))
            .collect();
        if !lent.is_empty() {
            let bytes = theirs
                .export(ExportMode::updates_in_range(lent))
                .map_err(|_| ())?;
            copy.import(&bytes).map_err(|_| ())?;
        }
        let before = copy.oplog_vv();
        copy.import(delta.as_bytes()).map_err(|_| ())?;
        for (peer, end) in meta.partial_end_vv.iter() {
            let through = signed.get(peer).copied().unwrap_or(0);
            // An operation the snapshot lent already hides what the delta
            // says of it, so the delta accounts for none of it.
            if before.get(peer).copied().unwrap_or(0) <= through && *end > through {
                signed.insert(*peer, *end);
            }
        }
    }
    Ok(Some((copy, signed)))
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

/// The unit tests of this module.
#[cfg(test)]
#[path = "snapshot_check_tests.rs"]
mod tests;
