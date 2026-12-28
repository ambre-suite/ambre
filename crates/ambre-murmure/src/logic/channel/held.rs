//! A document an open channel holds, with its session, and what a document
//! created here is founded with.

use super::records::push_segment_entry;
use crate::logic::document::schema::{self, ChannelKey, ChannelType, DocumentKind, SegmentState};
use crate::logic::error::MurmureError;
use crate::logic::session::Session;
use ambre_bus::{Authored, Instant, Messages};
use ambre_core::Count;
use ambre_core::id::{Channel, Document, Id, Message, Segment};
use loro::LoroDoc;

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
