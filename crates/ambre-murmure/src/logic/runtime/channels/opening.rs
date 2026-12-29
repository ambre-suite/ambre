//! The open of a channel: its listing, its documents, its session, and the
//! failures that end it (the Murmure engine spec).

use super::super::state::HELD_EDITS_LIMIT;
use super::*;
use crate::message::{MurmureEvent, Unreadable};
use crate::{ChannelState, MurmureError, Opening, OpeningChannel, SeekStep};
use ambre_bus::OpenFailure;
use ambre_bus::{ChannelDocument, ChannelDocumentKind};
use ambre_bus::{Role, SyncCommand};
use ambre_core::id::{Channel, Document, Id, Meta, Space};
use std::collections::HashSet;

impl<D> Runtime<D> {
    /// Ask the relay for the documents of a channel (the Murmure engine spec).
    /// A channel already open or opening is left as it is.
    pub fn open_channel(&mut self, channel_id: Id<Channel>) {
        // An open asked while a removal opened the channel keeps it open
        // (`SYNC-320`).
        self.opened_for_removal.remove(&channel_id);
        if self.channels.contains_key(&channel_id) || self.opening.contains_key(&channel_id) {
            return;
        }
        self.awaiting_listing.remove(&channel_id);
        // A channel closed earlier keeps its light subscriptions while it
        // opens: each document reopens from its local copy (the Murmure
        // engine spec). Its read cursors stay where they were (`RESID-013`).
        self.opening.insert(channel_id, None);
        // A channel a catalogue lists is public: its log admits a member who
        // joined alone, and heeds the log of its space. Any other channel's
        // log admits only invites (`SYNC-106`).
        // Its catalogue entry names the channel key every open trusts
        // (`SYNC-299`).
        let listing = self.listing(channel_id);
        if listing.is_none() {
            self.opened_unlisted.insert(channel_id);
        } else {
            self.opened_unlisted.remove(&channel_id);
        }
        self.ask(SyncCommand::OpenChannel {
            channel_id,
            listed_in: listing.as_ref().map(|(space_id, _)| *space_id),
            catalogue_key: listing.map(|(_, key)| key),
        });
    }

    /// Hold a channel the relay just created, and open the session of its two
    /// documents. Each is written again under its PeerID once its identity
    /// lands. Its whole content leaves as its first update once the Sync
    /// worker holds the document.
    pub fn hold_created(&mut self, channel: ChannelState) {
        let meta = channel.meta_id();
        for document_id in [meta.document_id(), channel.active_id().document_id()] {
            self.ask(open_in_channel(meta, document_id));
        }
        self.channels.insert(channel.channel_id(), channel);
    }

    /// Note the session identity Sync issued for a channel or a space
    /// document. An open channel or space holding it adopts it (`AUTHOR-002`). An identity no channel or space expects is
    /// stale, and dropped.
    pub fn adopt_murmure_session(
        &mut self,
        document_id: Id<Document>,
        peer: ambre_core::PeerId,
        entry: ambre_core::PeerEntry,
    ) {
        let space = Id::<Space>::from_document(document_id);
        let expected = self.channels.values().any(|c| c.holds(document_id))
            || self
                .opening
                .values()
                .flatten()
                .any(|o| o.expects(document_id))
            || self.spaces.contains_key(&space)
            || self.space_opening.contains_key(&space);
        if !expected {
            return;
        }
        self.murmure_identities.insert(document_id, (peer, entry));
        self.settle_murmure_session(document_id);
    }

    /// Adopt the identity waiting for `document_id` when an open channel or
    /// space now holds it, then run the commands that waited on it.
    ///
    /// A document this client created comes back whole, written under its
    /// PeerID: its first update, sent once the Sync worker holds it.
    pub(crate) fn settle_murmure_session(&mut self, document_id: Id<Document>) {
        let Some((peer, entry)) = self.murmure_identities.get(&document_id).cloned() else {
            return;
        };
        let adopted =
            if let Some(channel) = self.channels.values_mut().find(|c| c.holds(document_id)) {
                channel.adopt_session(
                    document_id,
                    peer,
                    ambre_core::Payload::<ambre_core::PeerEntryBytes>::from(&entry),
                )
            } else if let Some(adopted) = self.adopt_space_session(document_id, peer, &entry) {
                adopted
            } else {
                // Its channel or its space is still opening.
                return;
            };
        self.murmure_identities.remove(&document_id);
        match adopted {
            Ok(Some(first)) => {
                self.unsent.insert(document_id, first);
            }
            Ok(None) => {}
            Err(error) => tracing::warn!("Logic: identity of {document_id} refused: {error}"),
        }
        self.release_waiting(document_id);
    }

