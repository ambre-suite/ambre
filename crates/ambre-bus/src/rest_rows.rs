//! The rows of the local store, as the service plane names them. Each says
//! where a row sits, which record it is, and the tag that keys it.

use ambre_core::id::{Document, Id, User};
use serde::{Deserialize, Serialize};

use crate::rest_values::DraftKey;

/// Where a row sits in the local store. Its seal is bound to it, so a row
/// moved to another place stops opening (`ambre-spec-residency.md` section 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RowPlace {
    /// A snapshot or a delta of this document. The seal binds which one, so
    /// a snapshot row served as a delta stops opening (`RESID-033`).
    Document(Id<Document>, DocumentRow),
    /// The draft the store keeps under this key: the tag of the draft's
    /// own key, so the row key names no channel (`RESID-036`).
    Draft(DraftKey),
    /// A record of the store under its row key: the tag of the document,
    /// the contact or the user it belongs to. The plaintext names that
    /// identifier, so no row key has to (`RESID-036`).
    Record(RecordRow, ambre_core::FixedBytes<ambre_core::RowTag>),
}

/// Which record of the local store a sealed row is. The seal binds the
/// kind, so a pin served as an inviter does not open (`RESID-038`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RecordRow {
    /// What the store's ledger knows of one document (`RESID-008`).
    Ledger,
    /// The inviter an open of one document proved (`SYNC-238`).
    Inviter,
    /// Where the log of one document stood (`SYNC-290`).
    KeptLog,
    /// The keys pinned for one contact (`ambre-spec-key-verification.md`).
    Pin,
    /// The settings document of the user (`SETTINGS-031`).
    Settings,
    /// One earlier session of this user on one document: its PeerID and
    /// its nonce (`AUTHOR-028`, `RESID-044`).
    Session,
}

/// What a tag of the local store names (`RESID-035`). The store keys each
/// row by these tags, so a row key names no user, document or contact.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RowLabel {
    /// The database of the user of the session.
    User,
    /// The rows of this document.
    Document(Id<Document>),
    /// The pin of this contact.
    Contact(Id<User>),
    /// The draft the composer keeps under this key, which names a channel
    /// and a thread.
    Draft(DraftKey),
    /// One session of this user on this document, under this PeerID. A
    /// PeerID is a lasting pseudonym, so no row key holds it (`RESID-044`).
    Session(Id<Document>, ambre_core::PeerId),
}

/// Which row of a document's copy a sealed row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DocumentRow {
    /// The snapshot of the copy.
    Snapshot,
    /// One delta past the snapshot.
    Delta,
}

/// One row of the local store, as the store holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedRow {
    pub place: RowPlace,
    pub sealed: ambre_core::Payload<ambre_core::SealedRowBytes>,
}
