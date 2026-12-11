//! The call messages of a channel: the post that starts a call, its end, a
//! decline, and the calls still live.
use super::read_messages;
use super::records::{call_message, summary_of};
use crate::logic::document::schema::{self, MessageKey, Root};
use crate::logic::error::MurmureError;
use crate::message::{MessageAt, MessageView, MurmureEvent};
use crate::{ChannelState, Sent};
use ambre_bus::{ActivitySummary, Authored, Instant};
use ambre_core::id::{Id, Message, Segment, User};
use loro::{LoroMap, LoroText};

impl ChannelState {
    /// Post the call message of `call` in the active segment, under `author`, the member who
    /// started the call (`MURMURE-408`). The relay seated the starter before, so the message
    /// names a call the relay held.
    ///
    /// The message has an empty body, and comes with an empty `call_end` map. So no end ever
    /// creates a container, and two members who end the call at once write one map. The post
    /// writes one new message map in the segment, and nothing else (`MURMURE-410`).
    ///
    /// # Errors
    /// [`MurmureError::Crdt`] when Loro refuses a write or the export.
    /// [`MurmureError::NoSession`] before the PeerID of the active segment
    /// landed.
    pub fn post_call(
        &mut self,
        call: Id<ambre_core::id::Call>,
        author: Id<User>,
        now: Instant<Authored>,
    ) -> Result<Sent, MurmureError> {
        let segment = self.active_id();
        let (doc, session) = self.active.session()?;
        let id = Id::<Message>::mint();
        let message = crate::logic::document::schema::Fields::new(
            crate::logic::document::schema::root_list(doc, Root::Messages)
                .push_container(LoroMap::new())?,
        );
        message.insert(MessageKey::Id, id.to_string())?;
        message.insert(MessageKey::Author, author.to_string())?;
        message.insert(MessageKey::Ts, schema::ts_value(now))?;
        message.insert_container(MessageKey::Content, LoroText::new())?;
        message.insert_container(MessageKey::Reactions, LoroMap::new())?;
        message.insert(MessageKey::Call, call.to_string())?;
        message.insert_container(MessageKey::CallEnd, LoroMap::new())?;
        let delta = session.export_json(doc)?;
        Ok(Sent {
            segment,
            document: segment.document_id(),
            delta,
            // The cue rings the pages of the other members. They read it from the sealed
            // summary with no document loaded (the Murmure calls spec, the ring).
            summary: ActivitySummary {
                call: Some(ambre_bus::CallCue {
                    call,
                    kind: ambre_bus::CueKind::Ring,
                    at: now,
                }),
                ..summary_of(&[])
            },
            event: MurmureEvent::Messages {
                segment,
                messages: vec![MessageView {
                    id,
                    author,
                    ts: now,
                    text: String::new(),
                    mentions: Vec::new(),
                    styles: Vec::new(),
                    attachments: Vec::new(),
                    reactions: Vec::new(),
                    notice: None,
                    edited: crate::message::Revision::Original,
                    deleted: crate::message::Deletion::Live,
                    thread: None,
                    also_in_thread: None,
                    call: Some(crate::message::CallView {
                        call,
                        end: crate::message::CallEnd::Open,
                        members: None,
                    }),
                }],
            },
        })
    }

    /// Write the end of `user` into the call message of `call` (`MURMURE-591`). The end is one
    /// entry under the member's own key, and nothing else of the message (`MURMURE-598`).
    /// `None` when that member wrote it already, so nothing travels.
    ///
    /// # Errors
    /// [`MurmureError::NoCall`] when no live segment the channel holds names the call. A
    /// message of a final segment takes no end, and the relay ends that call
    /// (`MURMURE-592`). Every refusal of [`ChannelState::live_message`].
    pub fn end_call(
        &mut self,
        call: Id<ambre_core::id::Call>,
        user: Id<User>,
        now: Instant<Authored>,
    ) -> Result<Option<Sent>, MurmureError> {
        self.write_call_end(call, user, now, ambre_bus::CueKind::End)
    }

    /// Write the end of `user` into the call message of `call` as a decline of its ring (the
    /// Murmure calls spec, the ring). The write is the one [`ChannelState::end_call`] makes,
    /// under the member's own key, and its summary cues a decline: the page of the caller
    /// hangs up. `None` when that member wrote its end already.
    ///
    /// # Errors
    /// Every refusal of [`ChannelState::end_call`].
    pub fn decline_call(
        &mut self,
        call: Id<ambre_core::id::Call>,
        user: Id<User>,
        now: Instant<Authored>,
    ) -> Result<Option<Sent>, MurmureError> {
        self.write_call_end(call, user, now, ambre_bus::CueKind::Decline)
    }

    /// The end of `user` in the call message of `call`, its summary carrying the cue `kind`.
    fn write_call_end(
        &mut self,
        call: Id<ambre_core::id::Call>,
        user: Id<User>,
        now: Instant<Authored>,
        kind: ambre_bus::CueKind,
    ) -> Result<Option<Sent>, MurmureError> {
        let found = self.held_segments().into_iter().find_map(|segment| {
            let doc = self.doc(segment.document_id())?;
            call_message(doc, call).map(|message| (segment, message))
        });
        let (segment, message) = found.ok_or(MurmureError::NoCall(call))?;
        let at = MessageAt::Segment(segment);
        let (doc, session, map) = self.live_message(at, message)?;
        let ends = crate::logic::call::end_map(&map).ok_or(MurmureError::NoCall(call))?;
        if !crate::logic::call::write_end(&ends, user, now)? {
            return Ok(None);
        }
        let delta = session.export_json(doc)?;
        let mut sent = self.reacted_at(at, delta)?;
        sent.summary.call = Some(ambre_bus::CallCue {
            call,
            kind,
            at: now,
        });
        Ok(Some(sent))
    }

    /// The held segment whose call message names `call`, `None` when no held segment does.
    pub fn call_segment(&self, call: Id<ambre_core::id::Call>) -> Option<Id<Segment>> {
        self.held_segments().into_iter().find(|segment| {
            self.doc(segment.document_id())
                .is_some_and(|doc| call_message(doc, call).is_some())
        })
    }

    /// The calls a reader asks the relay about (`MURMURE-595`). Each is named by a call
    /// message of the held segments with no end written, once, in list order.
    pub fn live_calls(&self) -> Vec<Id<ambre_core::id::Call>> {
        let mut calls = Vec::new();
        for segment in self.held_segments() {
            let Some(doc) = self.doc(segment.document_id()) else {
                continue;
            };
            for message in read_messages(doc, self.channel_id) {
                if let Some(view) = message.call
                    && view.end == crate::message::CallEnd::Open
                    && !calls.contains(&view.call)
                {
                    calls.push(view.call);
                }
            }
        }
        calls
    }
}