    /// Whether a command may write `document_id` now: its identity landed,
    /// and a document this client created has left whole. A delta sent
    /// before that first update would reach a relay that holds no document.
    pub(crate) fn murmure_writable(&self, document_id: Id<Document>, identified: bool) -> bool {
        identified && !self.unsent.contains_key(&document_id)
    }

    /// Hold a command until `document_id` may be written. Past the cap the
    /// command is dropped and logged, so the ones held keep their order.
    pub(crate) fn wait_for_session(&mut self, document_id: Id<Document>, command: HeldCommand) {
        let waiting = self.murmure_waiting.entry(document_id).or_default();
        if waiting.len() >= HELD_EDITS_LIMIT {
            tracing::warn!("Logic: too many edits wait on {document_id}; dropped");
            return;
        }
        waiting.push(command);
    }

    /// Run, in their order, the commands that waited on `document_id`. One
    /// that still cannot write waits again.
    pub(crate) fn release_waiting(&mut self, document_id: Id<Document>) {
        for waiting in self
            .murmure_waiting
            .remove(&document_id)
            .unwrap_or_default()
        {
            match waiting {
                HeldCommand::Channel(channel_id, command) => {
                    self.handle_channel_command(channel_id, command);
                }
                HeldCommand::Space(space_id, command) => {
                    self.handle_space_command(space_id, command);
                }
                HeldCommand::Invite(id, cmd) => {
                    self.forward_invite(id, cmd);
                }
            }
        }
    }

    /// Forget what waited on a document whose session ended. An invite held
    /// for its notice is refused, so the view does not wait for it.
    pub fn forget_murmure_session(&mut self, document_id: Id<Document>) {
        self.murmure_identities.remove(&document_id);
        self.unnamed_roots.remove(&document_id);
        self.unsent.remove(&document_id);
        for held in self
            .murmure_waiting
            .remove(&document_id)
            .unwrap_or_default()
        {
            if let HeldCommand::Invite(id, _) = held {
                self.refuse_invite(id, ambre_core::LocalFailure::ChannelNotOpen);
            }
        }
    }

    /// The relay listed the documents of a channel: open its `meta` first,
    /// which names the live segments (the Murmure engine spec).
    pub fn channel_listed(&mut self, channel_id: Id<Channel>, documents: &[ChannelDocument]) {
        // A closed channel was listed again for a segment opened since.
        if !self.opening.contains_key(&channel_id) {
            return self.watch_listed(channel_id, documents);
        }
        // A listing for a channel listed twice is stale.
        let Some(slot @ None) = self.opening.get_mut(&channel_id) else {
            return;
        };
        let Some(meta) = documents
            .iter()
            .find(|d| d.kind == ChannelDocumentKind::Meta)
        else {
            self.opening.remove(&channel_id);
            self.channel_open_failed(channel_id, &"the channel has no meta document");
            return;
        };
        let meta = Id::<Meta>::from_document(meta.document_id);
        *slot = Some(OpeningChannel::new(channel_id, meta));
        self.open_channel_document(channel_id, meta, meta.document_id());
    }

    /// Tell the view a channel could not open. Nothing of it is held.
    pub(crate) fn channel_open_failed(&self, channel_id: Id<Channel>, cause: &dyn std::fmt::Debug) {
        tracing::warn!("Logic: channel {channel_id} failed to open: {cause:?}");
        self.emit(UiEvent::Channel {
            channel_id,
            event: MurmureEvent::OpenFailed,
        });
    }

