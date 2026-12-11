//! The state of an open channel on the Logic thread
//! (`features/ambre-spec-murmure-engine.md section 3`).
//!
//! A channel is a set of Loro documents, never one (`MURMURE-021`). It holds
//! its `meta` document, its active segment and the segment being closed. It
//! also holds the older segments the view asked for. Each document keeps its own identifier, so a
//! remote delta reaches the one it names and no other (`MURMURE-024`).

use ambre_core::Count;
use std::collections::{HashMap, HashSet};

use crate::message::{MurmureEvent, Unreadable};
use ambre_bus::{ActivitySummary, Authored, Instant, Messages};
use ambre_core::id::{Channel, Document, Id, Message, Meta, Segment};
use ambre_core::{DeltaBytes, Payload, PeerEntryBytes, SnapshotBytes};
use loro::{ExportMode, LoroDoc};

use crate::logic::delta::{self, Arrival, Rules};
use crate::logic::document::schema::{self, ChannelKey, ChannelType, DocumentKind, SegmentState};
use crate::logic::error::MurmureError;
use crate::logic::sequence::Sequence;
use crate::logic::session::Session;

/// The edits and deletes that reach a locked segment.
mod amending;
/// The call messages of a channel.
mod calls;
/// The close of the active segment into its successor.
mod closing;
/// The check of a snapshot another member built.
mod confirming;
/// The finalization of the closing segment, by lease and commit.
mod finalizing;
/// The fold of a final segment's amendments.
mod folding;
/// The older segments the view asks for, and their load.
mod older;
/// The read position, the unread counts, the messages and the search.
mod reading;
/// How messages and segment entries sit in their Loro containers.
mod records;
/// The replay of a message the relay refused for a locked segment.
mod relocating;
/// The import of the deltas other members send.
mod remote;
/// A reply to a root: its write, its root proof and its receipt.
mod replying;
/// The seek of a thread's root through the older segments.
mod seeking;
/// The sweep of the threads a removal names.
mod sweeping;
/// The threads of a channel: a reply, its link and the seek of its root.
mod threading;
/// The sends, reactions, edits and deletes of a member.
mod writing;

pub use amending::{ChangeTarget, Linked};
pub use closing::{Closed, SEGMENT_MESSAGES, SEGMENT_SNAPSHOT_SIZE, SUCCESSOR_RETRY, Successor};
pub use finalizing::{FINALIZE_RETRY, FinalSnapshot};
pub use folding::{FOLD_DELAY, FoldSnapshot, Settled};
pub use records::SegmentCounts;
pub use relocating::{Relocated, Replay};
pub use sweeping::{SweepStep, Swept};
pub use threading::{Replied, RootProof, SeekStep, ThreadLinked, ThreadTarget};

use records::{
    content_of, message_map, reaction_summary, segment_entries, summary_of, write_message,
};
pub(crate) use records::{live_segments, push_segment_entry, read_messages};

#[cfg(test)]
pub(crate) use {
    amending::{folded_amendments, recorded_receipts},
    folding::header_fold,
    threading::named_receipts,
};

ambre_core::define_flag! {
    /// Whether a linked document is to open: this client's own, for its
    /// session, or another member's, for its bytes.
    pub enum LinkedOpening {
        /// The document is not opened: another link of it already asked.
        Skip,
        /// The document is opened.
        Open,
    }

    /// Whether the active segment of a channel asked to close.
    enum CloseAsk {
        /// It did not, or the relay refused: the next send may ask.
        Idle,
        /// It asked, and waits for the answer.
        Asked,
    }

    /// Whether a key rotation owes the close of the active segment.
    enum Rotation {
        /// The active segment was opened under the current key.
        Settled,
        /// A rotation retired its key: it closes at the next ask, whatever
        /// it holds (`MURMURE-060`).
        OwesClose,
    }
}

