// ambre-murmure/src/logic/runtime/segments.rs
// ============================================================================
// The close of a full segment (the Murmure segments spec). A send that fills
// the active segment asks the Sync worker to close it, the relay names the
// successor, and `meta` records the answer. A member who did not write the
// close follows it from `meta`, and a closed channel watches the new segment.
// The closing segment then finalizes: the lease holder seals its shallow
// snapshot, and `meta` marks it final. Its amendments fold in later, the
// same way, under a fold lease.
// ============================================================================

use super::*;

use std::collections::HashMap;

use ambre_bus::{Relay, Seq, SyncCommand};
use ambre_core::id::{Channel, Document, Id, Segment, User};
use ambre_crdt::ledger::SeqLedger;

use crate::logic::error::MurmureError;
use crate::message::{MurmureCommand, MurmureEvent};
use ambre_bus::{Authored, ChannelDocument, ChannelDocumentKind, FoldAnswer, Instant, LeaseAnswer};

/// The refused deltas of each segment of a channel, in the order they left.
pub(super) type Refused = HashMap<Id<Document>, Vec<ambre_core::Payload<ambre_core::DeltaBytes>>>;

impl<D> Runtime<D> {
    /// Ask the Sync worker to close the active segment of `channel_id` once
    /// a send filled it. The engine asks once, until an answer.
    pub(crate) fn close_if_full(&mut self, channel_id: Id<Channel>) {
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        let Some(closing) = channel.wants_close() else {
            return;
        };
        let meta = channel.meta_id();
        self.closing_segments.insert(channel_id);
        // A close that failed may still have registered its successor, so a
        // second ask names the same one (`SYNC-164`). The first ask mints a
        // fresh identifier.
        let successor = *self
            .close_successors
            .entry(channel_id)
            .or_insert_with(Id::mint);
        self.ask(SyncCommand::CloseSegment {
            channel_id,
            meta,
            closing,
            successor,
        });
    }

    /// This client rotated the key of `document_id`. When it is the `meta` of
    /// a held channel, its active segment closes at the next tick (the
    /// Murmure channels spec).
    pub fn key_rotated(&mut self, document_id: Id<Document>) {
        if let Some(channel) = self
            .channels
            .values_mut()
            .find(|channel| channel.meta_id().document_id() == document_id)
        {
            channel.key_rotated();
        }
    }

    /// The relay closed `closing` into `active`. `meta` records it, and the
    /// successor opens: this client's own when it created it, the winner's
    /// otherwise.
    pub fn segment_closed(
        &mut self,
        channel_id: Id<Channel>,
        closing: Id<Segment>,
        active: Id<Segment>,
        successor: crate::Successor,
    ) {
        if !self.closing_segments.remove(&channel_id) {
            return;
        }
        self.close_successors.remove(&channel_id);
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        let meta_id = channel.meta_id();
        let closed = match channel.close_into(closing, active, successor) {
            Ok(closed) => closed,
            Err(error) => {
                channel.close_refused();
                tracing::warn!("Logic: close of {closing} on {channel_id} refused: {error}");
                return;
            }
        };
        let meta = channel.meta_id().document_id();
        self.ask(SyncCommand::SendUpdate {
            document_id: meta,
            payload: closed.meta,
            summary: None,
        });
        // The created successor is held already, and its whole content leaves
        // as its first update once its identity lands. A fetched one is
        // pending until its bytes are in.
        if successor == crate::Successor::Created || closed.fetch.is_some() {
            self.ask(super::channels::open_in_channel(
                meta_id,
                active.document_id(),
            ));
        }
    }

    /// The close of `closing` failed. The next send that finds the segment
    /// full asks again.
    pub fn segment_close_failed(
        &mut self,
        channel_id: Id<Channel>,
        closing: Id<Segment>,
        failure: ambre_bus::ApiFailure,
    ) {
        self.closing_segments.remove(&channel_id);
        tracing::warn!("Logic: close of {closing} on {channel_id} failed: {failure:?}");
        if let Some(channel) = self.channels.get_mut(&channel_id) {
            channel.close_refused();
        }
    }

