//! The threads of a channel (`features/ambre-spec-murmure-threads.md section 3`).
//!
//! The replies to one message live in one thread document (`MURMURE-105`).
//! A client creates it on the first reply, and the relay links one per root
//! (`SRV-213`, `SRV-214`). The root then names it in its `thread` field
//! (`MURMURE-107`), the one field of it another member may write
//! (`MURMURE-255`).

use crate::message::{Deletion, MessageView, MurmureEvent, ThreadHead};
use ambre_bus::{Authored, Instant};
use ambre_core::id::{Channel, Document, Id, Message, Segment};
use ambre_core::{DeltaBytes, Payload, PeerEntryBytes};
use loro::LoroDoc;

use super::{
    ChannelState, Created, Held, Sent, amending, message_map, reaction_summary, read_messages,
};
use crate::logic::delta::{self, Arrival, Rules};
use crate::logic::document::schema::{self, DocumentKind, HeaderKey, MessageKey, Root};
use crate::logic::error::MurmureError;
use crate::logic::session::Session;
use ambre_core::Flag as _;

/// A thread document the channel holds, with the segment of its root.
#[derive(Debug)]
pub(super) struct Thread {
    /// The segment its root lies in, as its header names it.
    pub(super) segment: Id<Segment>,
    pub(super) held: Held,
}

/// A thread document whose bytes are still arriving.
#[derive(Debug)]
pub(super) struct Pending {
    /// The segment of its root and that root, as a held segment names them.
    /// `None` for a probe: a seek reads its header, and nothing holds it.
    pub(super) named: Option<(Id<Segment>, Id<Message>)>,
    /// Its payloads, in the order they came.
    pub(super) arrivals: Vec<Arrival>,
    /// The identity issued for it, adopted once it is admitted.
    session: Option<(ambre_core::PeerId, Payload<PeerEntryBytes>)>,
}

impl Pending {
    fn of(segment: Id<Segment>, root: Id<Message>) -> Self {
        Self {
            named: Some((segment, root)),
            arrivals: Vec::new(),
            session: None,
        }
    }

    pub(super) fn probe() -> Self {
        Self {
            named: None,
            arrivals: Vec::new(),
            session: None,
        }
    }
}

/// A message to reach that no held segment holds: the root of a copy, or the
/// message a link names. The channel loads its older segments, one at a time,
/// down to the one that holds it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Seek {
    /// What the seek looks for.
    pub(super) sought: Sought,
    /// The segment to load down to. A thread's is the one its header names,
    /// once its probe is read.
    pub(super) target: Option<Id<Segment>>,
    /// The older segment the seek last asked for.
    pub(super) asked: Option<Id<Segment>>,
    /// Whether its probe failed, or named no listed segment.
    pub(super) trail: Trail,
}

/// What a seek looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sought {
    /// The root of this thread, which a copy names.
    Root(Id<Document>),
    /// The message a link names.
    Message(Id<Segment>, Id<Message>),
    /// The start of the history, in place of a message older than it
    /// (`MURMURE-414`).
    Start(Id<Segment>, Id<Message>),
}

ambre_core::define_flag! {
    /// Whether a seek for the root of a copy can still find it.
    pub(super) enum Trail {
        /// The seek goes on, a segment at a time.
        Open,
        /// Its probe failed, or named no listed segment: the next step says
        /// the root is lost.
        Lost,
    }
}

/// Where a seek for the root of a copy stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeekStep {
    /// A held segment holds the root, and names the thread.
    Found {
        thread: Id<Document>,
        segment: Id<Segment>,
        root: Id<Message>,
    },
    /// Open this older segment, then step again.
    Load(Id<Segment>),
    /// A probe or a segment is on its way.
    Wait,
    /// The root of `thread` cannot be reached: its probe failed, or no
    /// segment down to the one the header names holds it. The seek ends,
    /// and nothing opens.
    Lost { thread: Id<Document> },
    /// A held segment holds the message a link names.
    Reached {
        segment: Id<Segment>,
        message: Id<Message>,
    },
    /// The message a link names cannot be reached. `start` is the first
    /// message of the history when the message is older than it, `None` when
    /// the channel could not load it.
    Missed {
        segment: Id<Segment>,
        message: Id<Message>,
        start: Option<(Id<Segment>, Id<Message>)>,
    },
}