/// One document the channel holds, with the identifier the Sync worker routes
/// it by.
#[derive(Debug)]
struct Held {
    id: Id<Document>,
    doc: LoroDoc,
    /// The PeerID this session writes the document under. `None` until the
    /// Sync worker issues it, and nothing is written before (`AUTHOR-029`).
    session: Option<Session>,
    /// What a document created here holds, written again under its PeerID
    /// once the session lands. `None` for a document the relay served.
    created: Option<Created>,
    /// The message count at which an active segment next measures its
    /// snapshot against the byte bound. Zero measures at the first ask.
    probe_at: Count<Messages>,
}

impl Held {
    /// A document the relay served, with no session yet.
    fn served(id: Id<Document>, doc: LoroDoc) -> Self {
        Self {
            id,
            doc,
            session: None,
            created: None,
            probe_at: Count::<Messages>::ZERO,
        }
    }

    /// The session this document writes under.
    ///
    /// # Errors
    /// [`MurmureError::NoSession`] before the Sync worker issued it.
    fn session(&mut self) -> Result<(&LoroDoc, &mut Session), MurmureError> {
        let session = self
            .session
            .as_mut()
            .ok_or(MurmureError::NoSession(self.id))?;
        Ok((&self.doc, session))
    }
}

/// The content of a document this client created. It is written at once, so
/// the channel reads before its sessions land. It is written again from
/// scratch under the PeerID of its session: the first write never travels.
#[derive(Debug, Clone)]
enum Created {
    /// The `meta` document, listing the first active segment.
    Meta {
        channel_type: ChannelType,
        name: Option<ambre_core::Validated<ambre_core::Name>>,
        active: Id<Segment>,
        now: Instant<Authored>,
    },
    /// The first active segment, which holds no message yet.
    Segment { now: Instant<Authored> },
    /// The amendments document of a locked segment, which holds no
    /// amendment yet.
    Amendments {
        segment: Id<Segment>,
        now: Instant<Authored>,
    },
    /// The thread document of a root, which holds no reply yet.
    Thread {
        segment: Id<Segment>,
        root: Id<Message>,
        now: Instant<Authored>,
    },
}

impl Created {
    /// Write this content into `doc`, and commit it.
    ///
    /// # Errors
    /// [`MurmureError::Crdt`] when Loro refuses a write.
    fn write(&self, doc: &LoroDoc, channel_id: Id<Channel>) -> Result<(), MurmureError> {
        match self {
            Self::Meta {
                channel_type,
                name,
                active,
                now,
            } => {
                schema::write_header(doc, DocumentKind::Meta, channel_id, *now)?;
                let channel = crate::logic::document::schema::channel(doc);
                channel.insert(ChannelKey::Type, channel_type.as_str())?;
                if let Some(name) = name {
                    channel.insert(ChannelKey::Name, name.as_str())?;
                }
                push_segment_entry(doc, *active, *now, SegmentState::Active)?;
            }
            Self::Segment { now } => {
                schema::write_header(doc, DocumentKind::Segment, channel_id, *now)?;
            }
            Self::Amendments { segment, now } => {
                schema::write_header(doc, DocumentKind::Amendments, channel_id, *now)?;
                crate::logic::document::schema::header(doc)
                    .insert(schema::HeaderKey::Segment, segment.to_string())?;
            }
            Self::Thread { segment, root, now } => {
                schema::write_header(doc, DocumentKind::Thread, channel_id, *now)?;
                let header = crate::logic::document::schema::header(doc);
                header.insert(schema::HeaderKey::Segment, segment.to_string())?;
                header.insert(schema::HeaderKey::Root, root.to_string())?;
            }
        }
        doc.commit();
        Ok(())
    }
}

/// What a sent message produced: the delta to hand the Sync worker, its
/// activity summary, and the event to hand the view.
#[derive(Debug)]
pub struct Sent {
    /// The segment the message went to, or the locked segment it amends.
    pub segment: Id<Segment>,
    /// The document the delta goes to: the segment, or its amendments
    /// document.
    pub document: Id<Document>,
    /// Every operation of the send, as a Loro JSON update (`MURMURE-223`).
    pub delta: Payload<DeltaBytes>,
    /// What the delta holds, readable with no document (`MURMURE-081`).
    pub summary: ActivitySummary,
    /// The new message, for the view.
    pub event: MurmureEvent,
}