    /// Drive the finalization of the closing segment of `channel_id` at
    /// `now`: ask for its lease when due. The final snapshot goes to the
    /// Sync worker once this copy holds every delta up to the horizon.
    pub(crate) fn drive_finalization(&mut self, channel_id: Id<Channel>, now: Instant<Authored>) {
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        if let Some(segment) = channel.lease_to_ask(now) {
            self.ask(SyncCommand::TakeFinalizeLease {
                channel_id,
                segment,
            });
            return;
        }
        let Some(closing) = channel.finalizing_id() else {
            return;
        };
        let covered = self
            .channel_ledgers
            .get(&closing.document_id())
            .map_or(Seq::<Relay>::ZERO, SeqLedger::contiguous_end);
        match channel.final_snapshot(now, covered) {
            Ok(Some(snapshot)) => self.ask(SyncCommand::FinalizeSegment {
                channel_id,
                segment: snapshot.segment,
                lease: snapshot.lease,
                horizon: snapshot.horizon,
                payload: snapshot.payload,
            }),
            Ok(None) => {}
            Err(error) => {
                channel.finalize_failed(closing);
                tracing::warn!("Logic: final snapshot of {closing} refused: {error}");
            }
        }
    }

    /// The relay answered the lease request for `segment`.
    pub fn finalize_lease_answered(
        &mut self,
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        answer: LeaseAnswer,
    ) {
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        match answer {
            LeaseAnswer::Granted {
                lease,
                horizon,
                expires_in,
            } => channel.lease_granted(segment, lease, horizon, expires_in),
            LeaseAnswer::Deferred { retry_in } => channel.lease_deferred(segment, retry_in),
            // The member who finalized it left before `meta` said so.
            LeaseAnswer::Final => self.segment_finalized(channel_id, segment),
        }
    }

    /// The relay accepted the final snapshot of `segment`: `meta` marks it
    /// final, and the delta leaves for the other members.
    pub fn segment_finalized(&mut self, channel_id: Id<Channel>, segment: Id<Segment>) {
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        // A segment finalized again is final in `meta` already.
        let meta = match channel.mark_final(segment) {
            Ok(Some(meta)) => meta,
            Ok(None) => return,
            Err(error) => {
                // An answer can come before this client's identity on `meta`,
                // and nobody else would ask: the lease is asked again.
                channel.finalize_failed(segment);
                tracing::warn!("Logic: final mark of {segment} on {channel_id} refused: {error}");
                return;
            }
        };
        let document_id = channel.meta_id().document_id();
        self.ask(SyncCommand::SendUpdate {
            document_id,
            payload: meta,
            summary: None,
        });
    }

    /// A lease request or a commit of `segment` failed. A copy that withdrew
    /// leaves the segment to another member; any other failure asks again
    /// later.
    pub fn segment_finalize_failed(
        &mut self,
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        end: ambre_core::FinalizeEnd,
        failure: ambre_bus::ApiFailure,
    ) {
        tracing::warn!("Logic: finalization of {segment} on {channel_id} failed: {failure:?}");
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        match end {
            ambre_core::FinalizeEnd::Withdrawn => channel.finalize_withdrawn(segment),
            ambre_core::FinalizeEnd::Failed => channel.finalize_failed(segment),
        }
    }

    /// Drive the fold of the amendments of a final segment of `channel_id` at
    /// `now`: ask for its lease when due. The fold snapshot goes to the Sync
    /// worker once this copy holds the amendments the lease names. A copy
    /// that left a delta out folds nothing: the fold would erase that delta
    /// (`AUTHOR-047`).
    pub(crate) fn drive_fold(&mut self, channel_id: Id<Channel>, now: Instant<Authored>) {
        let lacking = self
            .channels
            .get(&channel_id)
            .and_then(|channel| self.segment_lacking(channel, channel.fold_candidate()?));
        if lacking.is_some() {
            return;
        }
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        if let Some(segment) = channel.fold_lease_to_ask(now) {
            return self.ask(SyncCommand::TakeFoldLease {
                channel_id,
                segment,
            });
        }
        match channel.fold_snapshot(now) {
            Ok(Some(fold)) => self.ask(SyncCommand::FoldSegment {
                channel_id,
                segment: fold.segment,
                lease: fold.lease,
                horizon: fold.horizon,
                amendments_seq: fold.amendments_seq,
                payload: fold.payload,
            }),
            Ok(None) => {}
            Err(error) => tracing::warn!("Logic: fold snapshot on {channel_id} refused: {error}"),
        }
    }

