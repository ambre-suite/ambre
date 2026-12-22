//! What a channel reads back for the view: the read position, the unread
//! counts and mentions, the held segments, the messages and the search
//! (`features/ambre-spec-murmure-unread.md`).
use super::records::{content_of, identity_of, segment_entries};
use super::{SegmentCounts, amending, read_messages};
use crate::ChannelState;
use crate::logic::document::schema::{self, Fields, MessageKey, Root};
use crate::logic::error::MurmureError;
use crate::logic::mention;
use crate::logic::search::Query;
use crate::logic::sequence::{Position, Sequence};
use crate::message::{ChannelMatches, MessageView, SearchMatch};
use ambre_bus::{Mentions, Unread};
use ambre_core::id::{Document, Id, Message, Segment, User};
use ambre_core::{Relay, Seq};
use std::ops::ControlFlow;

impl ChannelState {
    /// Where `message` of `segment` stands in the relay's order, `None` for
    /// a segment the channel does not hold.
    pub fn position(&self, segment: Id<Segment>, message: Id<Message>) -> Option<Position> {
        let document_id = segment.document_id();
        self.doc(document_id)?;
        Some(
            self.sequences
                .get(&document_id)
                .map_or(Position::Unknown, |s| s.position(message)),
        )
    }

    /// The highest number the relay delivered for `document_id`, `Seq::ZERO`
    /// for none.
    pub fn delivered(&self, document_id: Id<Document>) -> Seq<Relay> {
        self.sequences
            .get(&document_id)
            .map_or(Seq::<Relay>::ZERO, Sequence::delivered)
    }