    /// The relay refused the listing for want of membership. The user left
    /// the channel, or it went, by a request whose answer never came back.
    /// Nothing of it was held yet, so the view alone learns it is gone.
    pub fn channel_refused(&mut self, channel_id: Id<Channel>) {
        if self.opening.remove(&channel_id).is_none() {
            return;
        }
        self.end_light_channel(channel_id);
        tracing::info!("Logic: channel {channel_id} refused its open");
        self.emit(UiEvent::Channel {
            channel_id,
            event: MurmureEvent::Left,
        });
    }

    /// The relay holds nothing of `document_id`. A segment a member created
    /// and never wrote is founded here, by a member who may write
    /// (`MURMURE-956`). It comes ahead of the ready of the document.
    ///
    /// The identity of the segment is in already. Without it the founding
    /// waits for the next open: a segment written again under a late identity
    /// would lose what arrived between.
    pub fn channel_document_blank(&mut self, document_id: Id<Document>) {
        let writes = |meta: Id<Meta>| {
            let role = self.meta_roles.get(&meta.document_id());
            role.is_some_and(|role| role.can_write_document())
        };
        let mut openings = self.opening.values_mut().flatten();
        if let Some(opening) = openings.find(|o| o.expects(document_id) && writes(o.meta_id())) {
            if self.murmure_identities.contains_key(&document_id) {
                opening.note_blank(document_id);
            }
            return;
        }
        let mut channels = self.channels.values_mut();
        if let Some(channel) = channels.find(|c| c.holds(document_id) && writes(c.meta_id())) {
            channel.note_blank_successor(document_id);
        }
    }

    /// A document of a channel has all its bytes, and `role` is this
    /// client's role on it. Returns `false` when no channel, open or
    /// opening, asked for it.
    pub fn channel_document_ready(&mut self, document_id: Id<Document>, role: Role) -> bool {
        self.note_meta_role(document_id, role);
        if let Some((&channel_id, channel)) =
            self.channels.iter_mut().find(|(_, c)| c.holds(document_id))
        {
            // A document a removal reads for its threads, then closes
            // (`SYNC-321`).
            if channel.is_swept(document_id) {
                self.swept_ready(channel_id, document_id);
                return true;
            }
            // A probe is read for the segment its header names, then
            // closed: nothing holds it.
            if channel.is_probe(document_id) {
                if let Err(error) = channel.probe_ready(document_id) {
                    tracing::warn!("Logic: thread {document_id} names no root: {error}");
                }
                self.forget_murmure_session(document_id);
                self.ask(SyncCommand::CloseDocument { document_id });
                self.advance_seek(channel_id);
                return true;
            }
            // An older segment the view asked for. A second
            // ready for a live document, after a reconnect, changes nothing.
            if channel.is_pending(document_id) {
                match channel.older_ready(document_id) {
                    Ok(event) => {
                        let empty = match &event {
                            MurmureEvent::Messages { segment, messages } if messages.is_empty() => {
                                Some(*segment)
                            }
                            _ => None,
                        };
                        let founding = channel.take_founding();
                        self.emit(UiEvent::Channel { channel_id, event });
                        self.tell_cut(channel_id);
                        if let Some(payload) = founding {
                            self.ask(SyncCommand::SendUpdate {
                                document_id,
                                payload,
                                summary: None,
                            });
                        }
                        if let Some(segment) = empty {
                            self.open_before(channel_id, segment);
                        }
                        self.show_thread(channel_id, document_id);
                        self.emit_count(channel_id);
                        // An amendments document or a thread takes the
                        // changes that waited on it, and a loaded segment
                        // may have some.
                        self.release_waiting(document_id);
                        self.open_amendments(channel_id);
                        self.open_threads(channel_id);
                    }
                    Err(error) => {
                        // Its key opened it, so the segment itself is
                        // damaged, never a missing key.
                        let band = channel.band(document_id, Unreadable::Damaged);
                        tracing::warn!("Logic: older segment {document_id} refused: {error}");
                        self.ask(SyncCommand::CloseDocument { document_id });
                        if let Some(event) = band {
                            self.emit(UiEvent::Channel { channel_id, event });
                        }
                    }
                }
                self.advance_seek(channel_id);
                // A removal may wait on what the view loaded.
                self.advance_sweep(channel_id);
            }
            return true;
        }
        let Some((&channel_id, opening)) = self.opening.iter_mut().find_map(|(id, o)| {
            o.as_mut()
                .filter(|o| o.expects(document_id))
                .map(|o| (id, o))
        }) else {
            return false;
        };
        let asked = opening.document_ids();
        let result = opening.ready(document_id);
        let left = opening.take_meta_left();
        self.leave_out(document_id, &left);
        self.advance_opening(channel_id, asked, result);
        true
    }

