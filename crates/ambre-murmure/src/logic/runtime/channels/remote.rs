//! The deltas and snapshots the relay delivers to an open channel.

use super::*;
use crate::Order;
use crate::logic::delta::{self, LeftOut};
use crate::{ChannelState, MurmureError, OpeningChannel, Refusal, Signer};
use ambre_bus::SnapshotVerdict;
use ambre_bus::{Relay, Seq, SignedDelta};
use ambre_core::id::{Channel, Document, Id, Segment, Space};
use ambre_crdt::ledger::SeqLedger;

/// The verdict of a channel on a snapshot of a document it holds, against its
/// own copy.
fn checked_by(
    channel: &ChannelState,
    document_id: Id<Document>,
    covered: Seq<Relay>,
    payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
) -> SnapshotVerdict {
    channel
        .check_snapshot(document_id, covered, payload)
        .unwrap_or_else(|e| {
            tracing::warn!("Logic: check of {document_id} failed: {e}");
            SnapshotVerdict::Unchecked
        })
}

impl<D> Runtime<D> {
    /// The snapshot of a channel document, for the relay's compaction, with
    /// the last delta it folds in (`SRV-083`).
    pub fn channel_snapshot(
        &self,
        document_id: Id<Document>,
    ) -> Option<(ambre_core::Payload<ambre_core::SnapshotBytes>, Seq<Relay>)> {
        let channel = self.channels.values().find(|c| c.holds(document_id))?;
        if channel.meta_id().document_id() == document_id {
            return self.header_snapshot(document_id);
        }
        let payload = channel
            .numbered_snapshot(document_id)
            .map_err(|e| tracing::warn!("Logic: snapshot of {document_id} failed: {e}"))
            .ok()?;
        let covered = self
            .channel_ledgers
            .get(&document_id)
            .map_or(Seq::<Relay>::ZERO, SeqLedger::contiguous_end);
        Some((payload, covered))
    }

    /// Check a snapshot of a channel or a space document against what this
    /// client holds (the Murmure segments spec). A document it opens is
    /// checked against the deltas that came (`MURMURE-950`).
    ///
    /// Every path answers. The open of a document that held a snapshot back is
    /// ready only once the verdict lands (`AUTHOR-050`). So one this client
    /// cannot check is [`SnapshotVerdict::Unchecked`], never left out.
    #[must_use]
    pub fn check_murmure_snapshot(
        &mut self,
        document_id: Id<Document>,
        covered: Seq<Relay>,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
        purpose: ambre_bus::SnapshotPurpose,
    ) -> SnapshotVerdict {
        let ledger = self.channel_ledgers.get(&document_id);
        let floor = ledger.map_or(Seq::<Relay>::ZERO, SeqLedger::floor);
        if covered < floor {
            return SnapshotVerdict::Unchecked;
        }
        match purpose {
            ambre_bus::SnapshotPurpose::Open => {
                self.check_opening_snapshot(document_id, covered, payload)
            }
            ambre_bus::SnapshotPurpose::Confirm => {
                self.check_held_snapshot(document_id, covered, payload)
            }
        }
    }

    /// The verdict on a snapshot the open of `document_id` held back.
    fn check_opening_snapshot(
        &self,
        document_id: Id<Document>,
        covered: Seq<Relay>,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) -> SnapshotVerdict {
        let space = Id::<Space>::from_document(document_id);
        if let Some(opening) = self.space_opening.get(&space) {
            let checked = delta::Checked::Binary(delta::Binary::Space);
            let kept = opening.payloads.iter().map(Into::into);
            return delta::vouch(document_id, checked, kept, covered, payload);
        }
        let opening = self.opening.values().flatten();
        if let Some(opening) = opening.into_iter().find(|o| o.expects(document_id)) {
            return opening.check_snapshot(document_id, covered, payload);
        }
        let Some(channel) = self.channels.values().find(|c| c.holds(document_id)) else {
            return SnapshotVerdict::Unchecked;
        };
        channel
            .check_arriving(document_id, covered, payload)
            .unwrap_or_else(|| checked_by(channel, document_id, covered, payload))
    }