/// What a name change produced: the delta to hand the Sync worker under
/// `meta`, and the event to hand the view.
#[derive(Debug)]
pub struct Named {
    /// The document the name lives in, the address of the delta.
    pub meta: Id<Meta>,
    /// Every operation of the change, as a Loro update. Empty of operations
    /// when the name was already so.
    pub delta: Payload<DeltaBytes>,
    /// The name now, for the view.
    pub event: MurmureEvent,
}

/// Whether an answer matches the messages of a segment against the numbers
/// the relay gave them, or leaves them as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Matching {
    Skip,
    Resolve,
}

/// An open channel: its documents, each apart (`MURMURE-021`).
#[derive(Debug)]
pub struct ChannelState {
    channel_id: Id<Channel>,
    meta: Held,
    active: Held,
    closing: Option<Held>,
    /// Final segments, loaded only on the view's demand (`MURMURE-023`).
    loaded: HashMap<Id<Segment>, LoroDoc>,
    /// Final segments the view asked for, whose bytes are still arriving.
    /// Nothing reads them until [`ChannelState::older_ready`] admits them.
    pending: HashMap<Id<Segment>, Vec<Arrival>>,
    /// The relay's number of each message, per segment
    /// (`features/ambre-spec-murmure-unread.md section 3`). A segment that
    /// came with no number has no entry.
    sequences: HashMap<Id<Document>, Sequence>,
    /// The messages past which the active segment asks to close.
    segment_size: Count<Messages>,
    /// The snapshot bytes past which the active segment asks to close.
    segment_snapshot_size: ambre_core::Count<ambre_core::Octets>,
    /// Whether the active segment asked to close and waits for the answer.
    close_asked: CloseAsk,
    /// Whether a rotation retired the key the active segment was opened
    /// under, so it closes whatever it holds.
    key_rotated: Rotation,
    /// The successor another client created, whose bytes are in `pending`.
    successor: Option<Id<Segment>>,
    /// The identity issued for that successor, adopted once it is admitted.
    successor_session: Option<(ambre_core::PeerId, Payload<PeerEntryBytes>)>,
    /// The successor that failed to open, fetched again on a later tick.
    successor_retry: Option<closing::Retry>,
    /// The finalization of the closing segment, as this client drives it.
    finalizing: Option<finalizing::Finalizing>,
    /// A final segment whose final snapshot a report dropped, finalized again
    /// before the closing one.
    refinalizing: Option<Id<Segment>>,
    /// The fold of the amendments of a final segment, as this client drives
    /// it.
    folding: Option<folding::Folding>,
    /// The amendments document of each locked segment it holds, by that
    /// segment (`MURMURE-013`).
    amendments: HashMap<Id<Segment>, Held>,
    /// The amendments documents whose bytes are still arriving.
    amendments_pending: HashMap<Id<Document>, amending::Pending>,
    /// The live segments the relay locked: a change of one of their
    /// messages goes to an amendment (`MURMURE-073`).
    locked: HashSet<Id<Segment>>,
    /// The thread document of each root it holds, by that root
    /// (`MURMURE-105`).
    threads: HashMap<Id<Message>, threading::Thread>,
    /// The thread documents whose bytes are still arriving.
    threads_pending: HashMap<Id<Document>, threading::Pending>,
    /// The version of each held segment, and of its amendments, at the last
    /// walk that looked for the threads its roots name. An unchanged segment
    /// names no new thread, so a delta that changed nothing walks nothing.
    threads_scanned: HashMap<Id<Segment>, threading::Scanned>,
    /// The root a reply on a copy looks for, down the older segments.
    seek: Option<threading::Seek>,
    /// The band of the closing segment the channel opened without, until
    /// the caller takes it (`MURMURE-502`).
    closing_band: Option<MurmureEvent>,
    /// The last message a remote delta brought to a segment, until the
    /// caller takes it (`MURMURE-507`).
    arrived: Option<(Id<Segment>, Id<Message>)>,
    /// The read of the threads a removal names, while it runs
    /// (`SYNC-321`).
    sweep: Option<sweeping::Sweep>,
}