    /// Keep `role` when `document_id` is the `meta` of a channel open or
    /// opening here. A role that changes on an open channel may let this
    /// client seal its name now (`MURMURE-729`).
    fn note_meta_role(&mut self, document_id: Id<Document>, role: Role) {
        let open = self
            .channels
            .iter()
            .find(|(_, c)| c.meta_id().document_id() == document_id)
            .map(|(id, _)| *id);
        let opening = self
            .opening
            .values()
            .flatten()
            .any(|o| o.meta_id().document_id() == document_id);
        if open.is_none() && !opening {
            return;
        }
        self.meta_roles.insert(document_id, role);
        if let Some(channel_id) = open {
            self.reseal_stale_name(channel_id);
        }
    }

    /// Act on where an opening stands. `asked` lists every document it asked
    /// for: those the open channel does not hold are closed.
    fn advance_opening(
        &mut self,
        channel_id: Id<Channel>,
        asked: Vec<Id<Document>>,
        result: Result<Opening, MurmureError>,
    ) {
        match result {
            Ok(Opening::Waiting) => {}
            Ok(Opening::OpenSegments(segments)) => {
                // The live segments the sealed `meta` named.
                let Some(meta) = self
                    .opening
                    .get(&channel_id)
                    .and_then(Option::as_ref)
                    .map(OpeningChannel::meta_id)
                else {
                    return;
                };
                for segment in segments {
                    self.open_channel_document(channel_id, meta, segment.document_id());
                }
            }
            Ok(Opening::Open(mut state)) => {
                self.opening.remove(&channel_id);
                self.emit(UiEvent::Channel {
                    channel_id,
                    event: MurmureEvent::Named { name: state.name() },
                });
                // No event below finds the channel in the table yet.
                self.tell_order(&state);
                // A closing segment the channel opened without shows as a
                // band, and its session ends.
                if let Some(event) = state.take_closing_band() {
                    self.emit(UiEvent::Channel { channel_id, event });
                }
                let held = state.document_ids();
                for document_id in asked.into_iter().filter(|id| !held.contains(id)) {
                    self.forget_murmure_session(document_id);
                    self.ask(SyncCommand::CloseDocument { document_id });
                }
                // The closing segment first, so the view draws the history in
                // order.
                let oldest = state.closing_id().unwrap_or_else(|| state.active_id());
                let mut empty = true;
                for segment in [state.closing_id(), Some(state.active_id())]
                    .into_iter()
                    .flatten()
                {
                    match state.messages(segment) {
                        Ok(messages) => {
                            empty &= messages.is_empty();
                            self.emit(UiEvent::Channel {
                                channel_id,
                                event: MurmureEvent::Messages { segment, messages },
                            });
                        }
                        Err(error) => tracing::warn!("Logic: segment {segment}: {error}"),
                    }
                }
                let documents = state.document_ids();
                let founded = state
                    .founds_active()
                    .then(|| state.active_id().document_id());
                self.channels.insert(channel_id, *state);
                self.tell_cut(channel_id);
                self.reseal_stale_name(channel_id);
                self.show_channel_members(channel_id);
                self.settle_reopen(channel_id);
                // Each identity landed while the channel was opening.
                for document_id in documents {
                    self.settle_murmure_session(document_id);
                }
                // Its ready came already, so nothing else sends it.
                if let Some(document_id) = founded {
                    self.flush_unsent(document_id);
                }
                self.open_amendments(channel_id);
                self.open_threads(channel_id);
                self.emit_count(channel_id);
                if empty {
                    self.open_before(channel_id, oldest);
                }
                for held in self.held_for_open.remove(&channel_id).unwrap_or_default() {
                    self.handle_channel_command(channel_id, held);
                }
                self.release_removals(channel_id);
            }
            Err(error) => self.end_opening(channel_id, &error),
        }
    }

