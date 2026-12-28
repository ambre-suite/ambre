//! The relay's numbers of a document's deltas, against the version each
//! one carries (`ambre-spec-op-authorship.md` section 3).
//!
//! The snapshot check of the Logic runtime keeps one per document it holds.
//! The Murmure runtime keeps one per channel document. So the type lives
//! here, in the one shared crate that joins Loro and the core types
//! (`SRV-083`, `RESID-010`).

use std::collections::{BTreeMap, BTreeSet};

use ambre_core::{Relay, Seq};
use loro::{Counter, LoroDoc, PeerID, VersionVector};

/// What a client learned of a document's sequenced deltas since its last
/// snapshot: the relay's number of each, and how far it carries its signer.
///
/// The check needs it to tell which operations a snapshot must hold, since a
/// snapshot names only the last delta it covers (`SRV-083`).
#[derive(Debug, Default)]
pub struct SeqLedger {
    /// The last sequence number a snapshot this client imported covers. The
    /// deltas at or below it are folded into `base`.
    floor: Seq<Relay>,
    /// The version the document held at `floor`.
    base: VersionVector,
    /// Each delta past `floor`: its PeerID and the counter it ends at, or
    /// `None` for a delta refused or unreadable, which carries nothing.
    ends: BTreeMap<Seq<Relay>, Option<(PeerID, Counter)>>,
    /// The deltas past `floor` this client left out for a reason of its own,
    /// which another client may not share. `ends` holds none of them, so each
    /// one is a gap.
    withheld: BTreeSet<Seq<Relay>>,
    /// The first delta the document holds as pending: it waits on an
    /// operation this client lacks, so no export carries it.
    pending: Option<Seq<Relay>>,
    /// The last seq the relay answered for. A number missing below it is one
    /// the relay holds no delta for.
    answered: Seq<Relay>,
}

impl SeqLedger {
    /// Start again from a snapshot covering every delta up to `covered`, after
    /// which the document stood at `base`. The deltas past `covered` already
    /// recorded stay.
    pub fn reset(&mut self, covered: Seq<Relay>, base: VersionVector) {
        self.floor = covered;
        self.base = base;
        self.ends = self.ends.split_off(&covered.next());
        self.withheld = self.withheld.split_off(&covered.next());
    }

    /// [`SeqLedger::reset`], for a snapshot that covers more than the floor.
    /// One that covers less changes nothing.
    pub fn raise_floor(&mut self, covered: Seq<Relay>, base: VersionVector) {
        if covered > self.floor {
            self.reset(covered, base);
        }
    }

    /// Record the delta the relay numbered `seq`. `payload` is `None` when the
    /// delta was refused. A seq of 0 is no relay's number and is ignored.
    pub fn record(
        &mut self,
        seq: Seq<Relay>,
        payload: Option<&ambre_core::Payload<ambre_core::DeltaBytes>>,
    ) {
        if seq == Seq::<Relay>::ZERO || seq <= self.floor {
            return;
        }
        let end = payload
            .and_then(|delta| LoroDoc::decode_import_blob_meta(delta.as_bytes(), false).ok())
            .and_then(|meta| {
                let mut peers = meta.partial_end_vv.iter();
                match (peers.next(), peers.next()) {
                    (Some((peer, end)), None) => Some((*peer, *end)),
                    _ => None,
                }
            });
        self.withheld.remove(&seq);
        self.ends.insert(seq, end);
    }

    /// Note the delta the relay numbered `seq` as missing here, though it
    /// arrived. A delta every client refuses is no gap: record it with no
    /// payload instead.
    pub fn withhold(&mut self, seq: Seq<Relay>) {
        if seq > self.floor && !self.ends.contains_key(&seq) {
            self.withheld.insert(seq);
        }
    }

    /// Note the delta the relay numbered `seq` as missing here, whatever was
    /// recorded of it. The document refused it, since it waits on an operation
    /// this client lacks (`AUTHOR-052`).
    pub fn leave_out(&mut self, seq: Seq<Relay>) {
        self.ends.remove(&seq);
        self.withhold(seq);
    }

    /// The first delta past the floor noted as missing by
    /// [`SeqLedger::withhold`], `None` when none is.
    #[must_use]
    pub fn first_withheld(&self) -> Option<Seq<Relay>> {
        self.withheld.first().copied()
    }

    /// The last seq a snapshot this client imported covers.
    #[must_use]
    pub fn floor(&self) -> Seq<Relay> {
        self.floor
    }

    /// Note the first delta that waits on an operation the document lacks, or
    /// `None` once none does (`AUTHOR-052`).
    pub fn pend(&mut self, first: Option<Seq<Relay>>) {
        self.pending = first;
    }

    /// The last seq this client holds with no gap below it, and with no
    /// pending delta at or below it (`AUTHOR-052`). A snapshot built here, a
    /// local copy and a confirmation cover up to it and no further.
    #[must_use]
    pub fn contiguous_end(&self) -> Seq<Relay> {
        let end = self.received_end();
        self.pending.map_or(end, |pending| {
            end.min(Seq::<Relay>::new(pending.get().saturating_sub(1)))
        })
    }

