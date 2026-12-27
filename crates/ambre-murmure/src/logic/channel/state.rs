//! The state of an open channel: its documents, its sends and its matches.

use super::closing::{SEGMENT_MESSAGES, SEGMENT_SNAPSHOT_SIZE};
use super::records::{listed_from, live_segments, push_segment_entry, segment_entries};
use super::{amending, closing, finalizing, folding, pinning, sweeping, threading};
use crate::logic::delta::{self, Arrival, LeftOut, Refusal, Rules};
use crate::logic::document::schema::{self, ChannelKey, ChannelType, DocumentKind, SegmentState};
use crate::logic::error::MurmureError;
use crate::logic::sequence::Sequence;
use crate::logic::session::Session;
use crate::message::{ChannelPlacing, MurmureEvent, Unreadable};
use ambre_bus::{ActivitySummary, Authored, Instant, Messages};
use ambre_core::Count;
use ambre_core::id::{Channel, Document, Id, Message, Meta, Segment};
use ambre_core::{DeltaBytes, Payload, PeerEntryBytes, SnapshotBytes};
use loro::{ExportMode, Frontiers, LoroDoc};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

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
    pub(super) enum CloseAsk {
        /// It did not, or the relay refused: the next send may ask.
        Idle,
        /// It asked, and waits for the answer.
        Asked,
    }

    /// Whether a key rotation owes the close of the active segment.
    pub(super) enum Rotation {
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
pub(super) struct Held {
    pub(super) id: Id<Document>,
    pub(super) doc: LoroDoc,
    /// The PeerID this session writes the document under. `None` until the
    /// Sync worker issues it, and nothing is written before (`AUTHOR-029`).
    pub(super) session: Option<Session>,
    /// What a document created here holds, written again under its PeerID
    /// once the session lands. `None` for a document the relay served.
    pub(super) created: Option<Created>,
    /// The message count at which an active segment next measures its
    /// snapshot against the byte bound. Zero measures at the first ask.
    pub(super) probe_at: Count<Messages>,
}

impl Held {
    /// A document the relay served, with no session yet.
    pub(super) fn served(id: Id<Document>, doc: LoroDoc) -> Self {
        Self {
            id,
            doc,
            session: None,
            created: None,
            probe_at: Count::<Messages>::ZERO,
        }
    }

    /// The segment `segment`, which this client founds at `now`. It is
    /// written again under its PeerID once the session lands.
    pub(super) fn segment(
        segment: Id<Segment>,
        channel_id: Id<Channel>,
        now: Instant<Authored>,
    ) -> Result<Self, MurmureError> {
        let doc = LoroDoc::new();
        let created = Created::Segment { now };
        created.write(&doc, channel_id)?;
        Ok(Self {
            created: Some(created),
            ..Self::served(segment.document_id(), doc)
        })
    }

    /// The session this document writes under.
    ///
    /// # Errors
    /// [`MurmureError::NoSession`] before the Sync worker issued it.
    pub(super) fn session(&mut self) -> Result<(&LoroDoc, &mut Session), MurmureError> {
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
pub(super) enum Created {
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
    pub(super) fn write(&self, doc: &LoroDoc, channel_id: Id<Channel>) -> Result<(), MurmureError> {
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

/// Whether the user knows that a document is cut (`MURMURE-957`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CutNotice {
    Owed,
    Told,
}

/// An open channel: its documents, each apart (`MURMURE-021`).
#[derive(Debug)]
pub struct ChannelState {
    pub(super) channel_id: Id<Channel>,
    pub(super) meta: Held,
    pub(super) active: Held,
    pub(super) closing: Option<Held>,
    /// Final segments, loaded only on the view's demand (`MURMURE-023`).
    pub(super) loaded: HashMap<Id<Segment>, LoroDoc>,
    /// Final segments the view asked for, whose bytes are still arriving.
    /// Nothing reads them until [`ChannelState::older_ready`] admits them.
    pub(super) pending: HashMap<Id<Segment>, Vec<Arrival>>,
    /// The relay's number of each message, per segment
    /// (`features/ambre-spec-murmure-unread.md section 3`). A segment that
    /// came with no number has no entry.
    pub(super) sequences: HashMap<Id<Document>, Sequence>,
    /// The messages past which the active segment asks to close.
    pub(super) segment_size: Count<Messages>,
    /// The snapshot bytes past which the active segment asks to close.
    pub(super) segment_snapshot_size: ambre_core::Count<ambre_core::Octets>,
    /// Whether the active segment asked to close and waits for the answer.
    pub(super) close_asked: CloseAsk,
    /// Whether a rotation retired the key the active segment was opened
    /// under, so it closes whatever it holds.
    pub(super) key_rotated: Rotation,
    /// The successor another client created, whose bytes are in `pending`.
    pub(super) successor: Option<Id<Segment>>,
    /// The identity issued for that successor, adopted once it is admitted.
    pub(super) successor_session: Option<(ambre_core::PeerId, Payload<PeerEntryBytes>)>,
    /// The successor the relay holds nothing of, at its last fetch.
    pub(super) successor_blank: Option<Id<Segment>>,
    /// The first update of a successor this client founded in place of its
    /// creator, until the runtime sends it.
    pub(super) founding: Option<Payload<DeltaBytes>>,
    /// The successor that failed to open, fetched again on a later tick.
    pub(super) successor_retry: Option<closing::Retry>,
    /// The finalization of the closing segment, as this client drives it.
    pub(super) finalizing: Option<finalizing::Finalizing>,
    /// A final segment whose final snapshot a report dropped, finalized again
    /// before the closing one.
    pub(super) refinalizing: Option<Id<Segment>>,
    /// The fold of the amendments of a final segment, as this client drives
    /// it.
    pub(super) folding: Option<folding::Folding>,
    /// The amendments document of each locked segment it holds, by that
    /// segment (`MURMURE-013`).
    pub(super) amendments: HashMap<Id<Segment>, Held>,
    /// The amendments documents whose bytes are still arriving.
    pub(super) amendments_pending: HashMap<Id<Document>, amending::Pending>,
    /// The live segments the relay locked: a change of one of their
    /// messages goes to an amendment (`MURMURE-073`).
    pub(super) locked: HashSet<Id<Segment>>,
    /// The thread document of each root it holds, by that root
    /// (`MURMURE-105`).
    pub(super) threads: HashMap<Id<Message>, threading::Thread>,
    /// The thread documents whose bytes are still arriving.
    pub(super) threads_pending: HashMap<Id<Document>, threading::Pending>,
    /// The version of each held segment, and of its amendments, at the last
    /// walk that looked for the threads its roots name. An unchanged segment
    /// names no new thread, so a delta that changed nothing walks nothing.
    pub(super) threads_scanned: HashMap<Id<Segment>, threading::Scanned>,
    /// Where the pinned messages lie in their segments (`MURMURE-339`).
    pub(super) pin_places: pinning::PinPlaces,
    /// The root a reply on a copy looks for, down the older segments.
    pub(super) seek: Option<threading::Seek>,
    /// The band of the closing segment the channel opened without, until
    /// the caller takes it (`MURMURE-502`).
    closing_band: Option<MurmureEvent>,
    /// The last message a remote delta brought to a segment, until the
    /// caller takes it (`MURMURE-507`).
    pub(super) arrived: Option<(Id<Segment>, Id<Message>)>,
    /// The documents with a delta left out because it waits on an operation
    /// they lack, and whether the user was told (`MURMURE-957`).
    pub(super) cut: HashMap<Id<Document>, CutNotice>,
    /// The order of the segments the view last heard, and the version of
    /// `meta` it was read at (`MURMURE-958`).
    pub(super) told_order: RefCell<(Frontiers, Vec<Id<Segment>>)>,
    /// The read of the threads a removal names, while it runs
    /// (`SYNC-321`).
    pub(super) sweep: Option<sweeping::Sweep>,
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

    /// Whether this client founds the active segment.
    pub(crate) fn founds_active(&self) -> bool {
        self.active.created.is_some()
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
    pub(super) fn live(&self) -> impl Iterator<Item = &Held> {
        [Some(&self.meta), Some(&self.active), self.closing.as_ref()]
            .into_iter()
            .flatten()
            .chain(self.amendments.values())
            .chain(self.threads.values().map(|thread| &thread.held))
    }

    /// The live document of that identifier, to write it.
    pub(super) fn held_mut(&mut self, document_id: Id<Document>) -> Option<&mut Held> {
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
            successor_blank: None,
            founding: None,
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
            pin_places: pinning::PinPlaces::default(),
            seek: None,
            closing_band: None,
            arrived: None,
            cut: HashMap::new(),
            told_order: RefCell::default(),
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
    /// `blank` is a segment the relay holds nothing of.
    ///
    /// # Errors
    /// Every refusal of [`ChannelState::open`].
    pub(crate) fn open_from_payloads(
        channel_id: Id<Channel>,
        meta: (Id<Document>, LoroDoc),
        mut segments: HashMap<Id<Document>, Vec<Arrival>>,
        sequences: HashMap<Id<Document>, Sequence>,
        blank: Option<Id<Document>>,
    ) -> Result<Self, MurmureError> {
        let (meta_id, meta_doc) = meta;
        let live = live_segments(&meta_doc, channel_id)?;
        let mut left = Vec::new();
        let mut admit_live = |segment: Id<Segment>| -> Result<Held, MurmureError> {
            let id = segment.document_id();
            let arrivals = segments
                .remove(&id)
                .ok_or(MurmureError::SegmentMissing(id))?;
            let doc = schema::admit_with(DocumentKind::Segment, channel_id, id, |doc| {
                left.push((
                    id,
                    delta::import_arrivals(doc, arrivals, id, Rules::Segment)?,
                ));
                Ok(())
            })?;
            Ok(Held::served(id, doc))
        };
        // Its creator went before writing it (`MURMURE-956`).
        let from = blank
            .filter(|id| *id == live.active.document_id())
            .and_then(|_| listed_from(&meta_doc, live.active));
        let active = match from {
            Some(from) => Held::segment(live.active, channel_id, from)?,
            None => admit_live(live.active)?,
        };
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
        for (document_id, left) in left {
            state.note_cut(document_id, &left);
        }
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

    /// Note that `document_id` is cut when one delta of `left` waits on an
    /// operation the document lacks. Such a delta is never read here, unless
    /// the relay sends it again.
    pub(crate) fn note_cut(&mut self, document_id: Id<Document>, left: &[LeftOut]) {
        if left.iter().any(|(_, refusal)| *refusal == Refusal::Waiting) {
            self.cut.entry(document_id).or_insert(CutNotice::Owed);
        }
    }

    /// The cut documents the user was not told of yet. Each one is told once
    /// while the channel is open, so a member who sends such deltas on purpose
    /// repeats no notice.
    pub(crate) fn take_cut(&mut self) -> Vec<Id<Document>> {
        let owed = self.cut.iter_mut();
        owed.filter_map(|(document_id, notice)| {
            let was = std::mem::replace(notice, CutNotice::Told);
            (was == CutNotice::Owed).then_some(*document_id)
        })
        .collect()
    }

    /// The segments, oldest first, when the view does not know their order
    /// yet (`MURMURE-958`). `meta` alone orders them: a time in a message is
    /// the clock of its author. One segment needs no order.
    pub(crate) fn order_to_tell(&self) -> Option<Vec<Id<Segment>>> {
        let mut told = self.told_order.borrow_mut();
        let version = self.meta.doc.oplog_frontiers();
        if told.0 == version {
            return None;
        }
        told.0 = version;
        let entries = segment_entries(&self.meta.doc);
        let order: Vec<Id<Segment>> = entries.into_iter().map(|(id, _)| id).collect();
        if order.len() < 2 || order == told.1 {
            return None;
        }
        told.1.clone_from(&order);
        Some(order)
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

    /// The topic of a private channel and its category, as its `meta` holds
    /// them (`MURMURE-967`). A public channel reads none here: its catalogue
    /// entry holds both. So does a value no build wrote.
    pub fn placing(&self) -> ChannelPlacing {
        let channel = crate::logic::document::schema::channel(&self.meta.doc);
        ChannelPlacing {
            topic: schema::string(&channel, ChannelKey::Topic).and_then(|text| {
                ambre_core::Validated::<ambre_bus::ChannelTopic>::parse(text).ok()
            }),
            category: schema::string(&channel, ChannelKey::Category)
                .and_then(|id| Id::<ambre_core::id::Category>::parse_str(&id).ok()),
        }
    }

    /// Give a private channel its topic and its category, and return the delta
    /// of its `meta` (`MURMURE-967`). What `placing` leaves out is cleared.
    ///
    /// # Errors
    /// [`MurmureError::NotPrivate`] for any other channel: a public one is
    /// placed in the catalogue, and a direct message has no space.
    /// [`MurmureError::Crdt`] when Loro refuses a write or the export.
    /// [`MurmureError::NoSession`] before the PeerID of `meta` landed.
    pub fn place_private(
        &mut self,
        placing: &ChannelPlacing,
    ) -> Result<Payload<DeltaBytes>, MurmureError> {
        if self.channel_type() != Some(ChannelType::Private) {
            return Err(MurmureError::NotPrivate(self.channel_id));
        }
        self.write_placing(placing)
    }

    /// [`place_private`](Self::place_private), whatever the channel is.
    pub(in crate::logic) fn write_placing(
        &mut self,
        placing: &ChannelPlacing,
    ) -> Result<Payload<DeltaBytes>, MurmureError> {
        let (doc, session) = self.meta.session()?;
        let channel = crate::logic::document::schema::channel(doc);
        let topic = placing.topic.as_ref().map(|t| t.as_str().to_owned());
        let category = placing.category.map(|id| id.to_string());
        for (key, value) in [(ChannelKey::Topic, topic), (ChannelKey::Category, category)] {
            match value {
                Some(value) => channel.insert(key, value)?,
                None if channel.get(key).is_some() => channel.delete(key)?,
                None => {}
            }
        }
        session.export(doc)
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
        Ok(self.framed(document_id, loro))
    }

    /// [`snapshot`](Self::snapshot), for the relay to serve other members: it
    /// leaves out what this session wrote and the relay has not numbered.
    /// Another member would find an operation no delta carried, and report
    /// this user (`MURMURE-952`).
    ///
    /// # Errors
    /// As [`snapshot`](Self::snapshot).
    pub(crate) fn numbered_snapshot(
        &self,
        document_id: Id<Document>,
    ) -> Result<Payload<SnapshotBytes>, MurmureError> {
        let (Some(doc), Some(sequence), Some(peer)) = (
            self.doc(document_id),
            self.sequences.get(&document_id),
            self.peer(document_id),
        ) else {
            return self.snapshot(document_id);
        };
        let mut version = doc.oplog_vv();
        let held = version.get(&peer.get()).copied().unwrap_or(0);
        let numbered = sequence.relayed().get(&peer.get()).copied().unwrap_or(0);
        if held <= numbered {
            return self.snapshot(document_id);
        }
        version.set_end(loro::ID::new(peer.get(), numbered));
        let frontiers = doc.vv_to_frontiers(&version);
        let loro = Payload::<SnapshotBytes>::new(doc.export(ExportMode::snapshot_at(&frontiers))?);
        Ok(self.framed(document_id, loro))
    }

    /// `loro`, the bytes of a snapshot of `document_id`, behind the numbers this
    /// member knows of its messages.
    fn framed(
        &self,
        document_id: Id<Document>,
        loro: Payload<SnapshotBytes>,
    ) -> Payload<SnapshotBytes> {
        match self.sequences.get(&document_id) {
            Some(sequence) => sequence.frame(loro),
            None => loro,
        }
    }
}