    /// Open the final segment before `segment`, which shows no message.
    ///
    /// A key rotation starts a new segment (`MURMURE-262`), so a channel may
    /// open on segments with no message. The view has no row to reach then,
    /// and would show an empty channel (`MURMURE-191`).
    fn open_before(&mut self, channel_id: Id<Channel>, segment: Id<ambre_core::id::Segment>) {
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        let meta = channel.meta_id();
        if let Some(older) = channel.request_older(segment) {
            self.ask(open_in_channel(meta, older.document_id()));
        }
    }

    /// Move the seek of the channel one step. It opens the next older segment,
    /// or tells the view what it found (the Murmure threads spec, and the
    /// Murmure message links spec).
    pub(super) fn advance_seek(&mut self, channel_id: Id<Channel>) {
        let Some((meta, step)) = self
            .channels
            .get_mut(&channel_id)
            .and_then(|channel| Some((channel.meta_id(), channel.seek_step()?)))
        else {
            return;
        };
        match step {
            SeekStep::Found {
                thread,
                segment,
                root,
            } => self.emit(UiEvent::Channel {
                channel_id,
                event: MurmureEvent::RootFound {
                    thread,
                    segment,
                    root,
                },
            }),
            SeekStep::Load(segment) => {
                self.ask(open_in_channel(meta, segment.document_id()));
            }
            SeekStep::Wait => {}
            SeekStep::Lost { thread } => {
                tracing::warn!("Logic: channel {channel_id} holds no root for the copy");
                self.emit(UiEvent::Channel {
                    channel_id,
                    event: MurmureEvent::RootLost { thread },
                });
            }
            SeekStep::Reached { segment, message } => self.emit(UiEvent::Channel {
                channel_id,
                event: MurmureEvent::MessageReached { segment, message },
            }),
            SeekStep::Missed {
                segment,
                message,
                start,
            } => self.emit(UiEvent::Channel {
                channel_id,
                event: MurmureEvent::MessageMissed {
                    segment,
                    message,
                    start,
                },
            }),
        }
    }

    /// A document of a channel could not open. Returns `false` when no
    /// channel asked for it.
    pub fn channel_document_failed(
        &mut self,
        document_id: Id<Document>,
        cause: OpenFailure,
    ) -> bool {
        if cause == OpenFailure::RootOutsideSpace {
            self.end_rooted_outside(document_id);
            return true;
        }
        if let Some((&channel_id, channel)) =
            self.channels.iter_mut().find(|(_, c)| c.holds(document_id))
        {
            // A document a removal reads for its threads fails the removal:
            // its threads stay unknown (`SYNC-321`).
            if channel.is_swept(document_id) {
                tracing::warn!("Logic: {document_id} failed to open for a removal: {cause:?}");
                channel.end_sweep();
                self.sweep_failed(channel_id);
                return true;
            }
            // A missing key earns a band in the list. A transient failure
            // earns none: asking again may open it. A refusal earns none
            // either: the band names a key, and the relay's answer is told.
            // Nor does a key no member signed: the band names a wait, and the
            // relay's fault is no wait (`SYNC-212`).
            let band = match cause {
                OpenFailure::KeyNotReceived => {
                    channel.band(document_id, Unreadable::KeyNotReceived)
                }
                OpenFailure::Transient
                | OpenFailure::Refused { .. }
                | OpenFailure::KeyUnsigned
                | OpenFailure::RootOutsideSpace => None,
            };
            // An older segment is given up, so the view can ask again. A live
            // document of an open channel keeps what it holds.
            channel.cancel_older(document_id);
            tracing::warn!("Logic: channel document {document_id} failed to open: {cause:?}");
            if let Some(event) = band {
                self.emit(UiEvent::Channel { channel_id, event });
            }
            self.advance_seek(channel_id);
            self.advance_sweep(channel_id);
            return true;
        }
        let Some(channel_id) = self.opening.iter().find_map(|(id, o)| {
            o.as_ref()
                .is_some_and(|o| o.expects(document_id))
                .then_some(*id)
        }) else {
            return false;
        };
        // A closing segment whose key never came is given up, and the channel
        // opens without it. Any other failure ends the opening.
        let given_up = match (cause, self.opening.get_mut(&channel_id)) {
            (OpenFailure::KeyNotReceived, Some(Some(opening))) => {
                let asked = opening.document_ids();
                opening.give_up(document_id).map(|result| (asked, result))
            }
            _ => None,
        };
        let Some((asked, result)) = given_up else {
            if cause == OpenFailure::KeyUnsigned && self.opened_unlisted.remove(&channel_id) {
                self.await_listing(channel_id);
            } else {
                self.end_opening(channel_id, &cause);
            }
            return true;
        };
        tracing::warn!("Logic: closing segment {document_id} given up: {cause:?}");
        self.forget_murmure_session(document_id);
        self.ask(SyncCommand::CloseDocument { document_id });
        let asked = asked.into_iter().filter(|id| *id != document_id).collect();
        self.advance_opening(channel_id, asked, result);
        true
    }

