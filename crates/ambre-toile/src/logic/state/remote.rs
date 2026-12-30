//! The remote apply paths and the persistence of the board: updates,
//! snapshots and the schema version.

use ambre_core::schema::SchemaError;
use loro::ExportMode;

use super::ToileState;
use crate::logic::command::{ToileError, ToileEvent};
use crate::logic::document::schema;

impl ToileState {
    // -- remote / persistence --------------------------------------------

    /// Apply a remote delta, refresh the derived caches it touched
    /// (`TOILE-092`), and return the display events to repaint. A remote
    /// import is never re-broadcast.
    pub fn apply_remote(
        &mut self,
        update: &ambre_core::Payload<ambre_core::DeltaBytes>,
    ) -> Vec<ToileEvent> {
        self.import_remote(update.into())
    }

    /// A snapshot the relay serves, merged once the schema gate passed it
    /// (`SCHEMA-006`). A newer document is refused, an older one is migrated,
    /// and a refusal leaves this one as it was (`SCHEMA-012`).
    ///
    /// # Errors
    /// Every refusal of the schema gate.
    pub fn apply_served_snapshot(
        &mut self,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) -> Result<Vec<ToileEvent>, SchemaError> {
        let payload = schema::gate(payload)?;
        Ok(self.apply_remote_snapshot(&payload))
    }

    /// Merge a snapshot of this build the way [`apply_remote`](Self::apply_remote)
    /// merges a delta. It runs no schema gate: a snapshot of the relay goes
    /// through [`apply_served_snapshot`](Self::apply_served_snapshot).
    pub fn apply_remote_snapshot(
        &mut self,
        snapshot: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) -> Vec<ToileEvent> {
        self.import_remote(snapshot.into())
    }

    /// The events that draw this board whole, and write nothing: the
    /// viewport, the board and deck changes every panel re-reads on, and the
    /// undo state. A view that lost an event takes them in place of what it
    /// missed (`ambre-spec-message-bus.md`, `BUS-042`).
    #[must_use]
    pub fn whole_state(&self) -> Vec<ToileEvent> {
        vec![
            self.viewport_event(),
            ToileEvent::BoardChanged,
            ToileEvent::DeckChanged,
            self.undo_state_event(),
        ]
    }

    /// The tail of [`apply_remote`](Self::apply_remote): `doc.import` reads a
    /// delta and a snapshot alike.
    fn import_remote(&mut self, payload: ambre_core::LoroPayloadRef<'_>) -> Vec<ToileEvent> {
        let deck_before = self.slide_order();
        let notes_before = self.active_notes();
        let dangling_before = self.dangling_connectors();
        self.forget_touched();
        if let Err(e) = self.doc.import(payload.as_bytes()) {
            tracing::warn!("Toile: remote import failed: {e}");
            return vec![ToileEvent::Error(ToileError::RemoteImportFailed)];
        }
        self.absorb_imported();
        let threads = self.threads_changed();
        self.refresh_caches();
        let mut events = vec![self.viewport_event(), ToileEvent::BoardChanged];
        events.extend(self.deck_change(&deck_before));
        events.extend(self.notes_change(&notes_before));
        events.extend(self.newly_dangling(&dangling_before));
        events.extend(self.arrows_gone());
        events.extend(threads);
        // A delta can carry a register this build cannot decode just as a
        // snapshot can, and the user deserves the same word (`SCHEMA-003`).
        events.extend(self.undecodable_notice());
        events
    }