    /// The messages of `segment` past the cursor `read`, written by someone
    /// other than `me` (`MURMURE-113`, `MURMURE-120`).
    ///
    /// A message known only to lie in a snapshot counts when the snapshot
    /// reaches past the cursor. One not numbered yet counts too: the count
    /// may run over, never under. A reaction or an edit creates no message,
    /// so it never counts.
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] for a segment the channel does not hold.
    pub fn unread(
        &self,
        segment: Id<Segment>,
        read: Seq<Relay>,
        me: Id<User>,
    ) -> Result<ambre_core::Count<Unread>, MurmureError> {
        self.counts(segment, read, me).map(|counts| counts.unread)
    }

    /// The messages [`ChannelState::unread`] counts that mention `me` or the
    /// channel (`MURMURE-233`). The marks decide, never the summaries, so a
    /// false claim reads as nothing here (`MURMURE-104`).
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] for a segment the channel does not hold.
    pub fn mentions(
        &self,
        segment: Id<Segment>,
        read: Seq<Relay>,
        me: Id<User>,
    ) -> Result<ambre_core::Count<Mentions>, MurmureError> {
        self.counts(segment, read, me).map(|counts| counts.mentions)
    }

    /// [`ChannelState::unread`] and [`ChannelState::mentions`] of `segment`,
    /// read in one walk of its messages.
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] for a segment the channel does not hold.
    pub fn counts(
        &self,
        segment: Id<Segment>,
        read: Seq<Relay>,
        me: Id<User>,
    ) -> Result<SegmentCounts, MurmureError> {
        let channel = self.channel_id;
        let mut counts = SegmentCounts::default();
        self.each_unread(segment.document_id(), read, me, |_, message| {
            counts.unread = counts.unread.incremented();
            // The marks decide, never the summary (`MURMURE-233`).
            if content_of(message)
                .is_some_and(|content| mention::names(&mention::read(&content, channel), me))
            {
                counts.mentions = counts.mentions.incremented();
            }
            ControlFlow::Continue(())
        })?;
        Ok(counts)
    }

    /// The replies of the held thread `thread` past the cursor `read` that
    /// mention `me` or the channel (the Murmure threads spec). They count on
    /// the channel as a message of a segment does.
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] for a thread the channel does not hold.
    pub fn thread_mentions(
        &self,
        thread: Id<Document>,
        read: Seq<Relay>,
        me: Id<User>,
    ) -> Result<ambre_core::Count<Mentions>, MurmureError> {
        if !self.is_thread(thread) {
            return Err(MurmureError::NotHeld(thread));
        }
        let channel = self.channel_id;
        let mut mentions = ambre_core::Count::<Mentions>::ZERO;
        self.each_unread(thread, read, me, |_, message| {
            if content_of(message)
                .is_some_and(|content| mention::names(&mention::read(&content, channel), me))
            {
                mentions = mentions.incremented();
            }
            ControlFlow::Continue(())
        })?;
        Ok(mentions)
    }

    /// The first reply of the held thread `thread`, in list order, past the
    /// cursor `read` and written by someone other than `me` (`MURMURE-914`).
    /// `None` when every reply is read.
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] for a thread the channel does not hold.
    pub fn first_unread_reply(
        &self,
        thread: Id<Document>,
        read: Seq<Relay>,
        me: Id<User>,
    ) -> Result<Option<Id<Message>>, MurmureError> {
        if !self.is_thread(thread) {
            return Err(MurmureError::NotHeld(thread));
        }
        let mut first = None;
        self.each_unread(thread, read, me, |id, _| {
            first = Some(id);
            ControlFlow::Break(())
        })?;
        Ok(first)
    }

    /// The first message of the held segments, in list order, past the
    /// cursor `read_of` gives its segment and written by someone other than
    /// `me` (`MURMURE-499`). `None` when every held message is read.
    ///
    /// A message not numbered yet reads as unread, as it counts.
    pub fn first_unread(
        &self,
        read_of: impl Fn(Id<Segment>) -> Seq<Relay>,
        me: Id<User>,
    ) -> Option<Id<Message>> {
        let held = self.held_segments();
        segment_entries(&self.meta.doc)
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| held.contains(id))
            .find_map(|segment| {
                let mut first = None;
                let read = read_of(segment);
                let found = self.each_unread(segment.document_id(), read, me, |id, _| {
                    first = Some(id);
                    ControlFlow::Break(())
                });
                found.ok().and(first)
            })
    }

    /// Hand `each` every message of a held segment or thread past `read`,
    /// in list order, written by someone other than `me`, until it breaks.
    ///
    /// The walk reads only the author of a message this member wrote. A
    /// segment of its own messages thus counts at the pace it sends.
    fn each_unread(
        &self,
        document_id: Id<Document>,
        read: Seq<Relay>,
        me: Id<User>,
        mut each: impl FnMut(Id<Message>, &Fields<MessageKey>) -> ControlFlow<()>,
    ) -> Result<(), MurmureError> {
        let doc = self
            .doc(document_id)
            .ok_or(MurmureError::NotHeld(document_id))?;
        let sequence = self.sequences.get(&document_id);
        let mine = me.to_string();
        let mut walk = ControlFlow::Continue(());
        crate::logic::document::schema::root_list(doc, Root::Messages).for_each(|item| {
            if walk.is_break() {
                return;
            }
            let Some(message) = crate::logic::document::schema::fields_of(item) else {
                return;
            };
            // The spelling this client writes: no parse to learn it is mine.
            if schema::string(&message, MessageKey::Author).is_none_or(|author| author == mine) {
                return;
            }
            let Some((id, author)) = identity_of(&message) else {
                return;
            };
            if author == me {
                return;
            }
            let past = match sequence.map_or(Position::Unknown, |s| s.position(id)) {
                Position::Exact(seq) | Position::AtMost(seq) => seq > read,
                Position::Unknown => true,
            };
            if past {
                walk = each(id, &message);
            }
        });
        Ok(())
    }

    /// Every segment the channel holds in memory: the live ones, then the
    /// older ones loaded on demand.
    pub fn held_segments(&self) -> Vec<Id<Segment>> {
        [Some(&self.active), self.closing.as_ref()]
            .into_iter()
            .flatten()
            .map(|held| Id::<Segment>::from_document(held.id))
            .chain(self.loaded.keys().copied())
            .collect()
    }

    /// The segments `meta` lists after `segment`, in list order: the ones
    /// whose messages all come later.
    pub fn segments_after(&self, segment: Id<Segment>) -> Vec<Id<Segment>> {
        segment_entries(&self.meta.doc)
            .into_iter()
            .map(|(id, _)| id)
            .skip_while(|id| *id != segment)
            .skip(1)
            .collect()
    }

    /// The messages of one held segment, in list order.
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] for an identifier the channel does not hold.
    pub fn messages(&self, segment: Id<Segment>) -> Result<Vec<MessageView>, MurmureError> {
        let document_id = segment.document_id();
        self.read_segment(segment)
            .ok_or(MurmureError::NotHeld(document_id))
    }

    /// The messages of one held segment as its members read them. Each
    /// amendment of a locked segment lies over the message it names, and
    /// each root carries the head of its thread.
    pub(super) fn read_segment(&self, segment: Id<Segment>) -> Option<Vec<MessageView>> {
        let mut messages = read_messages(self.doc(segment.document_id())?, self.channel_id);
        if let Some(amendments) = self.amendments.get(&segment) {
            amending::overlay(&amendments.doc, &mut messages, self.channel_id);
        }
        self.overlay_threads(&mut messages);
        Some(messages)
    }

    /// The messages of every held segment that match `query`, and which
    /// segments were read (the Murmure search spec).
    ///
    /// It reads only what the channel holds: a final segment not loaded is
    /// listed, never fetched, and nothing leaves the engine.
    pub fn search(&self, query: &Query) -> ChannelMatches {
        let listed = segment_entries(&self.meta.doc);
        let held = self.held_segments();
        let covered: Vec<Id<Segment>> = listed
            .iter()
            .map(|(id, _)| *id)
            .filter(|id| held.contains(id))
            .collect();
        let matches = covered
            .iter()
            .filter_map(|segment| Some((*segment, self.read_segment(*segment)?)))
            .flat_map(|(segment, messages)| {
                messages
                    .into_iter()
                    .filter(|message| query.matches(&message.text))
                    .map(move |message| SearchMatch { segment, message })
            })
            .collect();
        ChannelMatches {
            channel_id: self.channel_id,
            covered,
            listed: ambre_core::Count::<crate::message::Segments>::of(listed.len()),
            matches,
        }
    }
}