    /// The log of the channel that holds `document_id` starts at no writer
    /// of its space (audit `N16`). Every document of the channel walks that
    /// log, so the whole channel ends, open, opening or closed. Each message
    /// and key it held leaves memory, and the view drops the channel as one
    /// that failed to open (`SYNC-231`). A document no channel holds any more
    /// belongs to a channel an earlier failure already ended.
    fn end_rooted_outside(&mut self, document_id: Id<Document>) {
        let Some(channel_id) = self.channel_anywhere(document_id) else {
            tracing::warn!(
                "Logic: {document_id} starts outside its space, and no channel holds it"
            );
            self.ask(SyncCommand::CloseDocument { document_id });
            self.store(document_id, StoreWrite::Erase);
            return;
        };
        let copies = self.documents_anywhere(channel_id);
        self.end_channel(channel_id);
        self.channel_open_failed(channel_id, &OpenFailure::RootOutsideSpace);
        // No copy of what the forged log vouched for stays in the store, so
        // no later open shows it (`SYNC-233`).
        for document_id in copies {
            self.store(document_id, StoreWrite::Erase);
        }
    }

    /// The channel that holds `document_id`, whether it is open, opening or
    /// closed.
    fn channel_anywhere(&self, document_id: Id<Document>) -> Option<Id<Channel>> {
        self.channels
            .iter()
            .find(|(_, c)| c.holds(document_id))
            .map(|(id, _)| *id)
            .or_else(|| {
                self.opening.iter().find_map(|(id, o)| {
                    o.as_ref()
                        .is_some_and(|o| o.expects(document_id))
                        .then_some(*id)
                })
            })
            .or_else(|| {
                self.closed_channels
                    .iter()
                    .find(|(_, c)| c.documents.contains(&document_id))
                    .map(|(id, _)| *id)
            })
    }

    /// A revoke capped a writer below a delta `document_id` applied, so the
    /// state of its channel holds a write the log refuses (`SYNC-300`). A
    /// merge cannot take that write out. The whole channel ends, and each
    /// local copy of its documents leaves the store. The channel opens again
    /// from the relay, which replays each document under the cap. Returns
    /// `false` when no channel holds the document.
    pub fn channel_reread(&mut self, document_id: Id<Document>) -> bool {
        let Some(channel_id) = self.channel_anywhere(document_id) else {
            return false;
        };
        let copies = self.documents_anywhere(channel_id);
        self.end_channel(channel_id);
        for document_id in copies {
            self.store(document_id, StoreWrite::Erase);
        }
        self.open_channel(channel_id);
        true
    }

    /// Every document of `channel_id` this thread knows, whether the channel
    /// is open, opening or closed.
    fn documents_anywhere(&self, channel_id: Id<Channel>) -> HashSet<Id<Document>> {
        let open = self
            .channels
            .get(&channel_id)
            .map(ChannelState::document_ids);
        let opening = self
            .opening
            .get(&channel_id)
            .and_then(Option::as_ref)
            .map(OpeningChannel::document_ids);
        let closed = self
            .closed_channels
            .get(&channel_id)
            .map(|closed| closed.documents.clone());
        [open, opening, closed]
            .into_iter()
            .flatten()
            .flatten()
            .collect()
    }