    /// The verdict on a snapshot another member uploaded while this client
    /// holds the document. A match folds the deltas it covers.
    fn check_held_snapshot(
        &mut self,
        document_id: Id<Document>,
        covered: Seq<Relay>,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) -> SnapshotVerdict {
        if let Some(verdict) = self.check_header_snapshot(document_id, covered, payload) {
            return verdict;
        }
        let Some(channel) = self.channels.values().find(|c| c.holds(document_id)) else {
            return SnapshotVerdict::Unchecked;
        };
        let end = self
            .channel_ledgers
            .get(&document_id)
            .map_or(Seq::<Relay>::ZERO, SeqLedger::contiguous_end);
        // A fold is checked against the amendments this copy folds in.
        let lacking = self.segment_lacking(channel, Id::<Segment>::from_document(document_id));
        if end < covered || lacking.is_some() {
            return SnapshotVerdict::Unchecked;
        }
        let verdict = checked_by(channel, document_id, covered, payload);
        if matches!(verdict, SnapshotVerdict::Match { .. })
            && let Some(ledger) = self.channel_ledgers.get_mut(&document_id)
        {
            ledger.fold_through(covered);
        }
        verdict
    }

    /// Note the relay's number of a delta for a channel or a space document,
    /// open or opening. A document neither holds is not noted.
    pub fn record_channel_seq(
        &mut self,
        document_id: Id<Document>,
        seq: Seq<Relay>,
        payload: Option<&ambre_core::Payload<ambre_core::DeltaBytes>>,
    ) {
        if self.holds_murmure(document_id) {
            self.channel_ledgers
                .entry(document_id)
                .or_default()
                .record(seq, payload);
        }
    }

    /// Note a delta for a channel or a space document as missing here. The
    /// directory of this client does not name its signer, and the directory
    /// of another client may. No snapshot, fold or confirmation then passes
    /// it, so the relay keeps it (`AUTHOR-047`).
    ///
    /// A delta whose every operation the document holds is no gap, and is
    /// noted as any other. The relay sends each session its own deltas back,
    /// and the first one of a new space returns before its directory is read.
    pub fn withhold_delta(&mut self, document_id: Id<Document>, delta: &SignedDelta) {
        if !self.holds_murmure(document_id) {
            return;
        }
        let held = self.held_doc(document_id).is_some_and(|doc| {
            crate::logic::delta::end_of(&delta.payload, delta.peer)
                .is_some_and(|end| doc.oplog_vv().get(&delta.peer.get()).copied() >= Some(end))
        });
        if held {
            return self.record_channel_seq(document_id, delta.seq, Some(&delta.payload));
        }
        self.channel_ledgers
            .entry(document_id)
            .or_default()
            .withhold(delta.seq);
    }

    /// Note deltas of a `meta` or a space document as missing here. Each one
    /// waits on an operation the document lacks, so the document refused it.
    /// No snapshot, fold or confirmation passes the first one, and a reopen
    /// asks for it again (`AUTHOR-052`).
    ///
    /// The user is told when no number is missing below the first one
    /// (`AUTHOR-025`). A delta left out is itself a missing number, so the
    /// ones after it tell nothing more.
    ///
    /// A delta refused for good is no gap, and carries nothing. One whose
    /// signer the directory does not name stays as
    /// [`withhold_delta`](Self::withhold_delta) noted it.
    pub(crate) fn leave_out(&mut self, document_id: Id<Document>, left: &[LeftOut]) {
        for (seq, refusal) in left {
            if !matches!(refusal, Refusal::Waiting | Refusal::Unattributed) {
                self.record_channel_seq(document_id, *seq, None);
            }
        }
        let waiting: Vec<Seq<Relay>> = left
            .iter()
            .filter(|(_, refusal)| *refusal == Refusal::Waiting)
            .map(|(seq, _)| *seq)
            .collect();
        let Some((first, ledger)) = waiting
            .iter()
            .min()
            .zip(self.channel_ledgers.get_mut(&document_id))
        else {
            return;
        };
        let told = *first <= ledger.settled_end().next();
        for seq in &waiting {
            ledger.leave_out(*seq);
        }
        if told {
            self.emit(UiEvent::SyncWarning {
                document_id,
                code: ambre_bus::sync_warning::SyncWarningCode::DocumentUnreadable,
            });
        }
    }