    /// Apply a batch of remote deltas (a server history replay on open) as one
    /// `import` sweep plus a single cache refresh. The UI therefore repaints
    /// once instead of once per delta. Mirrors
    /// [`apply_remote`](Self::apply_remote) but amortizes the derived-cache
    /// refresh over the whole batch. A delta that fails to import is skipped,
    /// and the batch then reports the failure instead of answering success
    /// (`TOILE-215`).
    pub fn apply_remote_batch(
        &mut self,
        updates: &[ambre_core::Payload<ambre_core::DeltaBytes>],
    ) -> Vec<ToileEvent> {
        if updates.is_empty() {
            return Vec::new();
        }
        let deck_before = self.slide_order();
        let notes_before = self.active_notes();
        let dangling_before = self.dangling_connectors();
        let mut any_ok = false;
        let mut any_failed = false;
        self.forget_touched();
        for update in updates {
            match self.doc.import(update.as_bytes()) {
                Ok(_) => any_ok = true,
                Err(e) => {
                    tracing::warn!("Toile: remote batch import failed: {e}");
                    any_failed = true;
                }
            }
        }
        if !any_ok {
            return vec![ToileEvent::Error(ToileError::RemoteImportFailed)];
        }
        self.absorb_imported();
        let threads = self.threads_changed();
        self.refresh_caches();
        let mut events = vec![self.viewport_event(), ToileEvent::BoardChanged];
        events.extend(self.deck_change(&deck_before));
        events.extend(self.notes_change(&notes_before));
        events.extend(self.newly_dangling(&dangling_before));
        events.extend(self.arrows_gone());
        events.extend(threads);
        if any_failed {
            events.push(ToileEvent::Error(ToileError::RemoteImportFailed));
        }
        events.extend(self.undecodable_notice());
        events
    }

    /// The CRDT document, read-only. A snapshot check compares its history
    /// with a peer's snapshot and never writes (`AUTHOR-018`).
    #[must_use]
    pub fn crdt(&self) -> &loro::LoroDoc {
        &self.doc
    }

    /// The signers of the deltas the board accepted (`AUTHOR-040`).
    #[must_use]
    pub fn signers(&self) -> &ambre_crdt::authored::Signers {
        &self.signers
    }

    /// Record the signer of an accepted delta, before its import runs
    /// (`AUTHOR-040`).
    pub fn admit_signer(
        &mut self,
        peer: ambre_core::PeerId,
        user: Option<ambre_core::id::Id<ambre_core::id::User>>,
        nonce: ambre_core::FixedBytes<ambre_core::SessionNonce>,
    ) {
        self.signers.admit(peer, user, nonce);
    }

