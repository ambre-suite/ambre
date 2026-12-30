// ambre-logic/src/residency.rs
// ============================================================================
// Which documents the Logic thread holds (`ambre-spec-residency.md`).
//
// A document stays in memory while a view shows it. When the view closes, the
// document reaches the local store, leaves memory, and Sync keeps a light
// subscription for it. A reopen reads the local copy back and resumes after
// the horizon it holds.
// ============================================================================

use super::*;

use ambre_bus::sync_warning::SyncWarningCode;
use ambre_bus::{Sending, TrashState};
use ambre_core::activity::ActivityCounters;

/// What a refused open says of the document, when the refusal is about the
/// trash: it waits there, or it is erased.
pub(crate) fn trash_state(code: ambre_core::RefusalCode) -> Option<TrashState> {
    match code {
        ambre_core::RefusalCode::InTrash => Some(TrashState::InTrash),
        ambre_core::RefusalCode::NotFound => Some(TrashState::Erased),
        _ => None,
    }
}

impl LogicState {
    /// The view of a document closed: the document reaches the local store,
    /// then leaves memory (`RESID-001`, `RESID-006`).
    ///
    /// A document with no session identity yet holds a restore that was only
    /// shown, which is never saved (`AUTHOR-027`). It closes the way it did
    /// before residency: Sync drops it whole, and the next open fetches it.
    pub(crate) fn evict(&mut self, document_id: Id<Document>) {
        if self.is_version(document_id) {
            return self.forget_version(document_id);
        }
        self.drop_version(document_id);
        // A running import lands whole first, so the save never holds half of
        // it (`ARCH-031`).
        self.settle_import(document_id);
        let Some(doc) = self.docs.get(&document_id) else {
            return;
        };
        let restoring = doc.restoring;
        let keeps_identity = doc.identity.is_some();
        let horizon = doc.ledger.contiguous_end();
        let readable = doc.standing == Standing::Readable;
        // The local copy is the whole document, whatever the log held: the
        // reopen starts from it (`RESID-006`). A reopen still reading the
        // store back holds nothing worth saving over it.
        if keeps_identity && restoring.is_none() {
            self.owe_snapshot(document_id);
        }
        self.answer_document(document_id, crate::AnswerFor::Closing);
        // No view shows it now: its copy may leave the store once the relay
        // holds every change (`RESID-008`, `RESID-019`).
        self.send_to_persist(document_id, PersistWrite::Hidden);
        self.docs.remove(&document_id);
        // A response arriving after close has no engine to feed, and must not
        // forward to the UI as a stray API event (`toile-media`).
        self.rest_routes.retain(|_, d| *d != document_id);
        self.forget_pending_seals(Some(document_id));
        match (restoring, keeps_identity) {
            // Sync still holds the light subscription the reopen never took.
            (Some(horizon), _) => {
                self.evicted.insert(document_id, horizon);
            }
            // It holds no horizon of its own: the reopen reads the copy of the
            // device and the relay from the first delta (`RESID-053`).
            (None, true) if !readable => {
                self.evicted.insert(document_id, Seq::<Relay>::new(0));
                self.send_to_sync(SyncCommand::CloseDocument { document_id });
            }
            (None, true) => {
                self.evicted.insert(document_id, horizon);
                self.send_to_sync(SyncCommand::ReleaseDocument {
                    document_id,
                    applied_seq: horizon,
                });
            }
            (None, false) => self.send_to_sync(SyncCommand::CloseDocument { document_id }),
        }
    }

    /// Reads `document_id` again from the relay, as no copy of it existed
    /// (`SYNC-300`). Its state holds a delta past the cap of a revoke, which
    /// no merge takes out. So the state and the local copy go, and the open
    /// starts over: the relay replays every delta, and Sync refuses those
    /// past the cap. A document this thread does not hold reads nothing.
    pub(crate) fn reread(&mut self, document_id: Id<Document>) {
        let Some(doc_type) = self.docs.get(&document_id).map(|doc| doc.state.doc_type()) else {
            return;
        };
        self.settle_import(document_id);
        self.docs.remove(&document_id);
        self.evicted.remove(&document_id);
        self.rest_routes.retain(|_, d| *d != document_id);
        self.forget_pending_seals(Some(document_id));
        self.send_to_persist(document_id, PersistWrite::Erase);
        self.send_to_sync(SyncCommand::CloseDocument { document_id });
        self.handle_logic_command(LogicCommand::OpenDocument {
            document_id,
            doc_type,
        });
    }

