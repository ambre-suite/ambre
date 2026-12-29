//! The words of the pinned messages (`features/ambre-spec-murmure-pins.md section 3`).
//!
//! A pin names its message and its segment, and no word of it. The channel
//! reads the message out of a segment it holds. It opens any other segment for
//! that read alone, so a pin a year old loads no history around it
//! (`MURMURE-345`).

use std::collections::{HashMap, HashSet};

use ambre_core::id::{Document, Id, Message, Segment};

use super::alone::{Admitted, Alone};
use super::{ChannelState, amending, read_messages};
use crate::logic::document::schema::{self, Root};
use crate::logic::error::MurmureError;
use crate::message::{Deletion, MessageView, PinShown, PinView};

ambre_core::define_flag! {
    /// Whether the user asked for the list of pins since the channel opened.
    pub(super) enum Listing {
        /// The channel reads no segment for its pins.
        Unasked,
        /// Each pin shows its message.
        Asked,
    }
}

/// What the channel read of the pinned messages it does not hold.
#[derive(Debug, Default)]
pub(super) struct PinReads {
    listing: Listing,
    /// Each message read. `None` for one deleted, or absent from its segment.
    read: HashMap<(Id<Segment>, Id<Message>), Option<MessageView>>,
    /// The segments read since the list was last asked for.
    done: HashSet<Id<Segment>>,
    /// The segments that could not be read.
    failed: HashSet<Id<Segment>>,
    /// The document open for the list alone, while its bytes arrive.
    pub(super) reading: Option<Alone>,
    /// The pins the view last heard.
    told: Vec<PinView>,
}

/// The next move of the read of the pinned messages.
#[derive(Debug, PartialEq, Eq)]
pub enum PinStep {
    /// Open this document for the read alone. [`ChannelState::pin_ready`] reads
    /// it once its bytes are in.
    Open(Id<Document>),
    /// Nothing to open now.
    Rest,
}

impl PinReads {
    /// Whether the message of a segment not held is known to show nothing.
    pub(super) fn is_gone(&self, segment: Id<Segment>, message: Id<Message>) -> bool {
        self.read.get(&(segment, message)) == Some(&None)
    }
}

impl ChannelState {
    /// The user opened the list of pins. Each segment is read again, since an
    /// amendment may have changed a message meanwhile. What was read before
    /// shows until then.
    pub fn list_pins(&mut self) {
        self.pin_reads.listing = Listing::Asked;
        self.pin_reads.done.clear();
        self.pin_reads.failed.clear();
    }

    /// The next segment to open for the list of pins, one at a time.
    pub fn pin_step(&mut self) -> PinStep {
        let removal = self.sweep.as_ref().is_some_and(|s| s.reading.is_some());
        if self.pin_reads.listing == Listing::Unasked || self.pin_reads.reading.is_some() || removal
        {
            return PinStep::Rest;
        }
        let next = self
            .pins()
            .into_iter()
            .map(|pin| pin.segment)
            .find(|segment| {
                !self.holds(segment.document_id())
                    && !self.pin_reads.done.contains(segment)
                    && !self.pin_reads.failed.contains(segment)
            });
        let Some(segment) = next else {
            return PinStep::Rest;
        };
        let amendments = amending::named_amendments(&self.meta.doc, segment);
        self.pin_reads.reading = Some(Alone::segment(segment, amendments));
        PinStep::Open(segment.document_id())
    }

    /// Whether `document_id` is open for the list of pins.
    pub fn is_pin_read(&self, document_id: Id<Document>) -> bool {
        let reading = self.pin_reads.reading.as_ref();
        reading.is_some_and(|reading| reading.document_id == document_id)
    }