    /// The resolution of each PeerID of the board to its user
    /// (`AUTHOR-039`).
    pub(crate) fn binder(&self) -> ambre_crdt::authored::Binder<'_> {
        ambre_crdt::authored::Binder::new(
            &self.doc,
            self.my_user_id,
            &self.signers,
            &self.container_writers,
        )
    }

    /// The version of the board's document: equal on two calls only when no
    /// change reached the board between them.
    #[cfg(feature = "pdf")]
    pub(crate) fn frontiers(&self) -> loro::Frontiers {
        self.doc.state_frontiers()
    }

    /// A private copy of the board as it stood at `at`, every cache built, or
    /// `None` when the history no longer reaches `at`. A deck export reads its
    /// pages from it once the live board has moved on (`TOILE-IO-133`). The
    /// copy shares nothing with the board, and nothing writes to it.
    #[cfg(feature = "pdf")]
    pub(crate) fn frozen_at(&self, at: &loro::Frontiers) -> Option<Self> {
        let mut frozen = Self::assemble(self.doc.fork_at(at).ok()?);
        frozen.rebuild_caches();
        Some(frozen)
    }

    /// Full CRDT snapshot for local persistence / compaction / SnapshotNeeded.
    pub fn export_snapshot(&self) -> ambre_core::Payload<ambre_core::SnapshotBytes> {
        ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            self.doc.export(ExportMode::Snapshot).unwrap_or_default(),
        )
    }

    /// Import a full CRDT snapshot (local restore, or a fixture loaded through
    /// the production importer) and return the display events the UI needs.
    ///
    /// The counterpart of [`export_snapshot`](Self::export_snapshot), and the
    /// Toile half of `DocState::import_snapshot`. **Production code, ungated**
    /// (`FIXTURE-007`): the enum method dispatches here for the Toile variant.
    /// Putting this behind the `fixtures` feature would make an ordinary client
    /// build fail to compile and take Toile's local restore with it.
    ///
    /// Loro's `import` ingests snapshots and incremental updates alike, so this
    /// is [`apply_remote`](Self::apply_remote)'s body under a name a loader can
    /// address uniformly across apps. That is the whole reason it exists:
    /// `TrameState::import_snapshot` already spelled it that way, `ToileState`
    /// spelled it `apply_remote`, and a loader cannot dispatch on two names.
    ///
    /// The export cursor moves past what arrived, as after any import
    /// (`TOILE-245`). A delta that carried the restored operations would hold
    /// those of other sessions, and every member refuses it whole. What an
    /// earlier session left unsent leaves under its own PeerID instead
    /// (`AUTHOR-028`).
    ///
    /// # Errors
    /// Every failure of the schema gate.
    ///
    /// * A board a newer client wrote (`SCHEMA-008`).
    /// * A migration the registry cannot run.
    /// * Bytes the CRDT engine refuses.
    ///
    /// On any of them the board keeps what it held (`SCHEMA-012`). The gate
    /// reads the payload in a scratch document precisely so a refusal costs the
    /// caller nothing.
    pub fn import_snapshot(
        &mut self,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) -> Result<Vec<ToileEvent>, SchemaError> {
        // Before the caller touches a single container (`SCHEMA-006`). What
        // comes back is the payload itself at the current version, or a migrated
        // snapshot.
        let payload = schema::gate(payload)?;
        self.import_gated(&payload)
    }

    /// Take in a snapshot the schema gate passed.
    pub(super) fn import_gated(
        &mut self,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) -> Result<Vec<ToileEvent>, SchemaError> {
        let deck_before = self.slide_order();
        let notes_before = self.active_notes();
        let dangling_before = self.dangling_connectors();
        if let Err(e) = self.doc.import(payload.as_bytes()) {
            tracing::warn!("Toile: snapshot import failed: {e}");
            return Err(SchemaError::PayloadRejected);
        }
        self.absorb_imported();
        self.rebuild_caches();
        let mut events = vec![self.viewport_event(), ToileEvent::BoardChanged];
        events.extend(self.deck_change(&deck_before));
        events.extend(self.notes_change(&notes_before));
        events.extend(self.newly_dangling(&dangling_before));
        events.extend(self.arrows_gone());
        events.extend(self.undecodable_notice());
        Ok(events)
    }

    /// The schema version this board carries (`SCHEMA-004`), for a report rather
    /// than for a decision. The fixture manifest records the version of its own
    /// artefact.
    ///
    /// A register this build cannot read comes back as
    /// [`SCHEMA_VERSION_ABSENT`](ambre_core::schema::SCHEMA_VERSION_ABSENT)
    /// here. Every path that *decides* anything goes through `schema::gate`,
    /// which refuses it instead (`SCHEMA-013`). A caller reaches this one on a
    /// document it just generated, where the case cannot arise.
    #[must_use]
    pub fn schema_version(&self) -> ambre_core::Version<ambre_core::schema::Schema> {
        schema::read_version(&self.doc).unwrap_or(ambre_core::schema::SCHEMA_VERSION_ABSENT)
    }

    /// Record that the decoder refused a register (`SCHEMA-003`).
    ///
    /// An **empty** register is not a failure: an element with no style carries
    /// no bytes, and that decodes to the default by design. Only a non-empty
    /// blob the decoder refuses is a record this build cannot read.
    pub(crate) fn note_undecodable(&self, bytes: &[u8]) {
        if !bytes.is_empty() {
            self.note_unread();
        }
    }

    /// Note a stored value this build cannot read.
    pub(crate) fn note_unread(&self) {
        self.undecodable.set(true);
    }

    /// Drain the flag into the one event that carries it to the user, or nothing
    /// when every register read cleanly (`SCHEMA-003`).
    ///
    /// Drained rather than read, so the notice reaches the user once per import
    /// instead of once per repaint.
    pub(super) fn undecodable_notice(&mut self) -> Option<ToileEvent> {
        self.undecodable
            .replace(false)
            .then_some(ToileEvent::UndecodableRecords)
    }
}