/// The document a reply writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadTarget {
    /// The thread document the channel holds or is loading for the root.
    Write(Id<Document>),
    /// The thread document the root names, now asked for: the reply waits
    /// until it is held.
    Open(Id<Document>),
    /// A new thread document, held here with no session. The Sync worker
    /// creates it on the relay and links it to the root (`SRV-213`).
    Create(Id<Document>),
}

/// What a link of a thread document produced.
#[derive(Debug)]
pub struct ThreadLinked {
    /// The delta that names the document in the root's `thread` field,
    /// `None` when the field named it already (`MURMURE-107`).
    pub root: Option<Sent>,
    /// Whether the document is to open: this client's own, for its session,
    /// or another member's, for its bytes.
    pub open: super::LinkedOpening,
    /// This client's own document, which lost the race to another member's
    /// (`SRV-214`). What waited on it waits on the winner.
    pub replaced: Option<Id<Document>>,
}

/// What a reply produced.
#[derive(Debug)]
pub struct Replied {
    /// The reply, written in the thread document.
    pub reply: Sent,
    /// Its copy in the active segment, when it was also sent to the channel
    /// (`MURMURE-109`).
    pub copy: Option<Sent>,
    /// The root's segment, whose thread head moved (`MURMURE-106`).
    pub head: MurmureEvent,
    /// The receipts the root holds for its thread, once the root names it.
    /// The Sync worker asks the relay for a fresh one when none of them
    /// counts (`MURMURE-741`).
    pub proof: Option<RootProof>,
}

/// The link receipts a root holds for the thread it names (`MURMURE-741`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootProof {
    pub segment: Id<Segment>,
    pub root: Id<Message>,
    pub thread: Id<Document>,
    /// Its first receipt, and each fresh one of the segment and of its
    /// amendments, in no order.
    pub receipts: Vec<ambre_bus::LinkReceipt>,
}

impl ChannelState {
    /// The root and the held thread document of that identifier.
    fn thread_of(&self, document_id: Id<Document>) -> Option<(Id<Message>, &Thread)> {
        self.threads
            .iter()
            .find(|(_, thread)| thread.held.id == document_id)
            .map(|(root, thread)| (*root, thread))
    }

    /// The thread documents the channel holds.
    pub fn held_threads(&self) -> Vec<Id<Document>> {
        self.threads.values().map(|thread| thread.held.id).collect()
    }

    /// Whether `document_id` is a thread document, held or arriving.
    pub(super) fn is_thread(&self, document_id: Id<Document>) -> bool {
        self.threads_pending.contains_key(&document_id) || self.thread_of(document_id).is_some()
    }

    /// The thread document the channel holds for `root`.
    pub fn thread_id(&self, root: Id<Message>) -> Option<Id<Document>> {
        self.threads.get(&root).map(|thread| thread.held.id)
    }

    /// The held segment that holds `root`: the one its thread is linked to.
    pub fn root_segment(&self, root: Id<Message>) -> Option<Id<Segment>> {
        self.root_slot(root).map(|(segment, _)| segment)
    }

    /// The held segment that holds `root`, with the thread it names: its
    /// `thread` field, else the one its amendments record (`MURMURE-484`).
    fn root_slot(&self, root: Id<Message>) -> Option<(Id<Segment>, Option<Id<Document>>)> {
        self.held_segments().into_iter().find_map(|segment| {
            let map = message_map(self.doc(segment.document_id())?, root)?;
            let named = schema::string(&map, MessageKey::Thread)
                .and_then(|s| Id::<Document>::parse_str(&s).ok())
                .or_else(|| {
                    let amendments = self.amendments.get(&segment)?;
                    amending::recorded_thread(&amendments.doc, root)
                });
            Some((segment, named))
        })
    }

