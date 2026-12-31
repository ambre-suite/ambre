//! The deltas other members send: their checks, their import into the
//! document they name, and the answer the channel gives back
//! (`MURMURE-024`).
use super::Matching;
use crate::logic::delta::{self, Arrival, Rules, Signer};
use crate::logic::error::MurmureError;
use crate::logic::sequence::{self, Order, Sequence};
use crate::logic::session::Session;
use crate::message::MurmureEvent;
use crate::{ChannelState, ChannelType};
use ambre_core::id::{Document, Id, Message, Segment};
use ambre_core::{DeltaBytes, LoroPayloadRef, Payload, Relay, Seq, SnapshotBytes};
use loro::{LoroDoc, LoroError};

impl ChannelState {
    /// Import a remote delta into the one document it names (`MURMURE-024`).
    ///
    /// A segment answers with its whole message list: the view keys messages
    /// by identifier, so an unchanged one is replaced by itself. `meta` answers
    /// with the name it holds (`MURMURE-054`).
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] for a document the channel does not hold, and
    /// [`MurmureError::Crdt`] for bytes Loro refuses.
    pub fn apply_remote(
        &mut self,
        document_id: Id<Document>,
        payload: LoroPayloadRef<'_>,
    ) -> Result<Vec<MurmureEvent>, MurmureError> {
        self.apply_remote_at(document_id, None, payload)
    }

    /// [`ChannelState::apply_remote`], with where the relay placed the
    /// payload. A segment's messages learn their number from it
    /// (`features/ambre-spec-murmure-unread.md section 3`).
    ///
    /// # Errors
    /// Every refusal of [`ChannelState::apply_remote`].
    pub fn apply_remote_at(
        &mut self,
        document_id: Id<Document>,
        order: Option<Order>,
        payload: LoroPayloadRef<'_>,
    ) -> Result<Vec<MurmureEvent>, MurmureError> {
        // A document open for one read keeps its bytes until it is read.
        if self.arrive_alone(document_id, || Arrival::Bytes(payload.to_payload())) {
            return Ok(Vec::new());
        }
        // An amendments document still arriving keeps its bytes too. It has
        // no message to number, but a fold names how far it reaches.
        if let Some(pending) = self.amendments_pending.get_mut(&document_id) {
            pending.arrivals.push(Arrival::Bytes(payload.to_payload()));
            if let Some(order) = order {
                self.sequences
                    .entry(document_id)
                    .or_default()
                    .note_bare(order, payload);
            }
            return Ok(Vec::new());
        }
        let amendments = self.amended_by(document_id).is_some();
        // An older segment or a thread still arriving keeps its bytes until
        // it is ready. Its numbers are noted now and matched once it is
        // admitted.
        let arriving = match self.threads_pending.get_mut(&document_id) {
            Some(pending) => Some(&mut pending.arrivals),
            None => self
                .pending
                .get_mut(&Id::<Segment>::from_document(document_id)),
        };
        if let Some(arrivals) = arriving {
            arrivals.push(Arrival::Bytes(payload.to_payload()));
            if let Some(order) = order {
                self.sequences
                    .entry(document_id)
                    .or_default()
                    .note(order, payload);
            }
            return Ok(Vec::new());
        }
        let doc = self
            .doc(document_id)
            .ok_or(MurmureError::NotHeld(document_id))?;
        // Loro refuses a shallow snapshot whose trimmed deltas this copy lacks.
        let replaced = match (sequence::import(doc, payload), payload) {
            (Ok(_), _) => None,
            (
                Err(LoroError::ImportUpdatesThatDependsOnOutdatedVersion),
                LoroPayloadRef::Snapshot(snapshot),
            ) if !amendments && matches!(order, Some(Order::Snapshot(_))) => Some(snapshot),
            (Err(error), _) => return Err(error.into()),
        };
        if amendments {
            if let Some(order) = order {
                self.sequences
                    .entry(document_id)
                    .or_default()
                    .note_bare(order, payload);
            }
            return self.answer(document_id, Matching::Skip, None::<fn(&mut Sequence)>);
        }
        if let Some(snapshot) = replaced {
            self.replace_from_shallow(document_id, snapshot)?;
        }
        // Only an update needs the messages matched; a snapshot's numbers
        // ride in its table.
        let matching = if matches!(order, Some(Order::Update(_))) {
            Matching::Resolve
        } else {
            Matching::Skip
        };
        let note = order.map(|order| move |sequence: &mut Sequence| sequence.note(order, payload));
        self.answer(document_id, matching, note)
    }

    /// Hold `snapshot` in place of `document_id`, a copy it could not import
    /// into. A final snapshot is shallow, and Loro refuses it on a
    /// copy that lacks some of the deltas it folds in. Those deltas are
    /// purged, so the copy loads the snapshot and waits for none of them
    /// (`MURMURE-436`).
    ///
    /// # Errors
    /// [`MurmureError::Crdt`] when Loro refuses the snapshot or the PeerID.
    fn replace_from_shallow(
        &mut self,
        document_id: Id<Document>,
        snapshot: &Payload<SnapshotBytes>,
    ) -> Result<(), MurmureError> {
        let fresh = LoroDoc::new();
        if sequence::import(&fresh, LoroPayloadRef::Snapshot(snapshot))?
            .pending
            .is_some()
        {
            return Ok(());
        }
        if let Some(held) = self.held_mut(document_id) {
            if let Some(session) = held.session {
                fresh.set_peer_id(session.peer().get())?;
            }
            held.doc = fresh;
        } else if let Some(doc) = self
            .loaded
            .get_mut(&Id::<Segment>::from_document(document_id))
        {
            *doc = fresh;
        }
        Ok(())
    }

    /// Import a delta a member signed, once the authorship check passed on
    /// it (`MURMURE-029`). A refused delta changes nothing (`MURMURE-030`).
    ///
    /// A segment delta is a JSON update, checked with no document copied
    /// (`MURMURE-226`). `meta` travels binary, and each operation is checked
    /// on a copy of it (`MURMURE-876`). A refused delta still counts as
    /// delivered.
    ///
    /// # Errors
    /// [`MurmureError::Refused`] for a delta the check refuses, and every
    /// refusal of [`ChannelState::apply_remote`].
    pub fn apply_signed(
        &mut self,
        document_id: Id<Document>,
        seq: Seq<Relay>,
        payload: &Payload<DeltaBytes>,
        signer: Signer,
    ) -> Result<Vec<MurmureEvent>, MurmureError> {
        if document_id == self.meta.id {
            delta::check_binary(&self.meta.doc, delta::Binary::Meta, payload, signer)?;
            return self.apply_remote_at(document_id, Some(Order::Update(seq)), payload.into());
        }
        if !self.holds(document_id) {
            return Err(MurmureError::NotHeld(document_id));
        }
        if self.is_read_alone(document_id) {
            let update = delta::read(payload)?;
            self.arrive_alone(document_id, || Arrival::Signed {
                seq,
                update,
                signer,
            });
            return Ok(Vec::new());
        }
        if self.is_amendments(document_id) {
            return self.apply_amendment(document_id, seq, payload, signer);
        }
        let sequence = self.sequences.entry(document_id).or_default();
        sequence.passed(seq);
        let update = delta::read(payload)?;
        let range = delta::range(&update);
        let arriving = match self.threads_pending.get_mut(&document_id) {
            Some(pending) => Some(&mut pending.arrivals),
            None => self
                .pending
                .get_mut(&Id::<Segment>::from_document(document_id)),
        };
        if let Some(arrivals) = arriving {
            sequence.note_range(seq, range);
            arrivals.push(Arrival::Signed {
                seq,
                update,
                signer,
            });
            return Ok(Vec::new());
        }
        let rules = if self.is_thread(document_id) {
            Rules::Thread
        } else {
            Rules::Segment
        };
        let doc = self
            .doc(document_id)
            .ok_or(MurmureError::NotHeld(document_id))?;
        delta::verdict(doc, document_id, rules, &update, signer)?;
        let created = delta::created_messages(&update).pop();
        let numbered = delta::created_with_ops(&update);
        let before = doc.oplog_vv();
        doc.import_json_updates(update)?;
        // The echo of this member's own delta brings no operation: only its
        // number is news, and the view already shows every message.
        let changed = doc.oplog_vv() != before;
        if let (Rules::Segment, Some(message)) = (rules, created) {
            self.arrived = Some((Id::<Segment>::from_document(document_id), message));
        }
        let sequence = self.sequences.entry(document_id).or_default();
        if sequence.number(seq, range.clone(), &numbered) == sequence::Numbered::Done {
            if !changed {
                return Ok(Vec::new());
            }
            return self.answer(document_id, Matching::Skip, None::<fn(&mut Sequence)>);
        }
        let note = move |sequence: &mut Sequence| sequence.note_range(seq, range);
        self.answer(document_id, Matching::Resolve, Some(note))
    }

    /// The last message a remote delta brought to a segment since the last
    /// call, so a notification opens at it (`MURMURE-507`).
    pub fn take_arrived(&mut self) -> Option<(Id<Segment>, Id<Message>)> {
        self.arrived.take()
    }

    /// What a document answers once a payload is in: `meta` its name, a
    /// segment its whole message list. `note` records where the payload
    /// stands, and [`Matching::Resolve`] matches the messages against it. A segment
    /// that came with no number keeps no entry.
    pub(super) fn answer(
        &mut self,
        document_id: Id<Document>,
        matching: Matching,
        note: Option<impl FnOnce(&mut Sequence)>,
    ) -> Result<Vec<MurmureEvent>, MurmureError> {
        if document_id == self.meta.id {
            // A view shows the name, and the topic and the category of a
            // private channel. Each is read whole, so a delta that touched
            // something else repeats them.
            let named = MurmureEvent::Named { name: self.name() };
            let placed =
                (self.channel_type() == Some(ChannelType::Private)).then(|| MurmureEvent::Placed {
                    placing: self.placing(),
                });
            return Ok(std::iter::once(named).chain(placed).collect());
        }
        // An amendments document answers with the segment it amends.
        if let Some(segment) = self.amended_by(document_id) {
            let messages = self
                .read_segment(segment)
                .ok_or(MurmureError::NotHeld(segment.document_id()))?;
            return Ok(vec![MurmureEvent::Messages { segment, messages }]);
        }
        let doc = self
            .doc(document_id)
            .ok_or(MurmureError::NotHeld(document_id))?;
        let created = (matching == Matching::Resolve).then(|| sequence::created(doc));
        if let Some(note) = note {
            let sequence = self.sequences.entry(document_id).or_default();
            note(sequence);
            if let Some(created) = created {
                sequence.resolve_created(&created);
            }
        }
        // A thread answers with its replies and the head of its root.
        if let Some(events) = self.thread_answer(document_id) {
            return Ok(events);
        }
        // Every other document is a segment.
        let segment = Id::<Segment>::from_document(document_id);
        let messages = self
            .read_segment(segment)
            .ok_or(MurmureError::NotHeld(document_id))?;
        Ok(vec![MurmureEvent::Messages { segment, messages }])
    }

    /// The PeerID this session writes `document_id` under, `None` before the
    /// Sync worker issued it.
    pub fn peer(&self, document_id: Id<Document>) -> Option<ambre_core::PeerId> {
        self.live()
            .find(|held| held.id == document_id)
            .and_then(|held| held.session)
            .map(Session::peer)
    }
}