    /// Note that the relay answered with every delta it holds up to `last`.
    pub fn answer(&mut self, last: Seq<Relay>) {
        self.answered = self.answered.max(last);
    }

    /// The last seq with no delta left to come below it: each one is held, or
    /// the relay answered without it.
    #[must_use]
    pub fn settled_end(&self) -> Seq<Relay> {
        self.received_end().max(self.answered)
    }

    /// The last seq this client received with no gap below it, pending or
    /// not.
    fn received_end(&self) -> Seq<Relay> {
        let mut end = self.floor;
        for seq in self.ends.keys() {
            if *seq != end.next() {
                break;
            }
            end = *seq;
        }
        end
    }

    /// Fold every delta up to `covered` into the base, once a snapshot that
    /// covers them matched. A gap below `covered` leaves the ledger as it is.
    pub fn fold_through(&mut self, covered: Seq<Relay>) {
        if covered <= self.floor || self.contiguous_end() < covered {
            return;
        }
        self.base = self.version_at(covered);
        self.ends = self.ends.split_off(&covered.next());
        self.floor = covered;
    }

    /// The version the document held at the floor: what an earlier snapshot
    /// brought, which no delta past the floor traces.
    #[must_use]
    pub fn base(&self) -> &VersionVector {
        &self.base
    }

    /// The version every delta up to `covered` brings: what the snapshot at
    /// the floor held, and each accepted delta past it. An operation the relay
    /// never numbered is no part of it.
    #[must_use]
    pub fn version_at(&self, covered: Seq<Relay>) -> VersionVector {
        let mut version = self.base.clone();
        for (peer, end) in self.ends_through(covered) {
            if version.get(&peer).copied().unwrap_or(0) < end {
                version.insert(peer, end);
            }
        }
        version
    }

    /// The PeerID and the end counter of each readable delta past the floor,
    /// up to `covered`. A refused or unreadable delta carries none.
    pub fn ends_through(&self, covered: Seq<Relay>) -> impl Iterator<Item = (PeerID, Counter)> {
        self.ends.range(..=covered).filter_map(|(_, end)| *end)
    }
}

/// The unit tests of the ledger.
#[cfg(test)]
mod tests {
    use super::*;

    fn seq(n: u64) -> Seq<Relay> {
        Seq::<Relay>::new(n)
    }

    /// `AUTHOR-052`: a pending delta stops the end below it, below the floor
    /// too, and the end comes back once it lands. What the relay answered for
    /// counts as settled past a gap, and never as held.
    #[test]
    fn the_end_stops_below_a_pending_delta() {
        let mut ledger = SeqLedger::default();
        ledger.record(seq(1), None);
        ledger.record(seq(2), None);
        ledger.record(seq(4), None);
        assert_eq!(ledger.settled_end(), seq(2));
        ledger.answer(seq(4));
        assert_eq!(
            (ledger.contiguous_end(), ledger.settled_end()),
            (seq(2), seq(4))
        );
        ledger.pend(Some(seq(2)));
        assert_eq!(
            (ledger.contiguous_end(), ledger.settled_end()),
            (seq(1), seq(4))
        );
        ledger.raise_floor(seq(3), VersionVector::default());
        assert_eq!(
            ledger.contiguous_end(),
            seq(1),
            "a pending delta below the floor"
        );
        ledger.pend(None);
        assert_eq!(ledger.contiguous_end(), seq(4));
    }

    /// `AUTHOR-052`: a delta recorded, then refused since it waits, is a gap.
    #[test]
    fn a_delta_left_out_is_a_gap_though_it_was_recorded() {
        let mut ledger = SeqLedger::default();
        for n in 1..=3 {
            ledger.record(seq(n), None);
        }
        ledger.leave_out(seq(2));
        assert_eq!(
            (ledger.contiguous_end(), ledger.first_withheld()),
            (seq(1), Some(seq(2)))
        );
    }

    /// `AUTHOR-047`: a withheld delta is a gap that later deltas do not
    /// close. Its record closes it, and so does a snapshot that covers it. A
    /// delta recorded first is never withheld.
    #[test]
    fn a_withheld_delta_is_a_gap_until_it_is_recorded_or_covered() {
        let gapped = || {
            let mut ledger = SeqLedger::default();
            ledger.record(seq(1), None);
            ledger.withhold(seq(1));
            assert_eq!(ledger.first_withheld(), None, "recorded first");
            ledger.withhold(seq(2));
            ledger.record(seq(3), None);
            assert_eq!(
                (ledger.contiguous_end(), ledger.first_withheld()),
                (seq(1), Some(seq(2)))
            );
            ledger
        };
        let mut recorded = gapped();
        recorded.record(seq(2), None);
        assert_eq!(
            (recorded.contiguous_end(), recorded.first_withheld()),
            (seq(3), None)
        );
        let mut covered = gapped();
        covered.raise_floor(seq(2), VersionVector::default());
        assert_eq!(
            (covered.contiguous_end(), covered.first_withheld()),
            (seq(3), None)
        );
        covered.withhold(seq(2));
        assert_eq!(covered.first_withheld(), None, "covered at the floor");
    }
}