    /// Where a reply to `root` writes (`MURMURE-105`).
    ///
    /// The thread the root names, held, loading or now asked for. Else this
    /// client's own thread, not linked yet. Else a new one created at `now`.
    ///
    /// # Errors
    /// [`MurmureError::NoMessage`] when no held segment holds the root.
    /// [`MurmureError::NoAmendments`] for a first reply to a root of a locked
    /// segment whose amendments the channel does not hold: they record the
    /// thread (`MURMURE-484`). [`MurmureError::Crdt`] when Loro refuses the
    /// header of a new document.
    pub fn reply_target(
        &mut self,
        root: Id<Message>,
        now: Instant<Authored>,
    ) -> Result<ThreadTarget, MurmureError> {
        let (segment, named) = self.root_slot(root).ok_or(MurmureError::NoMessage(root))?;
        if let Some(id) = named {
            if self.thread_id(root) == Some(id) || !self.ask_thread(id, segment, root) {
                return Ok(ThreadTarget::Write(id));
            }
            return Ok(ThreadTarget::Open(id));
        }
        if let Some(id) = self.thread_id(root) {
            return Ok(ThreadTarget::Write(id));
        }
        if self.amendable(segment) && !self.amendments.contains_key(&segment) {
            return Err(MurmureError::NoAmendments(segment));
        }
        let id = Id::<Document>::mint();
        let created = Created::Thread { segment, root, now };
        let doc = LoroDoc::new();
        created.write(&doc, self.channel_id)?;
        let held = Held {
            created: Some(created),
            ..Held::served(id, doc)
        };
        self.threads.insert(root, Thread { segment, held });
        Ok(ThreadTarget::Create(id))
    }

    /// The relay linked `thread` to `root` of `segment` (`SRV-213`). The
    /// root names it, so every member finds it (`MURMURE-107`).
    ///
    /// When it is not this client's own, the race went to another member
    /// (`SRV-214`). This client drops its own, and fetches the winner. Both
    /// write the same value, so the field converges (`MURMURE-108`).
    ///
    /// # Errors
    /// [`MurmureError::NoSession`] before the PeerID of the segment landed,
    /// and [`MurmureError::Crdt`] when Loro refuses a write or the export.
    pub fn thread_linked(
        &mut self,
        segment: Id<Segment>,
        root: Id<Message>,
        thread: Id<Document>,
        receipt: Option<ambre_core::FixedBytes<ambre_core::Signature>>,
    ) -> Result<ThreadLinked, MurmureError> {
        let replaced = self.thread_id(root).filter(|own| *own != thread);
        if replaced.is_some() {
            self.threads.remove(&root);
            self.threads_scanned.clear();
        }
        let own = self.threads.contains_key(&root);
        let open = own || self.ask_thread(thread, segment, root);
        let root = self.name_thread(segment, root, thread, receipt)?;
        Ok(ThreadLinked {
            root,
            open: super::LinkedOpening::from_bool(open),
            replaced,
        })
    }

    /// The link of this client's own `thread` for `root` failed. It is
    /// dropped, so the next reply creates one again. Returns `false` when
    /// the channel holds no such document.
    pub fn thread_failed(&mut self, root: Id<Message>, thread: Id<Document>) -> bool {
        let own = self
            .threads
            .get(&root)
            .is_some_and(|held| held.held.id == thread && held.held.session.is_none());
        if own {
            self.threads.remove(&root);
            self.threads_scanned.clear();
        }
        own
    }

    /// Write `thread` into the `thread` field of `root`, and nothing else of
    /// it but the relay's `receipt`, in the same delta (`MURMURE-110`,
    /// `MURMURE-732`). `None` when the field is set already. A locked segment
    /// takes no delta, so its amendments record it instead.
    fn name_thread(
        &mut self,
        segment: Id<Segment>,
        root: Id<Message>,
        thread: Id<Document>,
        receipt: Option<ambre_core::FixedBytes<ambre_core::Signature>>,
    ) -> Result<Option<Sent>, MurmureError> {
        if self.amendable(segment) {
            return self.record_thread(segment, root, thread, receipt);
        }
        let Some(held) = self.held_mut(segment.document_id()) else {
            return Ok(None);
        };
        let (doc, session) = held.session()?;
        let Some(map) = message_map(doc, root) else {
            return Ok(None);
        };
        if schema::string(&map, MessageKey::Thread).is_some() {
            return Ok(None);
        }
        map.insert(MessageKey::Thread, thread.to_string())?;
        if let Some(receipt) = receipt {
            map.insert(MessageKey::Receipt, receipt.to_hex())?;
        }
        let delta = session.export_json(doc)?;
        Ok(Some(self.changed(segment, delta)))
    }

