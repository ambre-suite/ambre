// ambre-murmure/src/logic/runtime/channels.rs
// ============================================================================
// Murmure channels: route a channel command to its engine, and a remote delta
// to the channel that holds its document. A channel is a set of documents,
// never an entry of `docs` (the Murmure engine spec).
// ============================================================================

use super::*;
use std::collections::HashMap;

use ambre_bus::{DocType, Request, SyncCommand};
use ambre_core::id::{Channel, Document, Id, Meta, Segment, Space, User};

use crate::message::MurmureCommand;
use crate::{ChangeTarget, ChannelState, MurmureError, Receipt};
use ambre_bus::ChannelActivity;
use ambre_bus::{Authored, Instant};
use ambre_bus::{Mentions, Relay, Seq, Unread};
use ambre_core::Flag as _;

/// The close of a channel's view, its copy and its reopen.
mod closing;
/// The route of a channel command to its engine.
mod command;
/// The open of a channel, from its listing to its session.
mod opening;
/// The members and watchers of an open channel.
mod presence;
/// The counts, unread marks, cues and search of the channels.
mod reading;
/// The deltas and snapshots the relay delivers.
mod remote;

/// This user's read cursor on one channel document (the Murmure unread spec).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadCursor {
    /// The relay number of the last update read.
    pub read: Seq<Relay>,
    /// Whether the document holds an update past `read`: the relay's yes or
    /// no, the one thing known of a segment this client does not hold.
    pub active: ambre_bus::Activity,
}

/// What the Logic thread keeps of a channel whose view closed. Its documents
/// are light subscriptions, and their summaries count its new messages.
#[derive(Debug)]
pub(crate) struct ClosedChannel {
    /// The channel's `meta`, whose activity may name a new segment.
    meta: Id<Meta>,
    /// The documents released at close, and the segments watched since,
    /// each a light subscription now.
    documents: Vec<Id<Document>>,
    /// The final segments not held at close, whose cursors a drop forgets.
    finals: Vec<Id<Document>>,
    /// The counts at close, `None` when they were not known then.
    base: Option<Counts>,
    /// The messages and the mentions each document's summaries counted
    /// since the close.
    counted: HashMap<Id<Document>, Counts>,
    /// The horizon of each document's copy in the local store, until a
    /// reopen asks for it.
    copies: HashMap<Id<Document>, Seq<Relay>>,
    /// The copies a reopen is reading back, each with its horizon.
    reading: HashMap<Id<Document>, Seq<Relay>>,
}

/// Every document of an open channel that may carry a read cursor: those it
/// holds, and its final segments.
pub(crate) fn cursored_documents(channel: &ChannelState) -> Vec<Id<Document>> {
    let mut documents = channel.document_ids();
    for segment in channel.final_segments() {
        if !documents.contains(&segment.document_id()) {
            documents.push(segment.document_id());
        }
    }
    documents
}

/// Notes a payload that an opening did not keep. Each caller asks
/// `expects` first, so a refusal means the two answers disagree. A debug
/// trace records it, and nothing else changes.
fn trace_receipt(document_id: Id<Document>, receipt: Receipt) {
    if receipt == Receipt::NotExpected {
        tracing::debug!("Logic: an opening did not expect a payload of {document_id}");
    }
}

/// The open of `document_id`, a document of the channel whose `meta` is
/// `meta`. The caller reads `meta` from the sealed state of the channel, so
/// the log and the links of that `meta` vouch for the key (`SYNC-229`).
pub(crate) fn open_in_channel(meta: Id<Meta>, document_id: Id<Document>) -> SyncCommand {
    SyncCommand::OpenDocument {
        document_id,
        doc_type: DocType::Murmure,
        meta: Some(meta),
    }
}

/// The document a change of a message of `segment` writes. A locked one may
/// first ask the Sync worker to fetch its amendments, or to create them
/// (the Murmure messages spec).
fn change_ask(
    channel: &mut ChannelState,
    channel_id: Id<Channel>,
    segment: Id<Segment>,
    now: Instant<Authored>,
) -> Result<(Id<Document>, Option<SyncCommand>), MurmureError> {
    Ok(match channel.change_target(segment, now)? {
        ChangeTarget::Write(id) => (id, None),
        ChangeTarget::Open(id) => (id, Some(open_in_channel(channel.meta_id(), id))),
        ChangeTarget::Create(id) => (
            id,
            Some(SyncCommand::CreateAmendments {
                channel_id,
                meta: channel.meta_id(),
                segment,
                amendments: id,
            }),
        ),
    })
}

impl ClosedChannel {
    /// A channel this session never opened, counted from its light
    /// subscriptions (the Murmure notifications spec). Nothing is known of
    /// its count, and no copy of it is in the local store.
    pub(crate) fn watched(meta: Id<Meta>, documents: Vec<Id<Document>>) -> Self {
        Self {
            meta,
            documents,
            finals: Vec::new(),
            base: None,
            counted: HashMap::new(),
            copies: HashMap::new(),
            reading: HashMap::new(),
        }
    }

