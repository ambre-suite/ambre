//! The close of a channel's view, its copy in the local store, its reopen,
//! and its end.

use super::*;
use crate::Order;
use ambre_bus::SyncCommand;
use ambre_bus::{Mentions, Relay, Seq, Unread};
use ambre_core::id::{Channel, Document, Id, Meta};
use ambre_crdt::ledger::SeqLedger;
use std::collections::HashMap;

impl<D> Runtime<D> {
    /// The view of a channel closed. Each document of an open channel reaches
    /// the local store, then leaves memory as a light subscription. Its
    /// summaries count the channel's new messages (`RESID-004`, `RESID-006`).
    /// A channel still opening ends the session
    /// of each document it asked for.
    pub fn close_channel(&mut self, channel_id: Id<Channel>) {
        // A removal that waits on the read of its threads fails: the read
        // needs the channel open (`SYNC-321`).
        if self.channels.contains_key(&channel_id) && self.removals.contains_key(&channel_id) {
            self.fail_removals(channel_id);
        }
        let Some(channel) = self.channels.remove(&channel_id) else {
            return self.end_channel(channel_id);
        };
        self.forget_pins(&channel);
        self.meta_roles.remove(&channel.meta_id().document_id());
        // Its documents leave the relay's watch, so the other members see
        // this user go (`SRV-097`). A reopen lists the members again.
        self.channel_watchers.remove(&channel_id);
        self.closing_segments.remove(&channel_id);
        self.close_successors.remove(&channel_id);
        self.drop_replays(channel_id);
        self.channel_members.remove(&channel_id);
        let base = self
            .my_user_id
            .and_then(|me| counts_of(&channel, &self.read_cursors, me));
        let documents = channel.document_ids();
        let finals = cursored_documents(&channel)
            .into_iter()
            .filter(|id| !documents.contains(id))
            .collect();
        let mut copies = HashMap::new();
        for &document_id in &documents {
            let ledger = self.channel_ledgers.remove(&document_id);
            let horizon = ledger
                .as_ref()
                .map_or(Seq::<Relay>::ZERO, SeqLedger::contiguous_end);
            self.forget_murmure_session(document_id);
            // The copy carries the relay's numbers it knows, so a reopen
            // counts from it. One that fails to export is fetched whole.
            let applied = match channel.snapshot(document_id) {
                Ok(copy) => {
                    self.store(document_id, StoreWrite::Snapshot(copy));
                    self.store(document_id, StoreWrite::Hidden);
                    let base = ledger.map(|ledger| ledger.version_at(horizon));
                    copies.insert(document_id, (horizon, base.unwrap_or_default()));
                    horizon
                }
                Err(error) => {
                    tracing::warn!("Logic: no local copy of {document_id}: {error}");
                    Seq::<Relay>::ZERO
                }
            };
            self.ask(SyncCommand::ReleaseDocument {
                document_id,
                applied_seq: applied,
            });
        }
        self.closed_channels.insert(
            channel_id,
            ClosedChannel {
                meta: channel.meta_id(),
                documents,
                finals,
                base,
                counted: HashMap::new(),
                copies,
                reading: HashMap::new(),
            },
        );
    }

    /// Ask the Sync worker for one document of an opening channel. A document
    /// the channel left in the local store is read back first, and opens
    /// once its copy lands (the Murmure engine spec).
    pub(super) fn open_channel_document(
        &mut self,
        channel_id: Id<Channel>,
        meta: Id<Meta>,
        document_id: Id<Document>,
    ) {
        if let Some(closed) = self.closed_channels.get_mut(&channel_id)
            && let Some(horizon) = closed.copies.remove(&document_id)
        {
            closed.reading.insert(document_id, horizon);
            self.store(document_id, StoreWrite::ReadBack);
            return;
        }
        self.ask(open_in_channel(meta, document_id));
    }