    /// The relay answered the fold lease request for `segment`.
    pub fn fold_lease_answered(
        &mut self,
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        answer: FoldAnswer,
    ) {
        if let Some(channel) = self.channels.get_mut(&channel_id) {
            channel.fold_answered(segment, answer);
        }
    }

    /// The relay took the fold of `segment`; another member's check settles
    /// it.
    pub fn segment_folded(&mut self, channel_id: Id<Channel>, segment: Id<Segment>) {
        if let Some(channel) = self.channels.get_mut(&channel_id) {
            channel.fold_committed(segment);
        }
    }

    /// A fold lease request or a fold commit of `segment` failed: it is asked
    /// again later.
    pub fn segment_fold_failed(
        &mut self,
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        failure: ambre_bus::ApiFailure,
    ) {
        tracing::warn!("Logic: fold of {segment} on {channel_id} failed: {failure:?}");
        if let Some(channel) = self.channels.get_mut(&channel_id) {
            channel.fold_failed(segment);
        }
    }

    /// This client's confirmation settled the fold of the segment
    /// `document_id`, and the relay erased `amendments` (`SRV-211`). `meta`
    /// marks them folded, and the delta leaves for the other members.
    pub fn amendments_folded(&mut self, document_id: Id<Document>, amendments: Id<Document>) {
        let Some((&channel_id, channel)) = self
            .channels
            .iter_mut()
            .find(|(_, channel)| channel.holds(document_id))
        else {
            return;
        };
        let segment = Id::<Segment>::from_document(document_id);
        match channel.mark_folded(segment, amendments) {
            Ok(Some(payload)) => {
                let meta = channel.meta_id().document_id();
                self.ask(SyncCommand::SendUpdate {
                    document_id: meta,
                    payload,
                    summary: None,
                });
            }
            Ok(None) => {}
            Err(error) => {
                return tracing::warn!("Logic: fold mark of {segment} refused: {error}");
            }
        }
        self.settle_folds(channel_id);
    }

    /// The relay no longer holds `document_id`. Linked amendments gone so
    /// were erased by a fold whose mark never reached this copy. `meta`
    /// marks them, and the refused change is written again (the Murmure
    /// segments spec).
    pub fn document_gone(&mut self, document_id: Id<Document>) {
        let Some((&channel_id, channel)) = self
            .channels
            .iter_mut()
            .find(|(_, channel)| channel.holds(document_id))
        else {
            return;
        };
        match channel.amendments_gone(document_id) {
            Ok(Some(payload)) => {
                let meta = channel.meta_id().document_id();
                self.ask(SyncCommand::SendUpdate {
                    document_id: meta,
                    payload,
                    summary: None,
                });
            }
            Ok(None) => {}
            Err(error) => {
                return tracing::warn!("Logic: {document_id} gone, not settled: {error}");
            }
        }
        self.settle_folds(channel_id);
    }

    /// Fold in every amendments document `meta` marks folded, then close it.
    /// The changes of this client the relay never sequenced are written again
    /// at the next tick (the Murmure segments spec).
    pub(crate) fn settle_folds(&mut self, channel_id: Id<Channel>) {
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        let settled = match channel.settle_folds() {
            Ok(settled) => settled,
            Err(error) => return tracing::warn!("Logic: folds of {channel_id} refused: {error}"),
        };
        for settled in settled {
            self.forget_murmure_session(settled.amendments);
            self.ask(SyncCommand::CloseDocument {
                document_id: settled.amendments,
            });
            if !settled.replay.is_empty() {
                self.owed_replays
                    .entry(channel_id)
                    .or_default()
                    .extend(settled.replay);
            }
            self.emit(UiEvent::Channel {
                channel_id,
                event: settled.event,
            });
        }
    }