    /// Tell the user of each document of an open channel that is cut and not
    /// told yet (`MURMURE-957`).
    pub(super) fn tell_cut(&mut self, channel_id: Id<Channel>) {
        let channel = self.channels.get_mut(&channel_id);
        for document_id in channel.map(ChannelState::take_cut).unwrap_or_default() {
            self.emit(UiEvent::SyncWarning {
                document_id,
                code: ambre_bus::sync_warning::SyncWarningCode::DocumentUnreadable,
            });
        }
    }

    /// The open document of `document_id`, in a channel or as a space.
    fn held_doc(&self, document_id: Id<Document>) -> Option<&loro::LoroDoc> {
        let space = self.spaces.get(&Id::<Space>::from_document(document_id));
        space.map(|space| space.state.doc()).or_else(|| {
            self.channels
                .values()
                .find_map(|channel| channel.doc(document_id))
        })
    }

    /// The document, `segment` or its amendments, that this client holds
    /// without a delta it left out for want of a named signer (`AUTHOR-047`).
    pub(crate) fn segment_lacking(
        &self,
        channel: &ChannelState,
        segment: Id<Segment>,
    ) -> Option<Id<Document>> {
        [Some(segment.document_id()), channel.amendments_id(segment)]
            .into_iter()
            .flatten()
            .find(|id| {
                self.channel_ledgers
                    .get(id)
                    .is_some_and(|ledger| ledger.first_withheld().is_some())
            })
    }

    /// Note a snapshot the relay served for a channel or a space document.
    /// A reopen resumes after the deltas it covers (`RESID-010`).
    pub fn note_murmure_snapshot(
        &mut self,
        document_id: Id<Document>,
        covered: Seq<Relay>,
        snapshot: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) {
        if self.holds_murmure(document_id) {
            self.channel_ledgers
                .entry(document_id)
                .or_default()
                .raise_floor(covered, crate::logic::sequence::version_of(snapshot));
        }
    }