    /// Record `thread` for `root` in the amendments of the locked `segment`
    /// (`MURMURE-484`). `None` when the root names a thread already. `None`
    /// too when the channel holds no amendments for it: the member who
    /// replied first holds them and records it.
    fn record_thread(
        &mut self,
        segment: Id<Segment>,
        root: Id<Message>,
        thread: Id<Document>,
        receipt: Option<ambre_core::FixedBytes<ambre_core::Signature>>,
    ) -> Result<Option<Sent>, MurmureError> {
        let held = self
            .doc(segment.document_id())
            .and_then(|doc| message_map(doc, root));
        if held.is_none_or(|map| schema::string(&map, MessageKey::Thread).is_some()) {
            return Ok(None);
        }
        let Some(amendments) = self.amendments.get_mut(&segment) else {
            return Ok(None);
        };
        let document = amendments.id;
        let (doc, session) = amendments.session()?;
        let threads = crate::logic::document::schema::root_map(doc, Root::Threads);
        let key = root.to_string();
        if schema::string_value(threads.get(&key)).is_some() {
            return Ok(None);
        }
        threads.insert(&key, thread.to_string())?;
        if let Some(receipt) = receipt {
            crate::logic::document::schema::root_map(doc, Root::Receipts)
                .insert(&key, receipt.to_hex())?;
        }
        let delta = session.export_json(doc)?;
        let mut sent = self.changed(segment, delta);
        sent.document = document;
        Ok(Some(sent))
    }

    /// The thread documents a held segment's roots name, and that the
    /// channel neither holds nor loads. Each is asked for now: open it, and
    /// [`ChannelState::older_ready`] admits it.
    pub fn threads_to_open(&mut self) -> Vec<Id<Document>> {
        let mut asked = Vec::new();
        for segment in self.held_segments() {
            let Some(doc) = self.doc(segment.document_id()) else {
                continue;
            };
            let scanned = Scanned {
                segment: doc.oplog_vv(),
                amendments: self.amendments.get(&segment).map(|a| a.doc.oplog_vv()),
            };
            if self.threads_scanned.get(&segment) == Some(&scanned) {
                continue;
            }
            let mut named = named_threads(doc);
            if let Some(amendments) = self.amendments.get(&segment) {
                named.extend(amending::recorded_threads(&amendments.doc));
            }
            self.threads_scanned.insert(segment, scanned);
            for (root, id) in named {
                if self.threads.contains_key(&root) || !self.ask_thread(id, segment, root) {
                    continue;
                }
                asked.push(id);
            }
        }
        asked
    }

    /// Keep the identity issued for a thread document still arriving.
    /// Returns `false` when no such document is arriving.
    pub(super) fn note_thread_session(
        &mut self,
        document_id: Id<Document>,
        peer: ambre_core::PeerId,
        entry: Payload<PeerEntryBytes>,
    ) -> bool {
        let Some(pending) = self.threads_pending.get_mut(&document_id) else {
            return false;
        };
        pending.session = Some((peer, entry));
        true
    }

    /// The thread document `document_id` has all its bytes: check its
    /// header against its root, and hold it (`MURMURE-009`).
    ///
    /// # Errors
    /// [`MurmureError::ForeignRoot`] for a header that names another root or
    /// another segment, and every refusal of the header check.
    pub(super) fn thread_ready(
        &mut self,
        document_id: Id<Document>,
        pending: Pending,
    ) -> Result<MurmureEvent, MurmureError> {
        let mut left = Vec::new();
        let doc = schema::admit_with(DocumentKind::Thread, self.channel_id, document_id, |doc| {
            left = delta::import_arrivals(doc, pending.arrivals, document_id, Rules::Thread)?;
            Ok(())
        })?;
        let named = pending.named.ok_or(MurmureError::NotHeld(document_id))?;
        if header_root(&doc) != (Some(named.0), Some(named.1)) {
            return Err(MurmureError::ForeignRoot(document_id));
        }
        let mut held = Held::served(document_id, doc);
        if let Some((peer, entry)) = pending.session {
            held.session = Some(Session::adopt(&held.doc, peer, entry)?);
        }
        let (segment, root) = named;
        self.threads.insert(root, Thread { segment, held });
        self.note_cut(document_id, &left);
        let messages = self.read_segment(segment).unwrap_or_default();
        Ok(MurmureEvent::Messages { segment, messages })
    }

