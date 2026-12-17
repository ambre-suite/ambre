//! A reply to a root: its write, the proof of its root, its receipt and its
//! copy in the channel (`features/ambre-spec-murmure-threads.md section 3`).

use super::threading::{Replied, RootProof, named_receipts};
use super::{ChannelState, Sent, amending, message_map, summary_of};
use crate::logic::document::schema::{self, MessageKey, Root};
use crate::logic::error::MurmureError;
use crate::logic::{mention, style};
use crate::message::{Attachment, MessageDraft, MurmureEvent, ReplyEcho};
use ambre_bus::{Authored, Instant};
use ambre_core::id::{Document, Id, Message, Segment, User};
use loro::LoroDoc;

impl ChannelState {
    /// Reply to `root` with `draft` (`MURMURE-105`). A reply also sent to
    /// the channel writes a copy in the active segment that names its
    /// thread (`MURMURE-109`).
    ///
    /// # Errors
    /// Every refusal of [`ChannelState::reply_attached`].
    pub fn reply(
        &mut self,
        root: Id<Message>,
        draft: &MessageDraft,
        author: Id<User>,
        now: Instant<Authored>,
        echo: ReplyEcho,
    ) -> Result<Replied, MurmureError> {
        self.reply_attached(root, draft, &[], author, now, echo)
    }

    /// [`ChannelState::reply`], the reply carrying `attachments` by their
    /// addresses alone, as a message does (`MURMURE-857`, `MURMURE-134`).
    /// A copy to the channel carries the same files (`MURMURE-858`).
    ///
    /// # Errors
    /// [`MurmureError::BadMention`] for a mention past the draft, and
    /// [`MurmureError::BadStyle`] for a style it refuses.
    /// [`MurmureError::BadAttachment`] for a file with a blank name, and
    /// [`MurmureError::NoThread`] before the channel holds the thread.
    /// [`MurmureError::NoSession`] before the PeerID of the thread, or of
    /// the active segment for a copy, landed. [`MurmureError::Crdt`] when
    /// Loro refuses a write or the export.
    pub fn reply_attached(
        &mut self,
        root: Id<Message>,
        draft: &MessageDraft,
        attachments: &[Attachment],
        author: Id<User>,
        now: Instant<Authored>,
        echo: ReplyEcho,
    ) -> Result<Replied, MurmureError> {
        if !mention::fits(&draft.mentions, &draft.text) {
            return Err(MurmureError::BadMention);
        }
        if !style::fits(&draft.styles, &draft.text) {
            return Err(MurmureError::BadStyle);
        }
        if !crate::logic::attachment::fits(attachments) {
            return Err(MurmureError::BadAttachment);
        }
        // Checked before the first write, so a reply never lands without
        // the copy it was sent with.
        if (echo == ReplyEcho::AlsoInChannel) && self.active.session.is_none() {
            return Err(MurmureError::NoSession(self.active.id));
        }
        let channel = self.channel_id;
        let thread = self
            .threads
            .get_mut(&root)
            .ok_or(MurmureError::NoThread(root))?;
        let segment = thread.segment;
        let document = thread.held.id;
        let (doc, session) = thread.held.session()?;
        let (id, mentions, _) = super::write_message(
            (doc, document),
            draft,
            attachments,
            author,
            now,
            channel,
            None,
        )?;
        let delta = session.export_json(doc)?;
        let event = self
            .thread_view(document)
            .ok_or(MurmureError::NoThread(root))?;
        let reply = Sent {
            segment,
            document,
            delta,
            summary: summary_of(&mentions),
            event,
        };
        let copy = if echo == ReplyEcho::AlsoInChannel {
            Some(self.send_from(draft, attachments, author, now, Some((document, id)))?)
        } else {
            None
        };
        let messages = self.read_segment(segment).unwrap_or_default();
        let proof = self.root_proof(segment, root, document);
        Ok(Replied {
            reply,
            copy,
            head: MurmureEvent::Messages { segment, messages },
            proof,
        })
    }

