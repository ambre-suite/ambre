//! The writes to local persistence the Main thread performs for the Logic
//! thread.

use super::*;

/// One write to local persistence, which the Main thread performs.
///
/// Logic makes it with the plaintext of the document: a [`SnapshotBytes`]
/// and a [`DeltaBytes`]. The store receives it as a [`SealedWrite`], whose
/// rows the Sync worker sealed (`RESID-025`). One variant never holds both.
///
/// [`SnapshotBytes`]: ambre_core::SnapshotBytes
/// [`DeltaBytes`]: ambre_core::DeltaBytes
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersistWrite<
    S = ambre_core::Payload<ambre_core::SnapshotBytes>,
    D = ambre_core::Payload<ambre_core::DeltaBytes>,
> {
    /// The whole document. It replaces the stored one and every delta logged
    /// since, which it holds.
    Snapshot(S),
    /// A change appended to the document's log, imported after the snapshot on
    /// restore.
    Delta(D),
    /// A session's PeerID and the nonce it derives from, kept so a later
    /// open sends what the session left unsent (`AUTHOR-028`).
    Session {
        peer: ambre_core::PeerId,
        nonce: FixedBytes<SessionNonce>,
    },
    /// An earlier session whose operations the relay holds: nothing of it is
    /// left to send.
    ForgetSession { peer: ambre_core::PeerId },
    /// Not a write: the document left memory and reopens. The Main thread
    /// reads it back and answers with a `RestoreLocalSnapshot`, empty when
    /// the store holds nothing (`RESID-010`, `RESID-012`).
    ReadBack { doc_type: DocType },
    /// Not a write: a view shows the document, so its copy never leaves the
    /// local store (`RESID-003`).
    Shown,
    /// Not a write: the document's view closed, so its copy may leave the
    /// local store once the relay holds every change (`RESID-008`).
    Hidden,
    /// Not a write: the relay holds every change of the document, so its
    /// copy is one the relay can serve again (`RESID-019`).
    Sent,
    /// Not a write: the copy leaves the store whole, and the ledger stops
    /// counting it. A channel whose log roots outside its space left it, so
    /// no later open finds it (`SYNC-233`).
    Erase,
    /// The inviter an open of the document proved, kept for the sessions
    /// after (`SYNC-238`). A row outside the copy: no eviction reaches it.
    KeepInviter(FixedBytes<ambre_core::InviterPin>),
    /// Not a write of the document, which is the settings: the inviters the
    /// account holds and this session has not handed over yet (`SYNC-433`).
    /// The first one comes once the replay of the relay is in, empty or not.
    /// The Main thread keeps each pin the device lacks, and answers
    /// [`ambre_bus::LogicCommand::AccountInviters`].
    AccountInviters(Vec<(Id<Document>, FixedBytes<ambre_core::InviterPin>)>),
    /// The settings document of the signed-in user is this one: the device
    /// keeps its name for the sessions after (`SETTINGS-031`). A row outside
    /// the copy, which holds no setting: no eviction or sign-out reaches it.
    KeepSettings,
    /// Where the membership log of the document stood when the Sync worker
    /// last accepted a key of it, kept for the sessions after (`SYNC-290`).
    /// The document is the log's own, the `meta` of a channel. A row
    /// outside the copy, which a later one replaces: no eviction reaches it.
    KeepLog(ambre_bus::KeptLog),
    /// Not a write: the interface language changed. The page reloads once
    /// every write queued before this one landed, so the copy it reopens
    /// holds the change (`SETTINGS-048`).
    Reload,
    /// Not a write: the Main thread answers [`LogicCommand::Stored`] once
    /// every write queued before this one landed, or one of the document's
    /// was lost (`BUS-048`). A create waits on it before the launcher opens
    /// the document (`BUS-047`).
    Ack,
}

/// A [`PersistWrite`] as the store receives it: its snapshot or delta is a
/// row the Sync worker sealed.
///
/// Written out at its uses, the type fails `clippy::type_complexity`.
pub type SealedWrite = PersistWrite<
    ambre_core::Payload<ambre_core::SealedRowBytes>,
    ambre_core::Payload<ambre_core::SealedRowBytes>,
>;

impl<S, D> PersistWrite<S, D> {
    /// Whether it writes to the store, rather than read it back or tell the
    /// store's ledger what the document is.
    #[must_use]
    pub fn is_write(&self) -> bool {
        matches!(
            self,
            Self::Snapshot(_) | Self::Delta(_) | Self::Session { .. } | Self::ForgetSession { .. }
        )
    }
}
