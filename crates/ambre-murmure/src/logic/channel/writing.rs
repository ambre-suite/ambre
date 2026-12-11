//! The writes of a member to the active segment: a send, a reaction, an
//! edit and a delete (`features/ambre-spec-murmure-messages.md`).

use super::amending;
use super::records::{
    content_of, identity_of, message_map, reaction_summary, summary_of, write_message,
};
use crate::logic::document::schema::{self, Fields, Mark, MessageKey, NoticeKind, Root};
use crate::logic::error::MurmureError;
use crate::logic::session::Session;
use crate::logic::{attachment, mention, reaction, style};
use crate::message::{
    Attachment, Deletion, MessageAt, MessageDraft, MessageView, MurmureEvent, Notice,
};
use crate::{ChannelState, Sent};
use ambre_bus::{ActivityKind, Authored, ContentHash, Emoji, Instant};
use ambre_core::Validated;
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Document, Id, Message, Segment, User};
use ambre_core::{DeltaBytes, Payload};
use loro::{Container, LoroDoc, LoroMap, LoroText, UpdateOptions, ValueOrContainer};

impl ChannelState {
    /// Append a message to the active segment (`MURMURE-080`).
    ///
    /// The identifier is minted here, by the sending peer (`MURMURE-002`). The
    /// send writes one new message map and nothing else (`MURMURE-083`).
    ///
    /// # Errors
    /// [`MurmureError::Crdt`] when Loro refuses a write or the export.
    /// [`MurmureError::NoSession`] before the PeerID of the active segment
    /// landed.
    pub fn send(
        &mut self,
        draft: &MessageDraft,
        author: Id<User>,
        now: Instant<Authored>,
    ) -> Result<Sent, MurmureError> {
        self.send_attached(draft, &[], author, now)
    }

    /// [`ChannelState::send`], the message carrying `attachments` by their
    /// addresses alone (`MURMURE-017`). Each was uploaded before
    /// (`MURMURE-132`), so no byte of a file enters the segment
    /// (`MURMURE-134`).
    ///
    /// # Errors
    /// Every refusal of [`ChannelState::send`], and
    /// [`MurmureError::BadAttachment`] for an attachment with a blank name.
    pub fn send_attached(
        &mut self,
        draft: &MessageDraft,
        attachments: &[Attachment],
        author: Id<User>,
        now: Instant<Authored>,
    ) -> Result<Sent, MurmureError> {
        // Checked before the first write, so a refused draft leaves no
        // message half written in the segment.
        if !mention::fits(&draft.mentions, &draft.text) {
            return Err(MurmureError::BadMention);
        }
        if !style::fits(&draft.styles, &draft.text) {
            return Err(MurmureError::BadStyle);
        }
        if !attachment::fits(attachments) {
            return Err(MurmureError::BadAttachment);
        }
        self.send_from(draft, attachments, author, now, None)
    }

    /// [`ChannelState::send_attached`] with the draft checked. A copy of a
    /// reply names the thread it came from (`MURMURE-109`), and takes the
    /// identifier its reply derives (`MURMURE-538`).
    pub(super) fn send_from(
        &mut self,
        draft: &MessageDraft,
        attachments: &[Attachment],
        author: Id<User>,
        now: Instant<Authored>,
        copy: Option<(Id<Document>, Id<Message>)>,
    ) -> Result<Sent, MurmureError> {
        let channel = self.channel_id;
        let segment = self.active_id();
        let (doc, session) = self.active.session()?;
        let (id, mentions, styles) =
            write_message(doc, draft, attachments, author, now, channel, copy)?;
        let delta = session.export_json(doc)?;
        Ok(Sent {
            segment,
            document: segment.document_id(),
            delta,
            summary: summary_of(&mentions),
            event: MurmureEvent::Messages {
                segment,
                messages: vec![MessageView {
                    id,
                    author,
                    ts: now,
                    text: draft.text.clone(),
                    mentions,
                    styles,
                    attachments: attachments.to_vec(),
                    reactions: Vec::new(),
                    notice: None,
                    edited: crate::message::Revision::Original,
                    deleted: crate::message::Deletion::Live,
                    thread: None,
                    also_in_thread: copy.map(|(thread, _)| thread),
                    call: None,
                }],
            },
        })
    }