    /// Ask for `id` as the thread of `root`, a message of `segment`. A probe
    /// of it becomes this ask, so its header is checked against the root.
    /// `false` when it was on its way already.
    fn ask_thread(&mut self, id: Id<Document>, segment: Id<Segment>, root: Id<Message>) -> bool {
        match self.threads_pending.get_mut(&id) {
            Some(pending) => {
                pending.named.get_or_insert((segment, root));
                false
            }
            None => {
                self.threads_pending.insert(id, Pending::of(segment, root));
                true
            }
        }
    }

    /// The replies of the held thread document `document_id`, for the view.
    /// `None` for any other document.
    ///
    /// The read cursors live in the Logic runtime, which names the first
    /// unread reply as the event leaves (`MURMURE-914`).
    pub fn thread_view(&self, document_id: Id<Document>) -> Option<MurmureEvent> {
        let (root, thread) = self.thread_of(document_id)?;
        Some(MurmureEvent::ThreadMessages {
            root,
            thread: document_id,
            messages: read_messages(&thread.held.doc, self.channel_id),
            first_unread: None,
        })
    }

    /// The replies of the held thread of `root`, `None` for a thread the
    /// channel does not hold.
    pub(super) fn replies_of(&self, root: Id<Message>) -> Option<Vec<MessageView>> {
        let thread = self.threads.get(&root)?;
        Some(read_messages(&thread.held.doc, self.channel_id))
    }

    /// The replies of every held thread, in no order.
    pub(super) fn held_replies(&self) -> Vec<MessageView> {
        self.threads
            .values()
            .flat_map(|thread| read_messages(&thread.held.doc, self.channel_id))
            .collect()
    }

    /// What a reaction delta in the thread of `root` produced: the delta,
    /// its summary of kind reaction, and the replies for the view
    /// (`MURMURE-485`).
    ///
    /// # Errors
    /// [`MurmureError::NoThread`] for a thread the channel does not hold.
    pub(super) fn thread_reacted(
        &self,
        root: Id<Message>,
        delta: Payload<DeltaBytes>,
    ) -> Result<Sent, MurmureError> {
        let thread = self
            .threads
            .get(&root)
            .ok_or(MurmureError::NoThread(root))?;
        let document = thread.held.id;
        let event = self
            .thread_view(document)
            .ok_or(MurmureError::NoThread(root))?;
        Ok(Sent {
            segment: thread.segment,
            document,
            delta,
            summary: reaction_summary(),
            event,
        })
    }

    /// The segment that holds `root`, read with its thread heads. A delete
    /// in its thread moves its count (`MURMURE-106`). `None` when no held
    /// segment holds it.
    pub fn root_view(&self, root: Id<Message>) -> Option<MurmureEvent> {
        let segment = self.root_segment(root)?;
        let messages = self.read_segment(segment)?;
        Some(MurmureEvent::Messages { segment, messages })
    }

    /// The root's segment of the held thread document `document_id`, read
    /// with its thread heads. `None` for any other document.
    pub(super) fn thread_answer(&self, document_id: Id<Document>) -> Option<Vec<MurmureEvent>> {
        let view = self.thread_view(document_id)?;
        let (_, thread) = self.thread_of(document_id)?;
        let segment = thread.segment;
        let mut events = vec![view];
        if let Some(messages) = self.read_segment(segment) {
            events.push(MurmureEvent::Messages { segment, messages });
        }
        Some(events)
    }