    /// A member reported the snapshot of `document_id` as false, and the relay
    /// dropped it. The view names its author and the reporter. A final
    /// snapshot dropped is finalized again by this copy when it holds the
    /// segment (the Murmure segments spec).
    pub fn snapshot_dropped(
        &mut self,
        document_id: Id<Document>,
        author: Option<Id<User>>,
        reporter: Option<Id<User>>,
        after: ambre_core::AfterDrop,
    ) {
        let Some((&channel_id, channel)) = self
            .channels
            .iter_mut()
            .find(|(_, channel)| channel.holds(document_id))
        else {
            return;
        };
        let segment = Id::<Segment>::from_document(document_id);
        if after == ambre_core::AfterDrop::Refinalize {
            channel.refinalize(segment);
        }
        self.emit(UiEvent::Channel {
            channel_id,
            event: MurmureEvent::SnapshotDropped {
                segment,
                author,
                reporter,
            },
        });
    }

    /// The relay refused deltas of `document_id` for its lock. The segment
    /// drops them, and the new messages they carried leave for the active
    /// segment (the Murmure segments spec).
    pub fn deltas_locked(
        &mut self,
        document_id: Id<Document>,
        deltas: &[ambre_core::Payload<ambre_core::DeltaBytes>],
    ) {
        let Some((&channel_id, channel)) = self
            .channels
            .iter_mut()
            .find(|(_, channel)| channel.holds(document_id))
        else {
            return;
        };
        let relocated = match channel.relocate_locked(document_id, deltas) {
            Ok(relocated) => relocated,
            // Another member's rotation closed the segment, and `meta` has not
            // said it yet. Or the successor is not this session's to write
            // yet. The deltas wait, and the relay names the successor to a
            // client that asks for the close (`MURMURE-953`).
            Err(error @ (MurmureError::NotActive(_) | MurmureError::NoSession(_))) => {
                if matches!(error, MurmureError::NotActive(_)) {
                    channel.key_rotated();
                }
                self.locked_deltas
                    .entry(channel_id)
                    .or_default()
                    .entry(document_id)
                    .or_default()
                    .extend_from_slice(deltas);
                return tracing::info!("Logic: locked deltas of {document_id} wait: {error}");
            }
            Err(error) => {
                return tracing::warn!("Logic: locked deltas of {document_id} not moved: {error}");
            }
        };
        // The segment reads as the relay holds it until the replays land.
        let segment = Id::<Segment>::from_document(document_id);
        let rewound = (!relocated.replay.is_empty())
            .then(|| channel.messages(segment).ok())
            .flatten();
        // A moved message leaves the list under the identifier it held, and
        // comes back under the one its new map derives (`MURMURE-002`).
        if !relocated.withdrawn.is_empty() {
            self.emit(UiEvent::Channel {
                channel_id,
                event: MurmureEvent::Withdrawn {
                    messages: relocated.withdrawn,
                },
            });
        }
        if let Some(sent) = relocated.sent {
            self.ask(SyncCommand::SendUpdate {
                document_id: sent.document,
                payload: sent.delta,
                summary: Some(sent.summary),
            });
            self.emit(UiEvent::Channel {
                channel_id,
                event: sent.event,
            });
        }
        if let Some(messages) = rewound {
            self.emit(UiEvent::Channel {
                channel_id,
                event: MurmureEvent::Messages { segment, messages },
            });
        }
        if !relocated.replay.is_empty() {
            self.owed_replays
                .entry(channel_id)
                .or_default()
                .extend(relocated.replay);
        }
    }

    /// Move what a lock refused and could not move at once.
    pub(crate) fn move_locked(&mut self, channel_id: Id<Channel>) {
        for (document_id, deltas) in self.locked_deltas.remove(&channel_id).unwrap_or_default() {
            self.deltas_locked(document_id, &deltas);
        }
    }

