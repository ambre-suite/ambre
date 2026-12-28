//! The older segments the view asks for: the band it shows, the request,
//! the retry and the load (`features/ambre-spec-murmure-segments.md`).
use super::records::{segment_entries, segment_span};
use crate::ChannelState;
use crate::logic::delta::{self, Arrival, Rules};
use crate::logic::document::schema::{self, DocumentKind, SegmentState};
use crate::logic::error::MurmureError;
use crate::message::{MurmureEvent, Unreadable};
use ambre_core::id::{Document, Id, Segment};
use ambre_core::{LoroPayload, Payload, SnapshotBytes};

impl ChannelState {
    /// The final segment listed just before `segment`, the one a scroll past
    /// the oldest loaded message asks for.
    pub fn older_than(&self, segment: Id<Segment>) -> Option<Id<Segment>> {
        let entries = segment_entries(&self.meta.doc);
        let position = entries.iter().position(|(id, _)| *id == segment)?;
        entries
            .iter()
            .take(position)
            .rev()
            .find(|(_, state)| *state == SegmentState::Final)
            .map(|(id, _)| *id)
    }

    /// The band that stands for the final segment `document_id`, which could
    /// not open for `cause` (`MURMURE-218`, `MURMURE-220`). A closing segment
    /// the channel opened without has one too (`MURMURE-502`).
    ///
    /// `None` for a document that is no final or closing segment `meta` lists,
    /// for one held or loaded, and for the successor. Its span runs from its
    /// `from_ts` to the `from_ts` of the next listed segment.
    pub fn band(&self, document_id: Id<Document>, cause: Unreadable) -> Option<MurmureEvent> {
        let segment = Id::<Segment>::from_document(document_id);
        if self.loaded.contains_key(&segment)
            || self.is_successor(segment)
            || self.closing_id() == Some(segment)
        {
            return None;
        }
        let (from, to) = segment_span(&self.meta.doc, segment)?;
        Some(MurmureEvent::Unreadable {
            segment,
            cause,
            from,
            to,
        })
    }

    /// Every final segment `meta` lists, in list order, loaded or not.
    ///
    /// Reaching the latest message reads them all (`MURMURE-115`). Their
    /// content no longer moves, so the relay may advance their cursors to
    /// their last number with no message skipped.
    pub fn final_segments(&self) -> Vec<Id<Segment>> {
        segment_entries(&self.meta.doc)
            .into_iter()
            .filter(|(_, state)| *state == SegmentState::Final)
            .map(|(id, _)| id)
            .collect()
    }

    /// Ask for the final segment listed before `segment`, the one a scroll
    /// past the oldest loaded message needs (`MURMURE-023`).
    ///
    /// Returns the document to open, or `None` when there is no older segment,
    /// or when it is already loaded or on its way. Its bytes then go to
    /// [`ChannelState::apply_remote`], and [`ChannelState::older_ready`] reads
    /// them once they are all in.
    pub fn request_older(&mut self, segment: Id<Segment>) -> Option<Id<Segment>> {
        let older = self.older_than(segment)?;
        if self.loaded.contains_key(&older) || self.pending.contains_key(&older) {
            return None;
        }
        self.pending.insert(older, Vec::new());
        Some(older)
    }

    /// Ask again for the final segment `segment`, which the list shows as a
    /// band (`MURMURE-514`).
    ///
    /// Returns the document to open, or `None` when `meta` lists no such
    /// final segment, or when it is already loaded or on its way. Its bytes
    /// then take the path of [`ChannelState::request_older`].
    pub fn retry(&mut self, segment: Id<Segment>) -> Option<Id<Segment>> {
        if self.listed_as(segment) != Some(SegmentState::Final)
            || self.loaded.contains_key(&segment)
            || self.pending.contains_key(&segment)
        {
            return None;
        }
        self.pending.insert(segment, Vec::new());
        Some(segment)
    }

    /// Whether `segment` is the closing segment `meta` lists and the channel
    /// opened without (`MURMURE-502`). Only a new opening fetches it again
    /// (`MURMURE-514`).
    pub fn lacks_closing(&self, segment: Id<Segment>) -> bool {
        self.listed_as(segment) == Some(SegmentState::Closing) && self.closing_id() != Some(segment)
    }