    /// Read the head of each thread the held threads hold over the roots of
    /// `messages` (`MURMURE-106`). A thread not held keeps no count.
    pub(super) fn overlay_threads(&self, messages: &mut [MessageView]) {
        for view in messages.iter_mut() {
            let Some(head) = view.thread.as_mut() else {
                continue;
            };
            let Some((_, thread)) = self.thread_of(head.document) else {
                continue;
            };
            *head = thread_head(head.document, &thread.held.doc, self.channel_id);
        }
    }
}

/// What a root shows of `thread`: its replies, deleted ones aside, the
/// author and the time of the latest one, and its latest repliers.
fn thread_head(document: Id<Document>, thread: &LoroDoc, channel: Id<Channel>) -> ThreadHead {
    let replies: Vec<MessageView> = read_messages(thread, channel)
        .into_iter()
        .filter(|reply| reply.deleted == Deletion::Live)
        .collect();
    ThreadHead {
        document,
        replies: ambre_core::Count::<crate::message::Replies>::of(replies.len()),
        last_replier: replies.last().map(|reply| reply.author),
        // Four faces: the summary shows three once the member's own is aside.
        repliers: replies.iter().rev().map(|reply| reply.author).fold(
            Vec::with_capacity(4),
            |mut faces, author| {
                if faces.len() < 4 && !faces.contains(&author) {
                    faces.push(author);
                }
                faces
            },
        ),
        last_reply: replies.last().map(|reply| reply.ts),
    }
}

/// Every message of a segment whose `thread` field names a document, with
/// that document, in list order.
/// The segment and the root a thread document's header names.
pub(super) fn header_root(doc: &LoroDoc) -> (Option<Id<Segment>>, Option<Id<Message>>) {
    let header = crate::logic::document::schema::header(doc);
    let segment =
        schema::string(&header, HeaderKey::Segment).and_then(|s| Id::<Segment>::parse_str(&s).ok());
    let root =
        schema::string(&header, HeaderKey::Root).and_then(|s| Id::<Message>::parse_str(&s).ok());
    (segment, root)
}

/// The version of a held segment and of its amendments at one walk of
/// [`ChannelState::threads_to_open`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Scanned {
    segment: loro::VersionVector,
    amendments: Option<loro::VersionVector>,
}

/// The link receipt each root of the segment `doc` holds beside its thread
/// (`MURMURE-734`). Then each fresh receipt of its `thread_receipts` root
/// (`MURMURE-739`).
pub(crate) fn named_receipts(doc: &LoroDoc) -> Vec<ambre_bus::LinkReceipt> {
    let mut named = Vec::new();
    crate::logic::document::schema::root_list(doc, Root::Messages).for_each(|item| {
        let Some(map) = crate::logic::document::schema::fields_of(item) else {
            return;
        };
        let (Some(thread), Some(signature)) = (
            schema::string(&map, MessageKey::Thread)
                .and_then(|s| Id::<Document>::parse_str(&s).ok()),
            schema::string(&map, MessageKey::Receipt)
                .and_then(|s| ambre_core::FixedBytes::<ambre_core::Signature>::from_hex(&s).ok()),
        ) else {
            return;
        };
        named.push(ambre_bus::LinkReceipt { thread, signature });
    });
    named.extend(crate::logic::document::schema::fresh_receipts(doc));
    named
}

/// The thread each root of the segment `doc` names in its `thread` field.
pub(super) fn named_threads(doc: &LoroDoc) -> Vec<(Id<Message>, Id<Document>)> {
    let mut named = Vec::new();
    crate::logic::document::schema::root_list(doc, Root::Messages).for_each(|item| {
        let Some(map) = crate::logic::document::schema::fields_of(item) else {
            return;
        };
        // Few messages root a thread: the identifier is read for those alone.
        let Some(thread) = schema::string(&map, MessageKey::Thread)
            .and_then(|s| Id::<Document>::parse_str(&s).ok())
        else {
            return;
        };
        if let Some(root) =
            schema::string(&map, MessageKey::Id).and_then(|s| Id::<Message>::parse_str(&s).ok())
        {
            named.push((root, thread));
        }
    });
    named
}