impl ChannelState {
    /// Create a new channel: its `meta` document and its first active segment.
    ///
    /// `name` stays absent when `None`, never an empty string (`MURMURE-018`).
    ///
    /// The channel reads at once. Each document is written again under its
    /// PeerID when its session lands, and only then does it leave
    /// ([`ChannelState::adopt_session`]).
    ///
    /// # Errors
    /// [`MurmureError::Crdt`] when Loro refuses a write. A name past its
    /// cap makes no [`Name`](ambre_core::Name), so it never reaches here
    /// (`MURMURE-579`).
    pub fn create(
        channel_id: Id<Channel>,
        channel_type: ChannelType,
        name: Option<&ambre_core::Validated<ambre_core::Name>>,
        now: Instant<Authored>,
    ) -> Result<Self, MurmureError> {
        let active_id = Id::<Document>::mint();
        let created = |id: Id<Document>, created: Created| -> Result<Held, MurmureError> {
            let doc = LoroDoc::new();
            created.write(&doc, channel_id)?;
            Ok(Held {
                created: Some(created),
                ..Held::served(id, doc)
            })
        };
        let meta = created(
            Id::<Document>::mint(),
            Created::Meta {
                channel_type,
                name: name.cloned(),
                active: Id::<Segment>::from_document(active_id),
                now,
            },
        )?;
        let active = created(active_id, Created::Segment { now })?;
        Ok(Self::assemble(channel_id, meta, active, None))
    }