    /// The state `meta` lists `segment` in, or `None` when it lists no such
    /// segment.
    pub(super) fn listed_as(&self, segment: Id<Segment>) -> Option<SegmentState> {
        segment_entries(&self.meta.doc)
            .into_iter()
            .find(|(id, _)| *id == segment)
            .map(|(_, state)| state)
    }

    /// Whether `document_id` is an older segment still arriving.
    ///
    /// Takes the routing address, which names no kind: a document this
    /// channel did not ask for is simply not pending.
    pub fn is_pending(&self, document_id: Id<Document>) -> bool {
        self.pending
            .contains_key(&Id::<Segment>::from_document(document_id))
            || self.amendments_pending.contains_key(&document_id)
            || self.threads_pending.contains_key(&document_id)
    }

    /// Give up an older segment, a successor, an amendments or a thread
    /// document that could not open, so it can be asked again. Returns
    /// `false` when none of that identifier was asked for.
    pub fn cancel_older(&mut self, document_id: Id<Document>) -> bool {
        if self.amendments_pending.remove(&document_id).is_some() {
            return true;
        }
        if self.threads_pending.remove(&document_id).is_some() {
            self.sequences.remove(&document_id);
            self.end_seek_of(document_id);
            // The next walk asks for the thread again.
            self.threads_scanned.clear();
            return true;
        }
        let segment = Id::<Segment>::from_document(document_id);
        self.sequences.remove(&document_id);
        self.forget_successor(segment);
        self.pending.remove(&segment).is_some()
    }

    /// The older segment, the successor or the amendments document
    /// `document_id` has all its bytes: check it and hold it (`MURMURE-023`,
    /// `MURMURE-065`).
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] when no document of that identifier was
    /// asked for, and every refusal of [`ChannelState::load_older`]. A
    /// refused document is dropped, so it can be asked again.
    pub fn older_ready(&mut self, document_id: Id<Document>) -> Result<MurmureEvent, MurmureError> {
        if let Some(pending) = self.amendments_pending.remove(&document_id) {
            return self.amendments_ready(document_id, pending);
        }
        if let Some(pending) = self.threads_pending.remove(&document_id) {
            let ready = self.thread_ready(document_id, pending);
            if ready.is_err() {
                self.sequences.remove(&document_id);
                self.threads_scanned.clear();
            }
            return ready;
        }
        let segment = Id::<Segment>::from_document(document_id);
        let arrivals = self
            .pending
            .remove(&segment)
            .ok_or(MurmureError::NotHeld(document_id))?;
        let loaded = if self.is_successor(segment) {
            let ready = self.successor_ready(segment, arrivals);
            if ready.is_err() {
                self.successor_failed(segment);
            }
            ready
        } else {
            self.load_older_from(segment, arrivals)
        };
        if loaded.is_err() {
            self.sequences.remove(&document_id);
        }
        loaded
    }

    /// Load an older segment the view asked for (`MURMURE-023`).
    ///
    /// # Errors
    /// [`MurmureError::NotOlder`] when `meta` lists no final segment of that
    /// identifier, and every refusal of the header check.
    pub fn load_older(
        &mut self,
        segment: Id<Segment>,
        payload: &Payload<SnapshotBytes>,
    ) -> Result<MurmureEvent, MurmureError> {
        let arrival = Arrival::Bytes(LoroPayload::Snapshot(payload.clone()));
        self.load_older_from(segment, vec![arrival])
    }

    fn load_older_from(
        &mut self,
        segment: Id<Segment>,
        arrivals: Vec<Arrival>,
    ) -> Result<MurmureEvent, MurmureError> {
        let document_id = segment.document_id();
        let listed = segment_entries(&self.meta.doc)
            .into_iter()
            .any(|(id, state)| id == segment && state == SegmentState::Final);
        if !listed {
            return Err(MurmureError::NotOlder(document_id));
        }
        let mut left = Vec::new();
        let doc = schema::admit_with(DocumentKind::Segment, self.channel_id, document_id, |doc| {
            left = delta::import_arrivals(doc, arrivals, document_id, Rules::Segment)?;
            Ok(())
        })?;
        if let Some(sequence) = self.sequences.get_mut(&document_id) {
            sequence.resolve(&doc);
        }
        self.loaded.insert(segment, doc);
        self.note_cut(document_id, &left);
        let messages = self.read_segment(segment).unwrap_or_default();
        Ok(MurmureEvent::Messages { segment, messages })
    }
}