    /// The receipts `root`, a message of `segment`, holds for `thread`, or
    /// `None` while neither the root nor the amendments name that thread
    /// (`MURMURE-741`).
    pub(crate) fn root_proof(
        &self,
        segment: Id<Segment>,
        root: Id<Message>,
        thread: Id<Document>,
    ) -> Option<RootProof> {
        let doc = self.doc(segment.document_id())?;
        let wanted = thread.to_string();
        let in_root = message_map(doc, root)
            .and_then(|map| schema::string(&map, MessageKey::Thread))
            .is_some_and(|named| named == wanted);
        let amendments = self.amendments.get(&segment).map(|held| &held.doc);
        let recorded = amendments.is_some_and(|doc| {
            schema::string_value(
                crate::logic::document::schema::root_map(doc, Root::Threads).get(&root.to_string()),
            )
            .is_some_and(|named| named == wanted)
        });
        if !in_root && !recorded {
            return None;
        }
        let receipts = named_receipts(doc)
            .into_iter()
            .chain(
                amendments
                    .map(amending::recorded_receipts)
                    .unwrap_or_default(),
            )
            .filter(|receipt| receipt.thread == thread)
            .collect();
        Some(RootProof {
            segment,
            root,
            thread,
            receipts,
        })
    }

    /// Write the relay's fresh `receipt` of `thread` under the key of `by`
    /// (`MURMURE-741`). It goes into the `thread_receipts` root of `segment`,
    /// or of its amendments once it is locked. `None` while `root` names no
    /// such thread, when the root holds that receipt already, or when a
    /// locked segment has no amendments yet.
    ///
    /// # Errors
    /// [`MurmureError::NoSession`] before the PeerID of the document landed,
    /// and [`MurmureError::Crdt`] when Loro refuses a write or the export.
    pub fn write_fresh_receipt(
        &mut self,
        at: (Id<Segment>, Id<Message>),
        thread: Id<Document>,
        receipt: ambre_core::FixedBytes<ambre_core::Signature>,
        by: Id<User>,
    ) -> Result<Option<Sent>, MurmureError> {
        let (segment, root) = at;
        let held = self
            .root_proof(segment, root, thread)
            .is_some_and(|proof| proof.receipts.iter().all(|r| r.signature != receipt));
        if !held {
            return Ok(None);
        }
        let key = schema::FreshKey { thread, by }.spell();
        let hex = receipt.to_hex();
        let write = |doc: &LoroDoc| -> Result<bool, MurmureError> {
            let fresh = crate::logic::document::schema::root_map(doc, Root::ThreadReceipts);
            if schema::string_value(fresh.get(&key)).as_deref() == Some(hex.as_str()) {
                return Ok(false);
            }
            fresh.insert(&key, hex.clone())?;
            Ok(true)
        };
        if self.amendable(segment) {
            let Some(amendments) = self.amendments.get_mut(&segment) else {
                return Ok(None);
            };
            let document = amendments.id;
            let (doc, session) = amendments.session()?;
            if !write(doc)? {
                return Ok(None);
            }
            let delta = session.export_json(doc)?;
            let mut sent = self.changed(segment, delta);
            sent.document = document;
            return Ok(Some(sent));
        }
        let Some(held) = self.held_mut(segment.document_id()) else {
            return Ok(None);
        };
        let (doc, session) = held.session()?;
        if !write(doc)? {
            return Ok(None);
        }
        let delta = session.export_json(doc)?;
        Ok(Some(self.changed(segment, delta)))
    }

    /// The copy in the channel of `reply`, a reply to `root`, with the held
    /// segment it lies in (`MURMURE-538`). `None` for a reply sent to its
    /// thread alone, or a thread the channel does not hold.
    ///
    /// The copy is written after its root. The held segments run from the
    /// active one back, so a held root leaves its copy held too. The copy
    /// names its reply, and its author is the reply's. A copy another member
    /// writes in the name of a reply is no copy of it.
    pub fn copy_of(
        &self,
        root: Id<Message>,
        reply: Id<Message>,
    ) -> Option<(Id<Segment>, Id<Message>)> {
        let held = self.threads.get(&root)?;
        let thread = held.held.id.to_string();
        let author = schema::string(&message_map(&held.held.doc, reply)?, MessageKey::Author)?;
        let wanted = reply.to_string();
        self.held_segments().into_iter().find_map(|segment| {
            let list = schema::root_list(self.doc(segment.document_id())?, Root::Messages);
            (0..list.len()).find_map(|index| {
                let map = list.get(index).and_then(schema::fields_of::<MessageKey>)?;
                let copies = schema::string(&map, MessageKey::CopyOf).as_deref()
                    == Some(wanted.as_str())
                    && schema::string(&map, MessageKey::AlsoInThread).as_deref()
                        == Some(thread.as_str())
                    && schema::string(&map, MessageKey::Author).as_deref() == Some(author.as_str());
                let id = Id::<Message>::parse_str(&schema::string(&map, MessageKey::Id)?).ok()?;
                copies.then_some((segment, id))
            })
        })
    }
}