    /// Apply remote payloads to the channel that holds `document_id`
    /// (the Murmure engine spec), each with where the relay placed it.
    /// Returns `false` when no open channel holds it, so the caller reports
    /// the drop as it does for a document.
    pub fn apply_channel_remote(
        &mut self,
        document_id: Id<Document>,
        payloads: &[(Option<Order>, ambre_core::LoroPayloadRef<'_>)],
    ) -> bool {
        // A channel still opening keeps the bytes until the document is ready.
        if let Some(opening) = self
            .opening
            .values_mut()
            .flatten()
            .find(|o| o.expects(document_id))
        {
            for &(order, payload) in payloads {
                trace_receipt(document_id, opening.receive_at(document_id, order, payload));
            }
            return true;
        }
        let Some((&channel_id, channel)) = self
            .channels
            .iter_mut()
            .find(|(_, channel)| channel.holds(document_id))
        else {
            return false;
        };
        let mut events = Vec::new();
        for &(order, payload) in payloads {
            match channel.apply_remote_at(document_id, order, payload) {
                Ok(produced) => events.extend(produced),
                Err(error) => {
                    tracing::warn!("Logic: delta for {document_id} refused: {error}");
                }
            }
        }
        // One segment answers with its whole list, so only the last answer of
        // a batch is news to the view.
        if !events.is_empty() {
            for event in threads::latest_answers(events) {
                self.emit(UiEvent::Channel { channel_id, event });
            }
            self.emit_count(channel_id);
        }
        self.tell_pins(channel_id);
        self.follow_close(channel_id);
        true
    }

    /// Apply signed deltas to the channel that holds `document_id`, each
    /// through the authorship check of the engine (the Murmure engine spec).
    /// A refused delta changes nothing, and still counts as delivered. One
    /// from a newer build asks the user to update. Returns `false` when no
    /// open or opening channel holds the document.
    pub fn apply_channel_signed(
        &mut self,
        document_id: Id<Document>,
        deltas: &[SignedDelta],
    ) -> bool {
        let signer = |delta: &SignedDelta| Signer {
            nonce: delta.nonce,
            peer: delta.peer,
            user: delta.user,
        };
        let mut verdicts = Vec::with_capacity(deltas.len());
        let mut open = None;
        if let Some(opening) = self
            .opening
            .values_mut()
            .flatten()
            .find(|o| o.expects(document_id))
        {
            // A segment still opening is checked once it is ready, against
            // its registry then.
            for delta in deltas {
                let kept =
                    opening.receive_signed(document_id, delta.seq, &delta.payload, signer(delta));
                verdicts.push(kept.map(|()| Vec::new()));
            }
        } else if let Some((&channel_id, channel)) = self
            .channels
            .iter_mut()
            .find(|(_, channel)| channel.holds(document_id))
        {
            for delta in deltas {
                verdicts.push(channel.apply_signed(
                    document_id,
                    delta.seq,
                    &delta.payload,
                    signer(delta),
                ));
            }
            open = Some(channel_id);
        } else {
            return false;
        }
        // A segment counts such a delta as refused: another member holds what
        // it waits on, and one member alone would hold its close open. The
        // user is told (`MURMURE-957`).
        let opening = self.opening.values().flatten();
        let meta = opening
            .map(OpeningChannel::meta_id)
            .chain(self.channels.values().map(ChannelState::meta_id))
            .any(|id| id.document_id() == document_id);
        let mut waiting = Vec::new();
        let mut events = Vec::new();
        let mut outdated = false;
        let mut fresh = None;
        let mut cues = Vec::new();
        for (delta, verdict) in deltas.iter().zip(verdicts) {
            let accepted = verdict.is_ok();
            self.line_held(&delta.payload);
            if accepted && open.is_some() {
                fresh = self.news_of(delta).map_or(fresh, |mention| {
                    Some(mention.max(fresh.unwrap_or_default()))
                });
                cues.extend(self.cue_of(delta));
            }
            if delta.user.is_some() {
                self.record_channel_seq(document_id, delta.seq, accepted.then_some(&delta.payload));
            } else {
                self.withhold_delta(document_id, delta);
            }
            match verdict {
                Ok(produced) => events.extend(produced),
                Err(error) => {
                    outdated |= matches!(&error, MurmureError::Refused(r) if r.asks_update());
                    if matches!(&error, MurmureError::Refused(Refusal::Waiting)) {
                        waiting.push((delta.seq, Refusal::Waiting));
                    }
                    // The refusal names the rule, never a byte of the
                    // payload (`ZK-001`).
                    tracing::warn!(
                        "Logic: refused a delta on doc {document_id} (user {:?}): {error}",
                        delta.user
                    );
                }
            }
        }
        if meta {
            self.leave_out(document_id, &waiting);
        } else if let Some(channel_id) = open {
            if let Some(channel) = self.channels.get_mut(&channel_id) {
                channel.note_cut(document_id, &waiting);
            }
            self.tell_cut(channel_id);
        }
        if outdated {
            self.emit(UiEvent::UpdateRequired);
        }
        // One segment answers with its whole list, so only the last answer of
        // a batch is news to the view.
        if let Some(channel_id) = open.filter(|_| !events.is_empty()) {
            for event in threads::latest_answers(events) {
                self.emit(UiEvent::Channel { channel_id, event });
            }
            self.emit_count(channel_id);
        }
        if let Some(channel_id) = open {
            // Taken on every batch, so a message never outlives its own.
            let message = self
                .channels
                .get_mut(&channel_id)
                .and_then(ChannelState::take_arrived);
            if let Some(mention) = fresh {
                self.emit(UiEvent::NewMessage {
                    channel_id,
                    mention,
                    message,
                });
            }
            for cue in cues {
                self.emit(UiEvent::CallCue { channel_id, cue });
            }
            self.tell_pins(channel_id);
            self.follow_close(channel_id);
        }
        true
    }
}
