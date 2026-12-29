//! What the view reads of the channels: the counts, the unread marks, the
//! cues and the search (the Murmure unread spec).

use super::*;
use crate::message::{ChannelMatches, MurmureEvent};
use crate::{MurmureError, Position, Query, Sent};
use ambre_bus::SyncCommand;
use ambre_bus::{ChannelActivity, ChannelDocumentKind, DocumentActivity};
use ambre_bus::{Relay, Seq, SignedDelta, Unread};
use ambre_core::id::{Channel, Document, Id, Message, Segment};
use std::collections::HashMap;

impl<D> Runtime<D> {
    /// The mark of an open channel, counted, or `None` when its count is
    /// not known yet.
    pub fn counted(&self, channel_id: Id<Channel>) -> Option<ChannelActivity> {
        let channel = self.channels.get(&channel_id)?;
        let counts = counts_of(channel, &self.read_cursors, self.my_user_id?)?;
        Some(
            counts
                .with_mentions(self.thread_mentions(channel_id))
                .activity(channel_id),
        )
    }

    /// Hand the view the count of an open channel, once it is known.
    pub(super) fn emit_count(&self, channel_id: Id<Channel>) {
        if let Some(mark) = self.counted(channel_id) {
            let unread = mark.unread;
            self.emit(UiEvent::ChannelActivity {
                channels: vec![mark],
            });
            self.emit_counted_first_unread(channel_id, unread);
        }
    }

    /// Hand the view the first unread message of an open channel the caller
    /// just counted at `unread`. The line of the message list sits above it.
    /// A count of zero names no first message, and walks nothing.
    pub(super) fn emit_counted_first_unread(
        &self,
        channel_id: Id<Channel>,
        unread: Option<ambre_core::Count<Unread>>,
    ) {
        let (Some(channel), Some(me)) = (self.channels.get(&channel_id), self.my_user_id) else {
            return;
        };
        if unread.is_some_and(|count| count.is_zero()) {
            let event = MurmureEvent::FirstUnread { message: None };
            return self.emit(UiEvent::Channel { channel_id, event });
        }
        let read_of = |segment: Id<Segment>| {
            self.read_cursors
                .get(&segment.document_id())
                .map_or(Seq::<Relay>::ZERO, |cursor| cursor.read)
        };
        let message = channel.first_unread(read_of, me);
        let event = MurmureEvent::FirstUnread { message };
        self.emit(UiEvent::Channel { channel_id, event });
    }

    /// Hand the delta of a reaction, an edit or a delete to the Sync worker
    /// with its summary. The view takes the segment's messages (the Murmure
    /// reactions and messages specs). A change that wrote nothing sends
    /// nothing.
    pub(super) fn send_change(
        &mut self,
        channel_id: Id<Channel>,
        reacted: Result<Option<Sent>, MurmureError>,
    ) {
        match reacted {
            Ok(Some(sent)) => {
                self.ask(SyncCommand::SendUpdate {
                    document_id: sent.document,
                    payload: sent.delta,
                    summary: Some(sent.summary),
                });
                self.emit(UiEvent::Channel {
                    channel_id,
                    event: sent.event,
                });
                // An edit or a delete may change what a pin shows.
                self.tell_pins(channel_id);
            }
            Ok(None) => {}
            Err(error) => {
                tracing::warn!("Logic: change on channel {channel_id} refused: {error}");
            }
        }
    }

    /// Mark `message` unread: it and every message after it in the channel
    /// read as unread, and no cursor of another channel moves.
    ///
    /// The cursor of its segment moves to just before its number, and the
    /// cursor of each segment listed after it to the start. A message the
    /// relay has not numbered exactly cannot place a cursor, so the mark is
    /// refused rather than guessed.
    pub(super) fn mark_unread(
        &mut self,
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        message: Id<Message>,
    ) {
        let Some(channel) = self.channels.get(&channel_id) else {
            return;
        };
        let seq = match channel.position(segment, message) {
            Some(Position::Exact(seq)) => seq,
            other => {
                tracing::warn!(
                    "Logic: mark unread on {message} in {segment}: no exact number ({other:?}); refused"
                );
                return;
            }
        };
        let mut cursors = vec![(segment, seq.before())];
        cursors.extend(
            channel
                .segments_after(segment)
                .into_iter()
                .map(|later| (later, Seq::<Relay>::ZERO)),
        );
        for &(moved, read) in &cursors {
            self.read_cursors.insert(
                moved.document_id(),
                ReadCursor {
                    read,
                    active: ambre_bus::Activity::Active,
                },
            );
        }
        self.ask(SyncCommand::MoveReadCursors { cursors });
        self.emit_count(channel_id);
    }