    /// The relay refused `deltas` of the segment `document_id` on the storage
    /// cap of its owner (`SRV-384`). The messages they created leave the
    /// list. They come back to the composer of the channel as one held
    /// draft, with their files. The Sync worker drops what it held of the
    /// segment (`MURMURE-868`). Their edits and deletes of older messages
    /// are written again at the next send. Answers whether the channel took
    /// them back: a document that is no active segment stays held in the
    /// Sync worker (`SYNC-338`).
    pub fn deltas_capped(
        &mut self,
        document_id: Id<Document>,
        deltas: &[ambre_core::Payload<ambre_core::DeltaBytes>],
    ) -> bool {
        let Some((&channel_id, channel)) = self
            .channels
            .iter_mut()
            .find(|(_, channel)| channel.holds(document_id))
        else {
            return false;
        };
        let retracted = match channel.retract_capped(document_id, deltas) {
            Ok(Some(retracted)) => retracted,
            Ok(None) => return false,
            Err(error) => {
                tracing::warn!("Logic: capped deltas of {document_id} not taken back: {error}");
                return false;
            }
        };
        self.ask(SyncCommand::DropCapped { document_id });
        if !retracted.replay.is_empty() {
            self.capped_replays
                .entry(channel_id)
                .or_default()
                .extend(retracted.replay);
        }
        let held = crate::message::HeldSend::joined(&retracted.taken);
        self.emit(UiEvent::Channel {
            channel_id,
            event: MurmureEvent::SendCapped {
                document: document_id,
                retracted: retracted.taken.iter().map(|m| m.id).collect(),
                held,
            },
        });
        true
    }

    /// Write again, stamped `now`, the edits and deletes the storage cap
    /// refused, ahead of the send that follows them (`MURMURE-868`).
    pub(crate) fn replay_capped(&mut self, channel_id: Id<Channel>, now: Instant<Authored>) {
        let owed = self.capped_replays.remove(&channel_id).unwrap_or_default();
        self.replay(channel_id, owed, now);
    }

    /// Write again, as amendments stamped `now`, the edits and deletes the
    /// lock of a segment refused (the Murmure messages spec).
    pub(crate) fn replay_owed(&mut self, channel_id: Id<Channel>, now: Instant<Authored>) {
        let owed = self.owed_replays.remove(&channel_id).unwrap_or_default();
        self.replay(channel_id, owed, now);
    }

    /// Run each of `owed` as the edit or the delete it was, stamped `now`.
    fn replay(
        &mut self,
        channel_id: Id<Channel>,
        owed: Vec<crate::Replay>,
        now: Instant<Authored>,
    ) {
        for replay in owed {
            let command = match replay.draft {
                Some(draft) => MurmureCommand::EditMessage {
                    at: replay.segment.into(),
                    message: replay.message,
                    draft,
                    now,
                },
                None => MurmureCommand::DeleteMessage {
                    at: replay.segment.into(),
                    message: replay.message,
                    now,
                },
            };
            self.handle_channel_command(channel_id, command);
        }
    }

    /// Forget the replays a channel still owed, when it leaves memory before
    /// its next tick, and tell the user (`MURMURE-955`).
    pub(crate) fn drop_replays(&mut self, channel_id: Id<Channel>) {
        let owed = self.owed_replays.remove(&channel_id).into_iter().flatten();
        let owed = owed.map(|replay| replay.segment.document_id());
        let capped = self
            .capped_replays
            .remove(&channel_id)
            .into_iter()
            .flatten()
            .map(|replay| replay.segment.document_id());
        let locked = self.locked_deltas.remove(&channel_id).into_iter().flatten();
        let lost: Vec<Id<Document>> = locked
            .map(|(document_id, _)| document_id)
            .chain(owed)
            .chain(capped)
            .collect();
        let Some(&document_id) = lost.first() else {
            return;
        };
        tracing::warn!(
            "Logic: {} refused changes of {channel_id} closed unreplayed",
            lost.len()
        );
        self.emit(UiEvent::SyncWarning {
            document_id,
            code: ambre_bus::sync_warning::SyncWarningCode::MessageNotSent,
        });
    }

