//! An open document: its state, the caller's role on it, and what it holds
//! while it waits for its identity or its replay.

use super::*;

/// One open document: its typed state plus this client's role on **that**
/// document (architecture).
///
/// The role gates mutating `AppCommand`s in [`LogicState::handle_app_command`].
/// This is a **UX gate only** -- it avoids offering edits the server would
/// reject; the server remains the sole authority and re-checks every write.
pub(super) struct LiveDoc {
    pub(super) state: DocState,
    /// How many deltas local persistence holds past the snapshot this session
    /// last saved. At [`DELTAS_PER_SNAPSHOT`] the next save is a snapshot.
    /// `None` until this session saved one, since a delta only makes sense on
    /// top of a snapshot. A document freshly seeded holds a root block of its
    /// own, which a replay of deltas alone would duplicate.
    pub(super) logged: Option<Count<LoggedDeltas>>,
    /// Starts `Role::Owner` because a document is materialised optimistically at
    /// `OpenDocument`, before Sync has fetched the members response. Edits route
    /// immediately, exactly as they did before this gate existed. The real role
    /// arrives on `DocumentReady` and supersedes it. A downgrade landing a beat
    /// late is harmless -- the server rejects any write we should not have made.
    pub(super) role: Role,
    /// The PeerID this session writes the document under, once Sync issued it
    /// (`AUTHOR-002`). Until then no edit is taken: an operation written under
    /// the provisional PeerID could never travel (`AUTHOR-008`).
    pub(super) identity: Option<ambre_core::PeerId>,
    /// The local restores that arrived before the identity, applied once it
    /// lands. A restore may write under the document's PeerID, and that write
    /// must be one the session can send.
    pub(super) held_restores: Vec<HeldRestore>,
    /// The edits made before the identity, applied under it once it lands
    /// (`AUTHOR-026`). None reaches the document before (`AUTHOR-029`).
    pub(super) held_edits: Vec<AppCommand>,
    /// The relay's number of each delta applied since the last snapshot, and
    /// what it carries. A snapshot check reads it (`AUTHOR-016`).
    pub(super) ledger: ambre_crdt::ledger::SeqLedger,
    /// The deltas still missing a dependency (`AUTHOR-025`).
    pub(super) waiting: waiting::Waiting,
    /// Set by `DocumentReady`: every delta the relay kept is replayed, so a
    /// delta still waiting below the ledger's contiguous end waits for ever.
    pub(super) ready: Readiness,
    /// The operations this client has seen arrive from the relay: a lower
    /// bound of what the relay holds. An operation of an earlier session
    /// past it is sent again (`AUTHOR-028`).
    pub(super) relay: loro::VersionVector,
    /// The earlier sessions of this user on the document, read back from the
    /// local store: each PeerID with the nonce it derives from.
    pub(super) earlier: Vec<(ambre_core::PeerId, FixedBytes<SessionNonce>)>,
    /// The document reopens from the local store after leaving memory, at
    /// this horizon. Sync is asked to open it once the read lands
    /// (`RESID-010`).
    pub(super) restoring: Option<Seq<Relay>>,
    /// The deltas of a replay not yet imported, oldest first, with their seq,
    /// one slice a pass (`SYNC-131`).
    pub(super) replay:
        std::collections::VecDeque<(Seq<Relay>, ambre_core::Payload<ambre_core::DeltaBytes>)>,
    /// `DocumentReady` landed while the replay was still being imported:
    /// what reads the whole replay runs after its last slice.
    pub(super) ready_held: HeldReady,
    /// The deck export still recording pages, one per pass (`toile-pdf-export`).
    /// It goes with the document: a closed board answers no file.
    pub(super) deck_export: Option<Box<deck_export::Recording>>,
    /// The deltas that wait to leave for the relay as one (`SYNC-192`).
    pub(super) window: send_window::SendWindow,
    /// The collaborators the view last heard of (`CHROME-264`), so an
    /// unchanged set is not sent again.
    pub(super) peers_told: Vec<Id<User>>,
    /// Whether the local copy of the document landed this session.
    pub(super) local: LocalCopy,
    /// Whether the page landed the document from a file and waits for its
    /// history to be kept (`AUTHOR-045`).
    pub(super) landed: Landing,
}