    /// Whether the channel held `document_id` at close.
    pub(crate) fn holds(&self, document_id: Id<Document>) -> bool {
        self.documents.contains(&document_id)
    }

    /// The channel's `meta`.
    pub(crate) fn meta(&self) -> Id<Meta> {
        self.meta
    }

    /// Count a document the channel did not hold at close, a segment
    /// opened since (the Murmure unread spec). Returns whether it is new.
    pub(crate) fn watch(&mut self, document_id: Id<Document>) -> bool {
        if self.holds(document_id) {
            return false;
        }
        self.documents.push(document_id);
        true
    }

    /// Every document whose read cursor the channel may carry.
    pub(crate) fn cursored(&self) -> Vec<Id<Document>> {
        self.documents.iter().chain(&self.finals).copied().collect()
    }

    /// The channel's mark: the count at close plus the messages counted
    /// since, and the mentions of its threads not held. With no count at
    /// close, a counted message or mention marks it active, and none leaves
    /// the mark the view holds: `None`.
    pub(crate) fn mark(
        &self,
        channel_id: Id<Channel>,
        threads: ambre_core::Count<Mentions>,
    ) -> Option<ChannelActivity> {
        let since = self
            .counted
            .values()
            .fold(Counts::default(), Counts::plus)
            .with_mentions(threads);
        match self.base {
            Some(base) => Some(base.plus(&since).activity(channel_id)),
            None => (!since.unread.is_zero()
                || since.mentions != ambre_core::Count::<Mentions>::ZERO)
                .then_some(ChannelActivity {
                    channel_id,
                    active: ambre_bus::Activity::Active,
                    unread: None,
                    mentions: None,
                }),
        }
    }
}

/// The new messages of a channel, and those of them that mention this user.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    unread: ambre_core::Count<Unread>,
    mentions: ambre_core::Count<Mentions>,
}

impl Counts {
    fn plus(self, other: &Self) -> Self {
        Self {
            unread: self.unread.plus(other.unread),
            mentions: self.mentions.plus(other.mentions),
        }
    }

    /// The same counts, with the mentions of the threads not held.
    fn with_mentions(self, mentions: ambre_core::Count<Mentions>) -> Self {
        self.plus(&Self {
            unread: ambre_core::Count::<Unread>::default(),
            mentions,
        })
    }

    /// The mark these counts give the channel. A mention in a thread marks
    /// it with no unread message in its segments.
    fn activity(self, channel_id: Id<Channel>) -> ChannelActivity {
        ChannelActivity {
            channel_id,
            active: ambre_bus::Activity::from_bool(
                !self.unread.is_zero() || self.mentions != ambre_core::Count::<Mentions>::ZERO,
            ),
            unread: Some(self.unread),
            mentions: Some(self.mentions),
        }
    }
}

/// A command that writes a channel or a space document, held until that
/// document may be written (`AUTHOR-026`).
#[derive(Debug)]
pub enum HeldCommand {
    /// A command of an open channel.
    Channel(Id<Channel>, MurmureCommand),
    /// A command of an open space.
    Space(Id<Space>, crate::message::SpaceCommand),
    /// An invite into a direct message, held until its notice can be
    /// written (the Murmure channels spec).
    Invite(Seq<Request>, ambre_bus::RestCommand),
}

/// The counts of an open channel, `None` when a part of them is unknown
/// (the Murmure unread spec). Unknown is a held segment with no cursor yet,
/// or a final segment not loaded that may hold unread messages. The
/// mentions are read off the marks, never off a summary (the Murmure
/// mentions spec).
fn counts_of(
    channel: &ChannelState,
    cursors: &HashMap<Id<Document>, ReadCursor>,
    me: Id<User>,
) -> Option<Counts> {
    let held = channel.held_segments();
    let mut count = Counts::default();
    for segment in &held {
        let cursor = cursors.get(&segment.document_id())?;
        let counted = channel.counts(*segment, cursor.read, me).ok()?;
        count = count.plus(&Counts {
            unread: counted.unread,
            mentions: counted.mentions,
        });
    }
    // A held thread counts its mentions alone, from its cursor or from its
    // start (the Murmure threads spec).
    for thread in channel.held_threads() {
        let read = cursors
            .get(&thread)
            .map_or(Seq::<Relay>::ZERO, |cursor| cursor.read);
        count = count.with_mentions(channel.thread_mentions(thread, read, me).ok()?);
    }
    let unknown_final = channel
        .final_segments()
        .into_iter()
        .filter(|segment| !held.contains(segment))
        .any(|segment| {
            cursors
                .get(&segment.document_id())
                .is_none_or(|c| c.active == ambre_bus::Activity::Active)
        });
    (!unknown_final).then_some(count)
}