    /// The local copy of a reopening channel's document landed. The opening
    /// takes it as a snapshot at its horizon, and the Sync worker replays
    /// only what follows (`RESID-010`). An empty copy drops the light
    /// subscription, so the open fetches the document whole (`RESID-012`).
    pub fn channel_copy_landed(
        &mut self,
        document_id: Id<Document>,
        snapshot: Option<ambre_core::Payload<ambre_core::SnapshotBytes>>,
        deltas: &[ambre_core::Payload<ambre_core::DeltaBytes>],
    ) {
        let Some((&channel_id, closed)) = self
            .closed_channels
            .iter_mut()
            .find(|(_, closed)| closed.reading.contains_key(&document_id))
        else {
            return;
        };
        let (horizon, base) = closed.reading.remove(&document_id).unwrap_or_default();
        // An opening that ended meanwhile closed the subscription already.
        let Some(opening) = self
            .opening
            .get_mut(&channel_id)
            .and_then(Option::as_mut)
            .filter(|opening| opening.expects(document_id))
        else {
            return;
        };
        let meta = opening.meta_id();
        if let Some(copy) = snapshot {
            trace_receipt(
                document_id,
                opening.receive_at(document_id, Some(Order::Snapshot(horizon)), (&copy).into()),
            );
            for delta in deltas {
                trace_receipt(document_id, opening.receive(document_id, delta.into()));
            }
            self.channel_ledgers
                .entry(document_id)
                .or_default()
                .raise_floor(horizon, base);
        } else {
            tracing::warn!("Logic: no usable local copy of {document_id}, fetching it");
            self.ask(SyncCommand::CloseDocument { document_id });
        }
        self.ask(open_in_channel(meta, document_id));
    }

    /// Whether a reopening channel is reading back the copy of `document_id`.
    pub fn reads_channel_copy(&self, document_id: Id<Document>) -> bool {
        self.closed_channels
            .values()
            .any(|closed| closed.reading.contains_key(&document_id))
    }

    /// A reopened channel is open: the record of its close goes, and the
    /// light subscription of each document it no longer holds ends.
    pub(super) fn settle_reopen(&mut self, channel_id: Id<Channel>) {
        let Some(closed) = self.closed_channels.remove(&channel_id) else {
            return;
        };
        let Some(channel) = self.channels.get(&channel_id) else {
            return;
        };
        let left: Vec<Id<Document>> = closed
            .documents
            .into_iter()
            .filter(|id| !channel.holds(*id))
            .collect();
        for document_id in left {
            self.ask(SyncCommand::CloseDocument { document_id });
        }
    }

    /// End a channel, open, opening or closed: the session or the light
    /// subscription of each of its documents ends, so Sync forgets its key.
    pub fn end_channel(&mut self, channel_id: Id<Channel>) {
        self.awaiting_listing.remove(&channel_id);
        self.opened_unlisted.remove(&channel_id);
        self.end_light_channel(channel_id);
        self.end_watched_threads(channel_id);
        self.channel_watchers.remove(&channel_id);
        self.closing_segments.remove(&channel_id);
        self.close_successors.remove(&channel_id);
        self.drop_replays(channel_id);
        self.channel_members.remove(&channel_id);
        self.held_for_open.remove(&channel_id);
        let documents = match (
            self.channels.remove(&channel_id),
            self.opening.remove(&channel_id),
        ) {
            (Some(channel), _) => {
                self.forget_pins(&channel);
                channel.document_ids()
            }
            (None, Some(Some(opening))) => opening.document_ids(),
            (None, _) => Vec::new(),
        };
        for document_id in documents {
            self.channel_ledgers.remove(&document_id);
            self.meta_roles.remove(&document_id);
            self.forget_murmure_session(document_id);
            self.ask(SyncCommand::CloseDocument { document_id });
        }
    }

    /// End the light subscriptions a closed channel left, if it left any.
    pub(crate) fn end_light_channel(&mut self, channel_id: Id<Channel>) {
        let Some(closed) = self.closed_channels.remove(&channel_id) else {
            return;
        };
        for document_id in closed.documents {
            self.ask(SyncCommand::CloseDocument { document_id });
        }
    }

    /// Count the activity of a closed channel's document for its channel,
    /// and hand the view the channel's new mark (the Murmure unread spec).
    /// Returns whether a closed channel holds the document.
    pub fn count_closed(
        &mut self,
        document_id: Id<Document>,
        counters: ambre_core::activity::ActivityCounters,
    ) -> bool {
        let Some((&channel_id, closed)) = self
            .closed_channels
            .iter_mut()
            .find(|(_, closed)| closed.holds(document_id))
        else {
            return false;
        };
        let now = Counts {
            unread: ambre_core::Count::<Unread>::recount(counters.content),
            mentions: ambre_core::Count::<Mentions>::recount(counters.mentions),
        };
        let before = closed.counted.insert(document_id, now).unwrap_or_default();
        // The summaries counted a message since the last count: that is
        // news (the Murmure notifications spec).
        let news = (now.unread > before.unread).then_some(ambre_bus::MentionState::from_bool(
            now.mentions > before.mentions,
        ));
        if let Some(mark) = closed.mark(
            channel_id,
            threads::mentions_of(&self.watched_threads, channel_id),
        ) {
            self.emit(UiEvent::ChannelActivity {
                channels: vec![mark],
            });
        }
        if let Some(mention) = news {
            self.emit(UiEvent::NewMessage {
                channel_id,
                mention,
                message: None,
            });
        }
        true
    }
}