    /// The channel whose `meta` is `document_id`, whether it is open,
    /// opening or closed.
    pub(crate) fn channel_of_meta_anywhere(
        &self,
        document_id: Id<Document>,
    ) -> Option<Id<Channel>> {
        let meta = Id::<Meta>::from_document(document_id);
        let open = self
            .channels
            .iter()
            .find(|(_, c)| c.meta_id() == meta)
            .map(|(id, _)| *id);
        let opening = || {
            self.opening
                .iter()
                .find(|(_, o)| o.as_ref().is_some_and(|o| o.meta_id() == meta))
                .map(|(id, _)| *id)
        };
        let closed = || {
            self.closed_channels
                .iter()
                .find(|(_, c)| c.meta == meta)
                .map(|(id, _)| *id)
        };
        open.or_else(opening).or_else(closed)
    }

    /// Drop an opening that failed, end the session of each document it asked
    /// for, and tell the view.
    fn end_opening(&mut self, channel_id: Id<Channel>, cause: &dyn std::fmt::Debug) {
        self.drop_opening(channel_id);
        self.end_light_channel(channel_id);
        // A command that waited on the open writes nothing: a ring ends at its timeout.
        self.held_for_open.remove(&channel_id);
        self.fail_removals(channel_id);
        self.channel_open_failed(channel_id, cause);
    }

    /// Close the documents an opening of `channel_id` asked for, and forget
    /// the opening.
    fn drop_opening(&mut self, channel_id: Id<Channel>) {
        if let Some(Some(opening)) = self.opening.remove(&channel_id) {
            for document_id in opening.document_ids() {
                self.forget_murmure_session(document_id);
                self.ask(SyncCommand::CloseDocument { document_id });
            }
        }
    }

    /// An open sent before any catalogue listed `channel_id` walked its log
    /// under the rule of a document, which admits no self-join. The log did
    /// not extend the footing this client kept (`SYNC-230`). A catalogue
    /// read since then opens it again under the rule of its space. A space
    /// still to be read holds it until then. With every space read and none
    /// listing it, the open fails. The held open trusts no key and lands no
    /// delta: only the strict walk of a later open does.
    fn await_listing(&mut self, channel_id: Id<Channel>) {
        self.drop_opening(channel_id);
        if self.listing(channel_id).is_some() {
            return self.open_channel(channel_id);
        }
        // A channel no listing placed yet waits for one: only its place
        // names the space that may list it (`MURMURE-879`).
        if self.no_space_left() && self.listed_channels.answered() {
            return self.end_opening(channel_id, &OpenFailure::KeyUnsigned);
        }
        tracing::info!("Logic: channel {channel_id} waits for a catalogue that lists it");
        self.awaiting_listing.insert(channel_id);
    }

    /// The catalogue of `space_id` changed: each channel it lists that
    /// waited for a listing opens again, under the rule of the space.
    pub(crate) fn reopen_listed(&mut self, space_id: Id<Space>) {
        let Some(space) = self.spaces.get(&space_id) else {
            return;
        };
        let listed: Vec<Id<Channel>> = space
            .state
            .catalogue()
            .iter()
            .map(|entry| entry.channel_id)
            .filter(|channel_id| self.awaiting_listing.contains(channel_id))
            .filter(|channel_id| self.home_space(*channel_id) == Some(space_id))
            .filter(|channel_id| space.state.sealed_key(*channel_id).is_ok())
            .collect();
        for channel_id in listed {
            self.open_channel(channel_id);
        }
    }

    /// Whether no space is left that could list a channel waiting for a
    /// listing. None is opening, and either one is open or the relay's
    /// listing names none still to read. With neither, a space may yet
    /// open, after a reload, and the channel waits for it.
    pub(crate) fn no_space_left(&self) -> bool {
        self.space_opening.is_empty()
            && (!self.spaces.is_empty() || self.listed_channels.every_space_in(&self.spaces))
    }

    /// Once no space is left opening, a channel still waiting for a
    /// listing has none to wait for, and its open fails.
    pub(crate) fn fail_unlisted(&mut self) {
        if !self.space_opening.is_empty() {
            return;
        }
        let waiting: Vec<Id<Channel>> = self.awaiting_listing.drain().collect();
        for channel_id in waiting {
            self.end_opening(channel_id, &OpenFailure::KeyUnsigned);
        }
    }
}