    /// Write `document_id` under the PeerID the Sync worker issued for this
    /// session, with its registry entry (`AUTHOR-002`, `AUTHOR-009`).
    ///
    /// A document created here is written again from scratch under it, and
    /// its whole content returns: the first update, which creates it on the
    /// relay. A document the relay served returns nothing: its entry rides
    /// with its first delta. An older segment is final and writes nothing, so
    /// it takes no entry. The same identity issued twice changes nothing.
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] for a document the channel does not hold,
    /// [`MurmureError::Crdt`] when Loro refuses a write or the export.
    pub fn adopt_session(
        &mut self,
        document_id: Id<Document>,
        peer: ambre_core::PeerId,
        entry: Payload<PeerEntryBytes>,
    ) -> Result<Option<Payload<DeltaBytes>>, MurmureError> {
        let channel_id = self.channel_id;
        let Some(held) = self.held_mut(document_id) else {
            let segment = Id::<Segment>::from_document(document_id);
            if self.note_successor_session(segment, peer, entry.clone())
                || self.note_amendments_session(document_id, peer, entry.clone())
                || self.note_thread_session(document_id, peer, entry)
            {
                return Ok(None);
            }
            return if self.holds(document_id) {
                Ok(None)
            } else {
                Err(MurmureError::NotHeld(document_id))
            };
        };
        if held.session.map(Session::peer) == Some(peer) {
            return Ok(None);
        }
        let Some(created) = &held.created else {
            held.session = Some(Session::adopt(&held.doc, peer, entry)?);
            return Ok(None);
        };
        let doc = LoroDoc::new();
        let mut session = Session::adopt(&doc, peer, entry)?;
        created.write(&doc, channel_id)?;
        // A segment's first update is a delta like any other, so it travels
        // as JSON, and so does an amendments or a thread document's
        // (`MURMURE-223`). `meta` travels binary.
        let first = match created {
            Created::Meta { .. } => session.export(&doc)?,
            Created::Segment { .. } | Created::Amendments { .. } | Created::Thread { .. } => {
                session.export_json(&doc)?
            }
        };
        held.doc = doc;
        held.session = Some(session);
        held.created = None;
        Ok(Some(first))
    }

    /// This channel with every live document under a fresh PeerID, as the
    /// Sync worker would issue them.
    #[cfg(test)]
    pub(crate) fn identify(mut self) -> Self {
        let ids: Vec<Id<Document>> = self.live().map(|held| held.id).collect();
        for id in ids {
            let peer = crate::logic::session::next_peer();
            self.adopt_session(
                id,
                peer,
                Payload::<PeerEntryBytes>::new(peer.get().to_le_bytes().to_vec()),
            )
            .expect("adopt");
        }
        self
    }

    /// Whether this session may write `document_id`: its PeerID landed.
    pub fn identified(&self, document_id: Id<Document>) -> bool {
        self.live()
            .any(|held| held.id == document_id && held.session.is_some())
    }

    /// The live documents: `meta`, the active segment, the one being closed,
    /// the amendments documents and the thread documents.
    fn live(&self) -> impl Iterator<Item = &Held> {
        [Some(&self.meta), Some(&self.active), self.closing.as_ref()]
            .into_iter()
            .flatten()
            .chain(self.amendments.values())
            .chain(self.threads.values().map(|thread| &thread.held))
    }

    /// The live document of that identifier, to write it.
    fn held_mut(&mut self, document_id: Id<Document>) -> Option<&mut Held> {
        [
            Some(&mut self.meta),
            Some(&mut self.active),
            self.closing.as_mut(),
        ]
        .into_iter()
        .flatten()
        .chain(self.amendments.values_mut())
        .chain(self.threads.values_mut().map(|thread| &mut thread.held))
        .find(|held| held.id == document_id)
    }

    /// A channel of these documents, each already admitted.
    fn assemble(channel_id: Id<Channel>, meta: Held, active: Held, closing: Option<Held>) -> Self {
        Self {
            channel_id,
            meta,
            active,
            closing,
            loaded: HashMap::new(),
            pending: HashMap::new(),
            sequences: HashMap::new(),
            segment_size: SEGMENT_MESSAGES,
            segment_snapshot_size: SEGMENT_SNAPSHOT_SIZE,
            close_asked: CloseAsk::Idle,
            key_rotated: Rotation::Settled,
            successor: None,
            successor_session: None,
            successor_retry: None,
            finalizing: None,
            refinalizing: None,
            folding: None,
            amendments: HashMap::new(),
            amendments_pending: HashMap::new(),
            locked: HashSet::new(),
            threads: HashMap::new(),
            threads_pending: HashMap::new(),
            threads_scanned: HashMap::new(),
            seek: None,
            closing_band: None,
            arrived: None,
            sweep: None,
        }
    }

    /// Open a channel from stored bytes: its `meta` document, then the live
    /// segments `meta` lists (`MURMURE-022`).
    ///
    /// A final segment is never loaded here, even when `segments` holds its
    /// bytes (`MURMURE-028`). Every document passes the header check first
    /// (`MURMURE-019`, `MURMURE-027`).
    ///
    /// # Errors
    /// Every refusal of the header check, [`MurmureError::NoActiveSegment`],
    /// and [`MurmureError::SegmentMissing`] for a live segment with no bytes.
    pub fn open(
        channel_id: Id<Channel>,
        meta_id: Id<Meta>,
        meta_bytes: &Payload<SnapshotBytes>,
        segments: &HashMap<Id<Segment>, Payload<SnapshotBytes>>,
    ) -> Result<Self, MurmureError> {
        let meta_id = meta_id.document_id();
        let meta = Held::served(
            meta_id,
            schema::admit(meta_bytes.into(), DocumentKind::Meta, channel_id, meta_id)?,
        );
        let live = live_segments(&meta.doc, channel_id)?;
        let admit_live = |segment: Id<Segment>| -> Result<Held, MurmureError> {
            let id = segment.document_id();
            let bytes = segments
                .get(&segment)
                .ok_or(MurmureError::SegmentMissing(id))?;
            let doc = schema::admit(bytes.into(), DocumentKind::Segment, channel_id, id)?;
            Ok(Held::served(id, doc))
        };
        let active = admit_live(live.active)?;
        let closing = live.closing.map(admit_live).transpose()?;
        Ok(Self::assemble(channel_id, meta, active, closing))
    }

    /// Open a channel from documents whose bytes arrived as several payloads
    /// each: a snapshot, then a replay (`MURMURE-022`).
    ///
    /// `segments` holds the live segments `meta` lists, and the same checks
    /// as [`ChannelState::open`] run on each. `sequences` holds what the
    /// relay numbered of each segment, matched here against its messages.
    ///
    /// # Errors
    /// Every refusal of [`ChannelState::open`].
    pub(crate) fn open_from_payloads(
        channel_id: Id<Channel>,
        meta: (Id<Document>, LoroDoc),
        mut segments: HashMap<Id<Document>, Vec<Arrival>>,
        sequences: HashMap<Id<Document>, Sequence>,
    ) -> Result<Self, MurmureError> {
        let (meta_id, meta_doc) = meta;
        let live = live_segments(&meta_doc, channel_id)?;
        let mut admit_live = |segment: Id<Segment>| -> Result<Held, MurmureError> {
            let id = segment.document_id();
            let arrivals = segments
                .remove(&id)
                .ok_or(MurmureError::SegmentMissing(id))?;
            let doc = schema::admit_with(DocumentKind::Segment, channel_id, id, |doc| {
                delta::import_arrivals(doc, arrivals, id, Rules::Segment)
            })?;
            Ok(Held::served(id, doc))
        };
        let active = admit_live(live.active)?;
        // The closing segment alone can stay out: the channel opens without
        // it and shows it as a band (`MURMURE-502`).
        let mut unread = None;
        let closing = live.closing.and_then(|segment| match admit_live(segment) {
            Ok(held) => Some(held),
            Err(MurmureError::SegmentMissing(_)) => {
                unread = Some((segment, Unreadable::KeyNotReceived));
                None
            }
            Err(error) => {
                tracing::warn!("[Murmure] closing segment {segment} refused: {error}");
                unread = Some((segment, Unreadable::Damaged));
                None
            }
        });
        let meta = Held::served(meta_id, meta_doc);
        let mut state = Self::assemble(channel_id, meta, active, closing);
        state.closing_band =
            unread.and_then(|(segment, cause)| state.band(segment.document_id(), cause));
        for (document_id, mut sequence) in sequences {
            // Only a held segment keeps its numbers: `meta` has no message,
            // and a segment no longer live was not admitted.
            let Some(doc) = state.doc(document_id).filter(|_| document_id != meta_id) else {
                continue;
            };
            sequence.resolve(doc);
            state.sequences.insert(document_id, sequence);
        }
        Ok(state)
    }

    /// Who may read the channel, as its `meta` document states it. `None`
    /// for a word no build wrote.
    pub fn channel_type(&self) -> Option<ChannelType> {
        schema::string(
            &crate::logic::document::schema::channel(&self.meta.doc),
            ChannelKey::Type,
        )
        .and_then(|word| ChannelType::parse(&word))
    }

    /// The name of the channel, absent when it has none (`MURMURE-018`) or
    /// one past the cap.
    pub fn name(&self) -> Option<ambre_core::Validated<ambre_core::Name>> {
        schema::name(
            &crate::logic::document::schema::channel(&self.meta.doc),
            ChannelKey::Name,
        )
    }

    /// Name a direct message in its `meta`, or clear its name with `None`
    /// (`MURMURE-054`). A name of blanks alone clears it too. A cleared name
    /// is an absent key, never an empty string (`MURMURE-055`). The engine
    /// stores what the member typed, trimmed, and composes nothing
    /// (`MURMURE-016`).
    ///
    /// # Errors
    /// [`MurmureError::NotDirect`] for any other channel: a public channel's
    /// name lives in its catalogue too. [`MurmureError::Crdt`] when Loro
    /// refuses a write or the export. [`MurmureError::NoSession`] before the
    /// PeerID of `meta` landed.
    pub fn name_direct(
        &mut self,
        name: Option<&ambre_core::Validated<ambre_core::Name>>,
    ) -> Result<Named, MurmureError> {
        if self.channel_type() != Some(ChannelType::Direct) {
            return Err(MurmureError::NotDirect(self.channel_id));
        }
        let meta = self.meta_id();
        let name = name
            .map(ambre_core::trimmed_name)
            .filter(|n| !ambre_core::name_is_empty(n));
        let (doc, session) = self.meta.session()?;
        let channel = crate::logic::document::schema::channel(doc);
        match &name {
            Some(name) => channel.insert(ChannelKey::Name, name.as_str())?,
            None if channel.get(ChannelKey::Name).is_some() => channel.delete(ChannelKey::Name)?,
            None => {}
        }
        Ok(Named {
            meta,
            delta: session.export(doc)?,
            event: MurmureEvent::Named { name },
        })
    }

    /// Every operation of one held document, as one Loro update.
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] for an identifier the channel does not hold,
    /// [`MurmureError::Crdt`] when Loro refuses the export.
    pub fn export_all(
        &self,
        document_id: Id<Document>,
    ) -> Result<Payload<DeltaBytes>, MurmureError> {
        let doc = self
            .doc(document_id)
            .ok_or(MurmureError::NotHeld(document_id))?;
        Ok(Payload::<DeltaBytes>::new(
            doc.export(ExportMode::all_updates())?,
        ))
    }

    /// The channel this state holds.
    pub fn channel_id(&self) -> Id<Channel> {
        self.channel_id
    }

    /// The identifier of the `meta` document.
    pub fn meta_id(&self) -> Id<Meta> {
        Id::<Meta>::from_document(self.meta.id)
    }

    /// The documents the sealed `meta` names: every segment it lists and
    /// each amendments document it keeps. A removal from the channel checks
    /// the relay's listing against them (`SYNC-320`).
    pub fn named_documents(&self) -> Vec<Id<Document>> {
        amending::named_documents(&self.meta.doc)
    }

    /// The identifier of the segment new messages go to.
    pub fn active_id(&self) -> Id<Segment> {
        Id::<Segment>::from_document(self.active.id)
    }

    /// The identifier of the segment being closed, if any.
    pub fn closing_id(&self) -> Option<Id<Segment>> {
        self.closing
            .as_ref()
            .map(|held| Id::<Segment>::from_document(held.id))
    }

    /// The band of the closing segment the channel opened without, once
    /// (`MURMURE-502`). `None` when the channel holds its closing segment.
    pub fn take_closing_band(&mut self) -> Option<MurmureEvent> {
        self.closing_band.take()
    }

    /// Whether the channel holds the document of that identifier in memory,
    /// or is loading it on the view's demand.
    pub fn holds(&self, document_id: Id<Document>) -> bool {
        self.doc(document_id).is_some()
            || self.is_pending(document_id)
            || self.is_swept(document_id)
    }

    /// Every document the channel holds or is loading, so a close can end
    /// the session of each.
    pub fn document_ids(&self) -> Vec<Id<Document>> {
        self.live()
            .map(|held| held.id)
            .chain(self.loaded.keys().map(Id::<Segment>::document_id))
            .chain(self.pending.keys().map(Id::<Segment>::document_id))
            .chain(self.amendments_pending.keys().copied())
            .chain(self.threads_pending.keys().copied())
            .collect()
    }

    /// The document of that identifier, among every one the channel holds.
    pub(crate) fn doc(&self, document_id: Id<Document>) -> Option<&LoroDoc> {
        self.live()
            .find(|held| held.id == document_id)
            .map(|held| &held.doc)
            .or_else(|| self.loaded.get(&Id::<Segment>::from_document(document_id)))
    }

    /// The full state of one held document, for persistence.
    ///
    /// A segment carries the numbers this member knows of its messages,
    /// framed before the Loro bytes. A member opening from it counts its
    /// unread messages (`MURMURE-113`).
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] for an identifier the channel does not hold,
    /// [`MurmureError::Crdt`] when Loro refuses the export.
    pub fn snapshot(
        &self,
        document_id: Id<Document>,
    ) -> Result<Payload<SnapshotBytes>, MurmureError> {
        let doc = self
            .doc(document_id)
            .ok_or(MurmureError::NotHeld(document_id))?;
        let loro = Payload::<SnapshotBytes>::new(doc.export(ExportMode::Snapshot)?);
        Ok(match self.sequences.get(&document_id) {
            Some(sequence) => sequence.frame(loro),
            None => loro,
        })
    }
}