    /// Hand the view the relay's activity answer, one mark per channel: a
    /// channel is active when any of its segments is (`MURMURE-864`).
    ///
    /// Opens nothing: the answer is a yes or no per document, with this
    /// user's own cursor on it. An open channel counts its unread messages
    /// from those cursors. A thread keeps its own cursor and activity, which
    /// its signal reads; its replies light no mark of the channel.
    pub fn channel_activity(&mut self, documents: &[DocumentActivity]) {
        let mut channels: Vec<ChannelActivity> = Vec::new();
        let mut index: HashMap<Id<Channel>, usize> = HashMap::new();
        for document in documents {
            self.document_channels
                .insert(document.document_id, document.channel_id);
            self.read_cursors.insert(
                document.document_id,
                ReadCursor {
                    read: document.read,
                    active: document.active,
                },
            );
            let lights = match document.kind {
                ChannelDocumentKind::Segment => document.active,
                ChannelDocumentKind::Meta
                | ChannelDocumentKind::Amendments
                | ChannelDocumentKind::Thread => ambre_bus::Activity::Quiet,
            };
            match index.get(&document.channel_id) {
                Some(&i) => {
                    if let Some(channel) = channels.get_mut(i) {
                        channel.active = channel.active.max(lights);
                    }
                }
                None => {
                    index.insert(document.channel_id, channels.len());
                    channels.push(ChannelActivity {
                        channel_id: document.channel_id,
                        active: lights,
                        unread: None,
                        mentions: None,
                    });
                }
            }
        }
        let mut counted_now = Vec::new();
        for mark in &mut channels {
            if let Some(counted) = self.counted(mark.channel_id) {
                *mark = counted;
                counted_now.push((mark.channel_id, mark.unread));
            }
        }
        self.emit(UiEvent::ChannelActivity { channels });
        for (channel_id, unread) in counted_now {
            self.emit_counted_first_unread(channel_id, unread);
        }
        self.segments_listed(documents);
        self.place_threads();
    }

    /// The cue of a call a delta of another member carries in its sealed summary, if any
    /// (the Murmure calls spec, the ring). A ring of this user rings none of its own pages. Its
    /// decline passes, so the ring stops on its other devices.
    pub fn cue_of(&self, delta: &SignedDelta) -> Option<ambre_bus::CallCue> {
        let cue = delta.summary.as_ref()?.call?;
        let mine = delta.user.is_some() && delta.user == self.my_user_id;
        (!mine || cue.kind == ambre_bus::CueKind::Decline).then_some(cue)
    }

    /// The cue of a call a closed channel's document carried, named to the view under its
    /// channel (the Murmure calls spec, the ring). A document of no closed channel cues
    /// nothing.
    pub fn cue_closed(&mut self, document_id: Id<Document>, cue: ambre_bus::CallCue) {
        let channel_id = self
            .closed_channels
            .iter()
            .find_map(|(channel_id, closed)| closed.holds(document_id).then_some(*channel_id));
        if let Some(channel_id) = channel_id {
            self.emit(UiEvent::CallCue { channel_id, cue });
            self.note_unheld_cue(channel_id, cue);
        }
    }

    /// Whether a delta is a message another member wrote, from its sealed
    /// summary alone (the Murmure notifications spec). `Some(Mentioned)` when
    /// it names this user or the channel. A delta with no summary is none.
    pub fn news_of(&self, delta: &SignedDelta) -> Option<ambre_bus::MentionState> {
        let summary = delta.summary.as_ref()?;
        if summary.kind != ambre_bus::ActivityKind::Content
            || (delta.user.is_some() && delta.user == self.my_user_id)
        {
            return None;
        }
        Some(ambre_bus::MentionState::from_bool(
            summary.mentions_all == ambre_bus::MentionScope::All
                || self
                    .my_user_id
                    .is_some_and(|me| summary.mentions.contains(&me)),
        ))
    }

    /// Search every open channel for `query` (the Murmure search spec). Each
    /// engine reads the segments it holds, and nothing reaches the Sync
    /// worker: the query never leaves the client, and no segment loads.
    pub fn search_messages(&self, query: ambre_core::Validated<ambre_core::SearchQuery>) {
        let mut channels: Vec<ChannelMatches> = match Query::parse(&query) {
            Some(parsed) => self
                .channels
                .values()
                .map(|channel| channel.search(&parsed))
                .collect(),
            None => Vec::new(),
        };
        channels.sort_by_key(|matches| matches.channel_id.to_string());
        self.emit(UiEvent::MessageSearch { query, channels });
    }
}