ambre_core::define_flag! {
    /// Whether `DocumentReady` landed for a live document.
    pub(super) enum Readiness {
        /// The relay has not said every kept delta was replayed.
        Opening,
        /// Every delta the relay kept is replayed.
        Ready,
    }

    /// Whether the local copy of a live document landed this session.
    pub(super) enum LocalCopy {
        /// No local restore has landed.
        Pending,
        /// A local restore landed: the document holds what the store kept.
        Landed,
    }

    /// Whether the page landed a live document from a file and its history
    /// waits to be kept (`AUTHOR-045`).
    pub(super) enum Landing {
        /// The page asked nothing, or the history is kept.
        Absent,
        /// The page landed it from a file, and the local copy has not landed.
        Waiting,
    }

    /// Whether a `DocumentReady` waits for the last slice of a replay.
    pub(super) enum HeldReady {
        /// No ready waits.
        Absent,
        /// A ready landed mid-replay and runs after its last slice.
        Held,
    }
}

/// What a local restore leaves behind.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Restore {
    /// Shown before the session identity, then dropped when the identity
    /// rebuilds the document (`AUTHOR-027`). Nothing of it is saved.
    Shown,
    /// Applied under the session identity, and saved like any other state.
    Kept,
}

/// A local restore held until the document has its session identity.
pub(super) struct HeldRestore {
    pub(super) snapshot: Option<ambre_core::Payload<ambre_core::SnapshotBytes>>,
    pub(super) deltas: Vec<ambre_core::Payload<ambre_core::DeltaBytes>>,
}

impl LiveDoc {
    pub(super) fn new(state: DocState) -> Self {
        Self {
            state,
            logged: None,
            role: Role::Owner,
            identity: None,
            held_restores: Vec::new(),
            held_edits: Vec::new(),
            ledger: ambre_crdt::ledger::SeqLedger::default(),
            waiting: waiting::Waiting::default(),
            ready: Readiness::Opening,
            relay: loro::VersionVector::default(),
            earlier: Vec::new(),
            restoring: None,
            replay: std::collections::VecDeque::new(),
            ready_held: HeldReady::Absent,
            deck_export: None,
            window: send_window::SendWindow::default(),
            peers_told: Vec::new(),
            local: LocalCopy::Pending,
            landed: Landing::Absent,
        }
    }

    /// Note the operations a blob from the relay carries (`AUTHOR-028`). A
    /// PeerID's bound grows only when the blob starts at or below it, so a gap
    /// the relay never received is not counted as held. A blob the engine
    /// cannot read adds nothing, which keeps the bound low.
    pub(super) fn relay_saw(&mut self, payload: ambre_core::LoroPayloadRef<'_>) {
        let Ok(meta) = loro::LoroDoc::decode_import_blob_meta(payload.as_bytes(), false) else {
            return;
        };
        for (peer, end) in meta.partial_end_vv.iter() {
            let start = meta.partial_start_vv.get(peer).copied().unwrap_or(0);
            let held = self.relay.get(peer).copied().unwrap_or(0);
            if start <= held && *end > held {
                self.relay.insert(*peer, *end);
            }
        }
    }
}

/// How many deltas a document's local log holds before the next save folds
/// them into a snapshot. A keystroke then costs a delta, not a whole export,
/// while a restore never replays more than this many.
pub(super) const DELTAS_PER_SNAPSHOT: Count<LoggedDeltas> = Count::<LoggedDeltas>::new(256);

mod logged {
    /// How many deltas a document's local log holds past its last snapshot.
    pub enum LoggedDeltas {}

    impl ambre_core::NarrowCount for LoggedDeltas {
        const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
            ambre_core::StaticKey::new("LoggedDeltas");
    }
}

pub(super) use logged::LoggedDeltas;

/// How many edits a document holds while it waits for its session identity
/// (`ambre-spec-budgets.md` section 6). The wait is one message from the Sync
/// worker, or the unlock of a session opened before it. Past the cap a new
/// edit is dropped and logged, so the ones held keep the order they were made
/// in.
pub(super) const HELD_EDITS_LIMIT: ambre_core::Count<HeldEdits> = ambre_core::Count::new(256);

/// The edits a document holds while it waits for its session identity.
pub(super) enum HeldEdits {}

impl ambre_core::NarrowCount for HeldEdits {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("HeldEdits");
}