    /// Announce in the active segment that `member` joins the channel
    /// (`MURMURE-057`).
    ///
    /// The notice is a message with an empty body, written by `author`, the
    /// member who invites. It names the member who joins.
    ///
    /// # Errors
    /// [`MurmureError::Crdt`] when Loro refuses a write or the export.
    /// [`MurmureError::NoSession`] before the PeerID of the active segment
    /// landed.
    pub fn announce(
        &mut self,
        member: Id<User>,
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
        message.insert(MessageKey::Notice, NoticeKind::MemberAdded.as_str())?;
        message.insert(MessageKey::Member, member.to_string())?;
        let delta = session.export_json(doc)?;
        Ok(Sent {
            segment,
            document: segment.document_id(),
            delta,
            summary: summary_of(&[]),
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
                    notice: Some(Notice::MemberAdded { member }),
                    edited: crate::message::Revision::Original,
                    deleted: crate::message::Deletion::Live,
                    thread: None,
                    also_in_thread: None,
                    call: None,
                }],
            },
        })
    }

    /// Add the reaction of `user` with `emoji` to `message` (`MURMURE-092`).
    ///
    /// One entry, under the member's own key, and nothing else: the message
    /// stays as it was (`MURMURE-095`). `None` when that reaction is already
    /// there, so nothing travels.
    ///
    /// # Errors
    /// [`MurmureError::NotEmoji`] for a value that is not one emoji, and
    /// every refusal of [`ChannelState::reactions_of`].
    pub fn react(
        &mut self,
        at: impl Into<MessageAt>,
        message: Id<Message>,
        emoji: &Emoji,
        user: Id<User>,
        now: Instant<Authored>,
    ) -> Result<Option<Sent>, MurmureError> {
        let at = at.into();
        if !reaction::is_emoji(emoji) {
            return Err(MurmureError::NotEmoji);
        }
        let key = reaction::ReactionKey::of(user, emoji);
        let (doc, session, map) = self.reactions_of(at, message)?;
        if map.get(key.as_str()).is_some() {
            return Ok(None);
        }
        map.insert(key.as_str(), schema::ts_value(now))?;
        let delta = session.export_json(doc)?;
        self.reacted_at(at, delta).map(Some)
    }

    /// Remove the reaction of `user` with `emoji` from `message`: their own
    /// entry alone (`MURMURE-096`, `MURMURE-097`). `None` when there is none.
    ///
    /// # Errors
    /// Every refusal of [`ChannelState::reactions_of`].
    pub fn unreact(
        &mut self,
        at: impl Into<MessageAt>,
        message: Id<Message>,
        emoji: &Emoji,
        user: Id<User>,
    ) -> Result<Option<Sent>, MurmureError> {
        let at = at.into();
        let key = reaction::ReactionKey::of(user, emoji);
        let (doc, session, map) = self.reactions_of(at, message)?;
        if map.get(key.as_str()).is_none() {
            return Ok(None);
        }
        map.delete(key.as_str())?;
        let delta = session.export_json(doc)?;
        self.reacted_at(at, delta).map(Some)
    }

    /// The `reactions` map of `message` at `at`, with the session it is
    /// written under.
    ///
    /// # Errors
    /// Every refusal of [`ChannelState::live_message`].
    fn reactions_of(
        &mut self,
        at: MessageAt,
        message: Id<Message>,
    ) -> Result<(&LoroDoc, &mut Session, LoroMap), MurmureError> {
        let (doc, session, map) = self.live_message(at, message)?;
        let reactions = match map.get(MessageKey::Reactions) {
            Some(ValueOrContainer::Container(Container::Map(reactions))) => reactions,
            _ => return Err(MurmureError::NoMessage(message)),
        };
        Ok((doc, session, reactions))
    }

    /// The map of `message` in the live segment or the held thread `at`,
    /// with the session it is written under.
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] for a segment the channel does not hold, and
    /// [`MurmureError::Final`] for a final one. [`MurmureError::NoThread`]
    /// for a thread it does not hold. [`MurmureError::NoSession`] before its
    /// PeerID landed, and [`MurmureError::NoMessage`] for a message it does
    /// not hold.
    pub(super) fn live_message(
        &mut self,
        at: MessageAt,
        message: Id<Message>,
    ) -> Result<(&LoroDoc, &mut Session, Fields<MessageKey>), MurmureError> {
        let held = match at {
            MessageAt::Segment(segment) => {
                let document_id = segment.document_id();
                if !self.holds(document_id) {
                    return Err(MurmureError::NotHeld(document_id));
                }
                self.held_mut(document_id)
                    .ok_or(MurmureError::Final(document_id))?
            }
            MessageAt::Thread(root) => {
                &mut self
                    .threads
                    .get_mut(&root)
                    .ok_or(MurmureError::NoThread(root))?
                    .held
            }
        };
        let (doc, session) = held.session()?;
        let map = message_map(doc, message).ok_or(MurmureError::NoMessage(message))?;
        Ok((doc, session, map))
    }

    /// The map of `message`, as [`ChannelState::live_message`], when `user`
    /// wrote it and has not deleted it.
    ///
    /// # Errors
    /// Every refusal of [`ChannelState::live_message`], then
    /// [`MurmureError::NotAuthor`] for a message of another user and
    /// [`MurmureError::Deleted`] for a deleted one.
    fn own_message(
        &mut self,
        at: MessageAt,
        message: Id<Message>,
        user: Id<User>,
    ) -> Result<(&LoroDoc, &mut Session, Fields<MessageKey>), MurmureError> {
        let (doc, session, map) = self.live_message(at, message)?;
        // The check refuses a foreign change at every receiver, so a local
        // one is refused before it is written (`MURMURE-085`).
        if identity_of(&map).map(|(_, author)| author) != Some(user) {
            return Err(MurmureError::NotAuthor(message));
        }
        if schema::flag(&map, MessageKey::Deleted) {
            return Err(MurmureError::Deleted(message));
        }
        Ok((doc, session, map))
    }

    /// Replace the body of `message` with `draft`, and mark it edited
    /// (`MURMURE-084`).
    ///
    /// The body takes the difference alone, so a concurrent edit from
    /// another session of the author merges char by char. The identity, the
    /// author and the reactions stay as they were (`MURMURE-086`). `None`
    /// when the draft is the body already, so nothing travels.
    ///
    /// A message of a locked segment takes its edit as an amendment
    /// (`MURMURE-073`). A reply takes it in its thread (`MURMURE-485`).
    ///
    /// # Errors
    /// [`MurmureError::BadMention`] for a mention past the draft, and every
    /// refusal of [`ChannelState::own_message`]. A locked segment refuses as
    /// [`ChannelState::amend`] does.
    pub fn edit(
        &mut self,
        at: impl Into<MessageAt>,
        message: Id<Message>,
        draft: &MessageDraft,
        user: Id<User>,
    ) -> Result<Option<Sent>, MurmureError> {
        let at = at.into();
        if !mention::fits(&draft.mentions, &draft.text) {
            return Err(MurmureError::BadMention);
        }
        if !style::fits(&draft.styles, &draft.text) {
            return Err(MurmureError::BadStyle);
        }
        if let MessageAt::Segment(segment) = at
            && self.amendable(segment)
        {
            return self.amend(segment, message, user, amending::Change::Edit(draft));
        }
        let channel = self.channel_id;
        let (doc, session, map) = self.own_message(at, message, user)?;
        let content = content_of(&map).ok_or(MurmureError::NoMessage(message))?;
        if content.to_string() == draft.text
            && mention::read(&content, channel) == draft.mentions
            && style::read(&content) == style::normalized(&draft.styles)
        {
            return Ok(None);
        }
        // The marks are written again from the draft. A mention or a style
        // the edit took out leaves no mark on the text that stays.
        let len = content.len_unicode();
        if len > 0 {
            content.unmark(0..len, Mark::Mention.as_str())?;
        }
        style::clear(&content)?;
        content
            .update(&draft.text, UpdateOptions::default())
            .map_err(|error| MurmureError::Crdt(error.to_string()))?;
        mention::write(doc, &content, &draft.mentions, channel)?;
        style::write(doc, &content, &draft.styles)?;
        map.insert(MessageKey::Edited, true)?;
        let delta = session.export_json(doc)?;
        self.changed_at(at, delta).map(Some)
    }

    /// Delete `message`: mark it deleted and empty its body (`MURMURE-087`).
    ///
    /// The text goes, so no member reads it again. The `thread` field and
    /// the reactions stay, and the replies with them (`MURMURE-090`).
    ///
    /// A message of a locked segment takes its delete as an amendment, with
    /// `by: author` (`MURMURE-088`). A reply takes it in its thread
    /// (`MURMURE-485`).
    ///
    /// # Errors
    /// Every refusal of [`ChannelState::own_message`]. A deleted message is
    /// [`MurmureError::Deleted`], so a second delete writes nothing. A locked
    /// segment refuses as [`ChannelState::amend`] does.
    pub fn delete(
        &mut self,
        at: impl Into<MessageAt>,
        message: Id<Message>,
        user: Id<User>,
    ) -> Result<Sent, MurmureError> {
        let at = at.into();
        if let MessageAt::Segment(segment) = at
            && self.amendable(segment)
        {
            return self
                .amend(segment, message, user, amending::Change::Delete)?
                .ok_or(MurmureError::Deleted(message));
        }
        let (doc, session, map) = self.own_message(at, message, user)?;
        let content = content_of(&map).ok_or(MurmureError::NoMessage(message))?;
        let len = content.len_unicode();
        if len > 0 {
            content.delete(0, len)?;
        }
        // The files go with the text: the caller erases them from storage
        // (`MURMURE-240`), and no reference outlives them.
        if map.get(MessageKey::Attachments).is_some() {
            map.delete(MessageKey::Attachments)?;
        }
        map.insert(MessageKey::Deleted, true)?;
        let delta = session.export_json(doc)?;
        self.changed_at(at, delta)
    }

    /// The files a delete of `message` at `at` should erase (`MURMURE-240`).
    /// A reply names its files as a message does (`MURMURE-859`). Each file it
    /// carries is named once, less any another live message of `author` in a
    /// held segment or a held thread still carries. One file attached twice,
    /// or a reply and its copy, then stays until its last message goes.
    ///
    /// Read before the delete, which empties the list. A file another member
    /// uploaded too keeps their claim on the relay (`MURMURE-242`).
    pub fn erasable(
        &self,
        at: impl Into<MessageAt>,
        message: Id<Message>,
        author: Id<User>,
    ) -> Vec<Validated<ContentHash>> {
        let held = match at.into() {
            MessageAt::Segment(segment) => self.messages(segment).ok(),
            MessageAt::Thread(root) => self.replies_of(root),
        };
        let Some(target) = held.and_then(|messages| {
            messages.into_iter().find(|view| {
                view.id == message && view.author == author && view.deleted == Deletion::Live
            })
        }) else {
            return Vec::new();
        };
        let others: Vec<MessageView> = self
            .held_segments()
            .into_iter()
            .filter_map(|id| self.messages(id).ok())
            .flatten()
            .chain(self.held_replies())
            .filter(|view| {
                view.author == author && view.deleted == Deletion::Live && view.id != message
            })
            .collect();
        let mut erasable: Vec<Validated<ContentHash>> = Vec::new();
        for attachment in target.attachments {
            let elsewhere = others.iter().any(|view| {
                view.attachments
                    .iter()
                    .any(|other| other.media_ref == attachment.media_ref)
            });
            if !elsewhere && !erasable.contains(&attachment.media_ref) {
                erasable.push(attachment.media_ref);
            }
        }
        erasable
    }

    /// What an edit or a delete at `at` produced, as
    /// [`ChannelState::changed`] or its thread twin.
    ///
    /// # Errors
    /// [`MurmureError::NoThread`] for a thread the channel does not hold.
    fn changed_at(&self, at: MessageAt, delta: Payload<DeltaBytes>) -> Result<Sent, MurmureError> {
        let mut sent = self.reacted_at(at, delta)?;
        sent.summary.kind = ActivityKind::Edit;
        Ok(sent)
    }

    /// What a reaction at `at` produced, as [`ChannelState::reacted`] for a
    /// segment. A thread answers with its replies for the view.
    ///
    /// # Errors
    /// [`MurmureError::NoThread`] for a thread the channel does not hold.
    pub(super) fn reacted_at(
        &self,
        at: MessageAt,
        delta: Payload<DeltaBytes>,
    ) -> Result<Sent, MurmureError> {
        match at {
            MessageAt::Segment(segment) => Ok(self.reacted(segment, delta)),
            MessageAt::Thread(root) => self.thread_reacted(root, delta),
        }
    }

    /// What an edit or a delete produced: the delta, its summary of kind
    /// edit, and the segment's messages for the view. An edit names no one,
    /// so its summary lists no mention.
    pub(super) fn changed(&self, segment: Id<Segment>, delta: Payload<DeltaBytes>) -> Sent {
        let mut sent = self.reacted(segment, delta);
        sent.summary.kind = ActivityKind::Edit;
        sent
    }

    /// What a reaction delta produced: the delta, its summary of kind
    /// reaction (`MURMURE-093`), and the segment's messages for the view.
    fn reacted(&self, segment: Id<Segment>, delta: Payload<DeltaBytes>) -> Sent {
        let messages = self.read_segment(segment).unwrap_or_default();
        Sent {
            segment,
            document: segment.document_id(),
            delta,
            summary: reaction_summary(),
            event: MurmureEvent::Messages { segment, messages },
        }
    }
}