    /// The document the list of pins opened has all its bytes: read the pinned
    /// messages out of it. The caller closes it.
    ///
    /// Returns the amendments to open next for the segment just read, if any.
    /// Otherwise the caller asks [`ChannelState::pin_step`] again.
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] when the list opened no such document, and
    /// every refusal of the check. The pins of the segment then read as
    /// unreadable.
    pub fn pin_ready(
        &mut self,
        document_id: Id<Document>,
    ) -> Result<Option<Id<Document>>, MurmureError> {
        let reading = self
            .pin_reads
            .reading
            .take_if(|reading| reading.document_id == document_id)
            .ok_or(MurmureError::NotHeld(document_id))?;
        let segment = reading.segment;
        let admitted = self.admit_alone(reading).inspect_err(|_| {
            self.pin_reads.failed.insert(segment);
        })?;
        let (doc, amendments) = match admitted {
            Admitted::Segment {
                doc,
                amendments: Some(id),
            } => {
                self.pin_reads.reading = Some(Alone::amendments(id, segment, Some(doc)));
                return Ok(Some(id));
            }
            Admitted::Segment {
                doc,
                amendments: None,
            } => (Some(doc), None),
            Admitted::Amendments { segment, doc } => (segment, Some(doc)),
        };
        let mut messages = match &doc {
            Some(doc) => read_messages(doc, self.channel_id),
            None => Vec::new(),
        };
        let wanted: HashSet<Id<Message>> = self
            .pins()
            .into_iter()
            .filter(|pin| pin.segment == segment)
            .map(|pin| pin.message)
            .collect();
        messages.retain(|message| wanted.contains(&message.id));
        if let Some(amendments) = &amendments {
            amending::overlay(amendments, &mut messages, self.channel_id);
        }
        let mut read: HashMap<Id<Message>, MessageView> = messages
            .into_iter()
            .filter(|message| message.deleted == Deletion::Live)
            .map(|message| (message.id, message))
            .collect();
        let read = wanted
            .into_iter()
            .map(|message| ((segment, message), read.remove(&message)));
        self.pin_reads.read.extend(read);
        self.pin_reads.done.insert(segment);
        Ok(None)
    }

    /// The document the list of pins opened could not open.
    pub fn pin_failed(&mut self, document_id: Id<Document>) {
        let reading = &mut self.pin_reads.reading;
        if let Some(reading) = reading.take_if(|r| r.document_id == document_id) {
            self.pin_reads.failed.insert(reading.segment);
        }
    }

    /// The pins of the channel when they changed since the last call, newest
    /// first (`MURMURE-339`). A channel that never held one reads nothing.
    pub fn pins_news(&mut self) -> Option<Vec<PinView>> {
        if self.pin_reads.told.is_empty()
            && schema::root_map(&self.meta.doc, Root::Pinned).is_empty()
        {
            return None;
        }
        let pins: Vec<PinView> = self
            .pins()
            .into_iter()
            .map(|pin| PinView {
                pin,
                shown: self.pin_shown(pin.segment, pin.message),
            })
            .collect();
        let listed: HashSet<_> = pins
            .iter()
            .map(|p| (p.pin.segment, p.pin.message))
            .collect();
        // A message known to be gone stays known: its pin is not listed.
        self.pin_reads
            .read
            .retain(|place, read| read.is_none() || listed.contains(place));
        if pins == self.pin_reads.told {
            return None;
        }
        self.pin_reads.told.clone_from(&pins);
        Some(pins)
    }

    /// Whether the view holds pins of this channel.
    #[must_use]
    pub fn told_pins(&self) -> bool {
        !self.pin_reads.told.is_empty()
    }

    /// Whether the user opened the list of pins since the channel opened.
    #[must_use]
    pub fn lists_pins(&self) -> bool {
        self.pin_reads.listing == Listing::Asked
    }

    /// What the list shows of one pin.
    fn pin_shown(&self, segment: Id<Segment>, message: Id<Message>) -> PinShown {
        if let Some(view) = self.pin_message(segment, message) {
            return PinShown::Message(Box::new(view));
        }
        match self.pin_reads.read.get(&(segment, message)) {
            Some(Some(view)) => PinShown::Message(Box::new(view.clone())),
            _ if self.pin_reads.failed.contains(&segment) => PinShown::Unreadable,
            _ => PinShown::Loading,
        }
    }
}