    /// The relay said what became of `document_id` (`SYNC-387`). A document
    /// in the trash takes no edit from here on (`RESID-046`). It sends none of
    /// what waits, which the local store holds already (`RESID-048`).
    ///
    /// A restore starts the open over from that copy, as a reopen does. So
    /// what this device never sent goes out under the session that wrote it
    /// (`RESID-047`, `AUTHOR-028`).
    pub(crate) fn document_trash(&mut self, document_id: Id<Document>, state: TrashState) {
        self.channel_trash(document_id, state);
        if state != TrashState::Restored {
            self.document_lost(document_id);
        } else {
            self.reopen_from_copy(document_id);
        }
        self.send_to_ui(UiEvent::DocumentTrash { document_id, state });
    }

    /// The role of this client on an open document changed (`SYNC-377`).
    ///
    /// Sync sends nothing more of a document the relay refused an edit of,
    /// until it reopens (`SYNC-156`). So a right to write told after a refusal
    /// reopens the document first, and the page hears of it once the document
    /// is ready (`BUS-053`).
    pub(crate) fn role_changed(&mut self, document_id: Id<Document>, role: ambre_core::Role) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        doc.role = role;
        let stopped = doc.sending == Sending::Stopped;
        let events = doc.state.set_own_role(role);
        self.tell_app(document_id, events);
        if stopped && role.can_write_document() {
            self.reopening.insert(document_id);
            self.reopen_from_copy(document_id);
            return;
        }
        if stopped {
            self.tell_sending(document_id);
        }
        let role = self.docs.get(&document_id).map_or(role, LiveDoc::told_role);
        self.send_to_ui(UiEvent::DocumentRole { document_id, role });
    }

    /// Whether the edits of `document_id` leave turned (`BUS-070`). A document
    /// whose edits stopped takes no more of them (`BUS-071`). What the user
    /// wrote stays on the device, and leaves at the next open (`AUTHOR-028`).
    pub(crate) fn sending_changed(&mut self, document_id: Id<Document>, sending: Sending) {
        // No page shows the settings document, and a later start sends what it
        // kept (`SETTINGS-035`).
        if self.is_settings(document_id) {
            return;
        }
        if sending == Sending::Stopped {
            self.drop_sends(document_id);
        }
        let Some(doc) = self.docs.get_mut(&document_id) else {
            // A channel or a space is no entry of `docs`. A document that left
            // memory says nothing: it sends what it kept when it opens.
            if !self.evicted.contains_key(&document_id) {
                self.send_to_ui(UiEvent::Sending {
                    document_id,
                    sending,
                    role: ambre_core::Role::Editor,
                });
            }
            return;
        };
        doc.sending = sending;
        // Why goes first: the role that falls with it then says nothing more.
        self.tell_sending(document_id);
        if sending == Sending::Stopped
            && let Some(role) = self.docs.get(&document_id).map(LiveDoc::told_role)
        {
            self.send_to_ui(UiEvent::DocumentRole { document_id, role });
        }
    }

    /// Tells the page whether the edits of an open document leave, with the
    /// role the relay gives their author.
    pub(crate) fn tell_sending(&mut self, document_id: Id<Document>) {
        if let Some(doc) = self.docs.get(&document_id) {
            let (sending, role) = (doc.sending, doc.role);
            self.send_to_ui(UiEvent::Sending {
                document_id,
                sending,
                role,
            });
        }
    }

    /// The page opens `document_id` afresh, and Sync sends its edits again.
    pub(crate) fn opened_afresh(&mut self, document_id: Id<Document>) {
        if let Some(doc) = self.docs.get_mut(&document_id) {
            doc.sending = Sending::Flows;
        }
    }

    /// The document is ready. A right given back that had to wait for the
    /// open is told now (`BUS-053`).
    pub(crate) fn tell_regained(&mut self, document_id: Id<Document>, role: ambre_core::Role) {
        if !self.reopening.remove(&document_id) {
            return;
        }
        if role.can_write_document() {
            self.send_to_ui(UiEvent::DocumentRole { document_id, role });
        }
    }

    /// Starts the open of `document_id` over from the local copy, as a reopen
    /// does. What this device never sent goes out under the session that wrote
    /// it (`RESID-047`, `AUTHOR-028`).
    pub(crate) fn reopen_from_copy(&mut self, document_id: Id<Document>) {
        if let Some(doc_type) = self.docs.get(&document_id).map(|doc| doc.state.doc_type()) {
            self.settle_import(document_id);
            self.drop_sends(document_id);
            // What the last pass owes the store lands before the read.
            self.answer_document(document_id, crate::AnswerFor::Closing);
            self.docs.remove(&document_id);
            self.rest_routes.retain(|_, d| *d != document_id);
            self.forget_pending_seals(Some(document_id));
            // An open the trash refused left a session in Sync. The reopen
            // draws a new one, since only an earlier session sends again.
            self.send_to_sync(SyncCommand::CloseDocument { document_id });
            // From the first delta: the relay may hold what this device
            // never read.
            self.evicted.insert(document_id, Seq::<Relay>::new(0));
            self.handle_logic_command(LogicCommand::OpenDocument {
                document_id,
                doc_type,
            });
        }
    }

    /// The relay takes no more write of `document_id` from this user: it is in
    /// the trash, or they were removed from it (`RESID-046`, `RESID-050`).
    /// What waits stays in the local store, and none of it is sent.
    pub(crate) fn document_lost(&mut self, document_id: Id<Document>) {
        self.end_uploads(document_id);
        self.settle_import(document_id);
        let _ = self.duplicate_lost(document_id, ambre_bus::DuplicateFailure::Unreadable);
        self.drop_sends(document_id);
        if let Some(doc) = self.docs.get_mut(&document_id) {
            doc.role = ambre_core::Role::Viewer;
        }
    }

    /// Ends each request a document in the trash still waits on, as a refusal
    /// of the relay does. An answer that lands later finds nothing waiting, so
    /// it writes no picture into the document (`RESID-049`).
    fn end_uploads(&mut self, document_id: Id<Document>) {
        let waiting: Vec<_> = self
            .rest_routes
            .iter()
            .filter(|(_, owner)| **owner == document_id)
            .map(|(id, _)| *id)
            .collect();
        for id in waiting {
            self.route_service_error(
                document_id,
                id,
                ambre_bus::ApiFailure::refused(ambre_core::RefusalCode::InTrash),
            );
        }
    }

    /// Reopens a document that left memory: the Main thread reads its local
    /// copy back, and Sync opens once it lands (`RESID-010`). Returns `false`
    /// for a document that never left.
    pub(crate) fn reopen_evicted(&mut self, document_id: Id<Document>, doc_type: DocType) -> bool {
        if self.docs.contains_key(&document_id) {
            return false;
        }
        let Some(horizon) = self.evicted.remove(&document_id) else {
            return false;
        };
        let Some(state) = self.fresh_state(document_id, doc_type) else {
            self.evicted.insert(document_id, horizon);
            return false;
        };
        let mut doc = LiveDoc::new(state);
        doc.restoring = Some(horizon);
        self.docs.insert(document_id, doc);
        self.send_to_persist(document_id, PersistWrite::ReadBack { doc_type });
        self.owe_layout(document_id);
        true
    }

    /// Take a local copy that lands after its document closed (`RESID-052`).
    /// Hands back the one that lands in time.
    ///
    /// The copy read at boot is older than the one the close wrote over it.
    /// It would bring the document back without its last changes, which the
    /// relay never sends again. It may hold a change no other copy has, so it
    /// joins the newer one, in the store or in the reopen that reads it.
    pub(crate) fn take_late_copy(
        &mut self,
        document_id: Id<Document>,
        doc_type: DocType,
        read: ambre_bus::CopyRead,
        copy: HeldRestore,
    ) -> Option<HeldRestore> {
        if self.evicted.contains_key(&document_id) {
            if read == ambre_bus::CopyRead::AtBoot
                && let Some(delta) = self.whole_delta(document_id, doc_type, &copy)
            {
                self.send_to_persist(document_id, PersistWrite::Delta(delta));
            }
            return None;
        }
        if read == ambre_bus::CopyRead::AtBoot
            && let Some(doc) = self.docs.get_mut(&document_id)
            && doc.restoring.is_some()
        {
            doc.held_restores.push(copy);
            return None;
        }
        Some(copy)
    }

    /// The document `copy` holds, apart from any open one. `None` for a copy
    /// that does not open.
    pub(crate) fn state_of(
        &self,
        document_id: Id<Document>,
        doc_type: DocType,
        copy: &HeldRestore,
    ) -> Option<DocState> {
        let mut state = self.fresh_state(document_id, doc_type)?;
        if let Some(snapshot) = &copy.snapshot {
            state.import_snapshot(snapshot).ok()?;
        }
        state.apply_remote_batch(&copy.deltas);
        Some(state)
    }

    /// Every change `copy` holds, as one delta. `None` for a copy that does
    /// not open.
    fn whole_delta(
        &self,
        document_id: Id<Document>,
        doc_type: DocType,
        copy: &HeldRestore,
    ) -> Option<ambre_core::Payload<ambre_core::DeltaBytes>> {
        let state = self.state_of(document_id, doc_type, copy)?;
        let nothing = loro::VersionVector::default();
        let all = loro::ExportMode::updates(&nothing);
        state.crdt().export(all).ok().map(ambre_core::Payload::new)
    }

    /// The local copy of a reopened document landed (`RESID-010`). An empty
    /// or refused copy is fetched from the relay instead (`RESID-012`).
    ///
    /// The badge goes back to nothing: the document now holds its own counts
    /// (`RESID-011`).
    pub(crate) fn reopen_from_store(
        &mut self,
        document_id: Id<Document>,
        doc_type: DocType,
        horizon: Seq<Relay>,
        restored: HeldRestore,
        sessions: Vec<(ambre_core::PeerId, FixedBytes<SessionNonce>)>,
    ) {
        let HeldRestore { snapshot, deltas } = restored;
        let held = snapshot.is_some() || !deltas.is_empty();
        // An older copy that landed first joins this one (`RESID-052`).
        let early = self
            .docs
            .get(&document_id)
            .map(|doc| doc.held_restores.clone())
            .unwrap_or_default();
        if let Some(doc) = self.docs.get_mut(&document_id) {
            doc.held_restores.push(HeldRestore {
                snapshot: snapshot.clone(),
                deltas: deltas.clone(),
            });
        }
        let opened = held && self.restore_local(document_id, snapshot, deltas, Restore::Shown);
        if opened {
            if let Some(doc) = self.docs.get_mut(&document_id) {
                let base = doc.state.crdt().oplog_vv();
                doc.ledger.reset(horizon, base);
            }
            self.note_earlier_sessions(document_id, sessions);
        } else {
            tracing::warn!("Logic: doc {document_id} has no usable local copy, fetching it");
            if let (Some(mut state), Some(doc)) = (
                self.fresh_state(document_id, doc_type),
                self.docs.get_mut(&document_id),
            ) {
                state.follow_view(&doc.state);
                state.take_view_of(&mut doc.state);
                doc.state = state;
                doc.held_restores.clone_from(&early);
            }
            // Dropping the light subscription makes the open a full one.
            self.send_to_sync(SyncCommand::CloseDocument { document_id });
        }
        for copy in early {
            self.restore_local(document_id, copy.snapshot, copy.deltas, Restore::Shown);
        }
        self.send_to_sync(SyncCommand::OpenDocument {
            document_id,
            doc_type,
            meta: None,
        });
        self.send_to_ui(UiEvent::Activity {
            document_id,
            counters: ActivityCounters::default(),
        });
    }

    /// Sync turned the document light: the relay holds every change of it
    /// (`RESID-019`). A change the store refused is now on the relay, so it
    /// no longer pauses editing (`RESID-018`).
    pub(crate) fn store_sent(&mut self, document_id: Id<Document>) {
        self.send_to_persist(document_id, PersistWrite::Sent);
        self.store_full(document_id, ambre_bus::StoreRoom::Free);
    }

    /// The browser refuses, or takes again, an unsent change of a document
    /// (`RESID-018`). The user is warned once, as editing pauses.
    pub(crate) fn store_full(&mut self, document_id: Id<Document>, room: ambre_bus::StoreRoom) {
        if room == ambre_bus::StoreRoom::Free {
            if self.store_full.remove(&document_id) && self.store_full.is_empty() {
                tracing::info!("Logic: the local store takes changes again, editing resumes");
            }
            return;
        }
        let paused = !self.store_full.is_empty();
        self.store_full.insert(document_id);
        if !paused {
            self.send_to_ui(UiEvent::SyncWarning {
                document_id,
                code: SyncWarningCode::LocalStoreFull,
            });
        }
    }

    /// Whether local edits pause: an unsent change cannot be stored, and an
    /// edit taken now could be lost with it (`RESID-018`).
    pub(crate) fn edits_paused(&self) -> bool {
        !self.store_full.is_empty()
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "residency_tests.rs"]
mod tests;