    /// The relay linked `amendments` to the locked `segment` (`SRV-201`).
    /// `meta` names it, and it opens: this client's own for its session, or
    /// the winner's for its bytes. What waited on a lost one waits on the
    /// winner (`SRV-202`).
    pub fn amendments_linked(
        &mut self,
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        amendments: Id<Document>,
    ) {
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        let meta_id = channel.meta_id();
        let linked = match channel.amendments_linked(segment, amendments) {
            Ok(linked) => linked,
            Err(error) => {
                return tracing::warn!("Logic: amendments of {segment} not linked: {error}");
            }
        };
        let meta = channel.meta_id().document_id();
        if let Some(payload) = linked.meta {
            self.ask(SyncCommand::SendUpdate {
                document_id: meta,
                payload,
                summary: None,
            });
        }
        if let Some(lost) = linked.replaced {
            let waiting = self.murmure_waiting.remove(&lost).unwrap_or_default();
            self.murmure_waiting
                .entry(amendments)
                .or_default()
                .extend(waiting);
        }
        if linked.open == crate::LinkedOpening::Open {
            self.ask(super::channels::open_in_channel(meta_id, amendments));
        }
    }

    /// The creation or the link of this client's own `amendments` failed.
    /// The changes that waited on it are dropped, and the next one creates
    /// a document again.
    pub fn amendments_link_failed(
        &mut self,
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        amendments: Id<Document>,
        failure: ambre_bus::ApiFailure,
    ) {
        tracing::warn!("Logic: amendments of {segment} on {channel_id} failed: {failure:?}");
        if let Some(channel) = self.channels.get_mut(&channel_id)
            && channel.amendments_failed(segment, amendments)
        {
            self.forget_murmure_session(amendments);
        }
    }

    /// Open each amendments document `meta` names for a segment the channel
    /// holds, so its messages read as amended.
    pub(crate) fn open_amendments(&mut self, channel_id: Id<Channel>) {
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        let meta = channel.meta_id();
        for document_id in channel.amendments_to_open() {
            self.ask(super::channels::open_in_channel(meta, document_id));
        }
    }

    /// A `meta` delta may name a successor another member created, or a
    /// closing segment another member finalized. Fetch the successor once;
    /// it becomes active when its bytes are in.
    pub(crate) fn follow_close(&mut self, channel_id: Id<Channel>) {
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        let meta_id = channel.meta_id();
        channel.settle_final();
        let successor = channel.successor_to_open();
        if let Some(successor) = successor {
            self.ask(super::channels::open_in_channel(
                meta_id,
                successor.document_id(),
            ));
        }
        // The delta may name the amendments another member linked, or mark
        // some folded.
        self.open_amendments(channel_id);
        // A segment delta may name a thread another member linked.
        self.open_threads(channel_id);
        self.settle_folds(channel_id);
    }

    /// The `meta` of a closed channel moved: it may name a new segment, so
    /// the channel is listed again (the Murmure unread spec).
    pub fn closed_meta_moved(&mut self, document_id: Id<Document>) {
        let Some(channel_id) = self
            .closed_channels
            .iter()
            .find(|(_, closed)| closed.meta().document_id() == document_id)
            .map(|(id, _)| *id)
        else {
            return;
        };
        if self.opening.contains_key(&channel_id) {
            return;
        }
        let listing = self.listing(channel_id);
        self.ask(SyncCommand::OpenChannel {
            channel_id,
            listed_in: listing.as_ref().map(|(space_id, _)| *space_id),
            catalogue_key: listing.map(|(_, key)| key),
        });
    }

    /// A closed channel was listed again. Each segment it did not hold is
    /// counted from its first number, under the key of its `meta` (the
    /// Murmure unread spec).
    pub(crate) fn watch_listed(&mut self, channel_id: Id<Channel>, documents: &[ChannelDocument]) {
        let Some(closed) = self.closed_channels.get_mut(&channel_id) else {
            return;
        };
        let meta = closed.meta();
        let fresh: Vec<Id<Segment>> = documents
            .iter()
            .filter(|d| d.kind == ChannelDocumentKind::Segment)
            .filter(|d| closed.watch(d.document_id))
            .map(|d| Id::<Segment>::from_document(d.document_id))
            .collect();
        for segment in fresh {
            self.ask(SyncCommand::WatchSegment { segment, meta });
        }
    }
}
