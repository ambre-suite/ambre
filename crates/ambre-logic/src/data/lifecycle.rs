//! The life of a document on the data plane: its restore from the local copy,
//! its creation, its seed, and the session it adopts.

use super::*;

impl LogicState {
    /// Import a locally persisted snapshot and the deltas logged after it, and
    /// forward the resulting viewport events to the UI. Local-only: never
    /// forwarded to Sync, and never checked for authorship, since this client
    /// wrote or accepted every byte of it.
    ///
    /// A [`Restore::Shown`] restore is never saved back: the session identity
    /// replaces the state it built (`AUTHOR-027`).
    ///
    /// Returns `false` when the snapshot was refused, so a reopen fetches the
    /// document from the relay instead (`RESID-012`).
    pub(crate) fn restore_local(
        &mut self,
        document_id: Id<Document>,
        snapshot: Option<ambre_core::Payload<ambre_core::SnapshotBytes>>,
        deltas: Vec<ambre_core::Payload<ambre_core::DeltaBytes>>,
        restore: Restore,
    ) -> bool {
        let Some(doc) = self.docs.get_mut(&document_id).map(|d| &mut d.state) else {
            return false;
        };
        let mut refused = None;
        // A snapshot import is the same operation whichever engine owns the
        // document, and it is a full-state read. The schema gate runs inside
        // `DocState::import_snapshot` before any container is used
        // (`SCHEMA-006`). A refused document leaves the state alone
        // (`SCHEMA-012`), and the page says so unless the relay serves one this
        // build reads. A restore that silently does nothing is indistinguishable from
        // a document that never existed.
        let mut events: Vec<AppEvent> = match snapshot.map(|s| doc.import_snapshot(&s)) {
            Some(Ok(events)) => events,
            Some(Err(e)) => {
                tracing::warn!("Logic: doc {document_id} refused its snapshot: {e}");
                refused = Some(e.refusal());
                Vec::new()
            }
            None => Vec::new(),
        };
        // The deltas logged since the snapshot, imported the way a relay's
        // replay is. The log is folded into a snapshot at once, so the next
        // restore reads one row.
        if refused.is_none() && !deltas.is_empty() {
            events.extend(doc.apply_remote_batch(&deltas));
            if restore != Restore::Shown {
                self.owe_snapshot(document_id);
            }
        }
        for event in events {
            if restore == Restore::Again
                && matches!(
                    event,
                    AppEvent::Prose(ambre_prose::message::ProseEvent::TextChanged { .. })
                )
            {
                continue;
            }
            self.tell_view(document_id, UiEvent::Viewport { document_id, event });
        }
        if let Some(refusal) = refused {
            self.copy_refused(document_id, refusal);
        }
        self.owe_layout(document_id);
        refused.is_none()
    }

    /// Hold the reader's personal dictionary, and hand it to every open
    /// Prose document. The next spelling pass of each runs at once
    /// (`SETTINGS-071`; the Prose spell-check spec, the personal dictionary).
    pub(crate) fn adopt_dictionary(&mut self, dictionary: &ambre_client_core::PersonalDictionary) {
        if self.personal_dictionary == *dictionary {
            return;
        }
        self.personal_dictionary = dictionary.clone();
        let prose: Vec<Id<Document>> = self
            .docs
            .iter_mut()
            .filter(|(_, doc)| matches!(doc.state, DocState::Prose(_)))
            .map(|(id, doc)| {
                doc.state.set_personal_dictionary(dictionary);
                *id
            })
            .collect();
        for document_id in prose {
            self.flush_prose_media(document_id);
        }
    }

    /// Hold what the punctuation the reader types becomes, and hand it to every
    /// open Prose document. The next layout of each tells its view
    /// (`SETTINGS-082`).
    pub(crate) fn adopt_punctuation(&mut self, punctuation: ambre_client_core::TypedPunctuation) {
        if self.punctuation == punctuation {
            return;
        }
        self.punctuation = punctuation;
        let open: Vec<Id<Document>> = self
            .docs
            .iter_mut()
            .map(|(id, doc)| {
                doc.state.set_typed_punctuation(punctuation);
                *id
            })
            .collect();
        for document_id in open {
            self.owe_layout(document_id);
        }
    }

    /// Add the misspelled word at `range` of a Prose document to the
    /// reader's personal dictionary. It is one change of the settings, and
    /// nothing is written into the document (`SETTINGS-071`). A range that
    /// names no misspelled word now adds nothing.
    pub(crate) fn add_to_dictionary(
        &mut self,
        document_id: Id<Document>,
        block_id: ambre_prose::message::BlockId,
        range: ambre_core::index::Span<ambre_prose::message::DocChar>,
    ) {
        let Some(DocState::Prose(state)) = self.docs.get(&document_id).map(|d| &d.state) else {
            return;
        };
        let Some(word) = state.misspelled_word(block_id, range) else {
            return;
        };
        // The documents follow at once, before the settings document opens
        // too, as the view shows a held change (`SETTINGS-063`).
        let mut dictionary = self.personal_dictionary.clone();
        if dictionary.insert(word.clone()).is_ok() {
            self.change_setting(ambre_client_core::SettingChange::DictionaryAdd(word));
            self.adopt_dictionary(&dictionary);
        }
    }

    /// Hold the reader's own locale and convention, and hand them to every
    /// open document, which repaints under them (`LOCALE-015`). Nothing is
    /// sent to Sync (`LOCALE-017`).
    pub(crate) fn set_reader_locale(&mut self, reader: ambre_client_core::ReaderLocale) {
        self.reader_locale = reader;
        let open: Vec<Id<Document>> = self
            .docs
            .iter()
            .filter(|(_, doc)| matches!(doc.state, DocState::Trame(_)))
            .map(|(id, _)| *id)
            .collect();
        // A Prose document checks its spelling in the reader's language when
        // it names none, so it is answered again under it.
        let prose: Vec<Id<Document>> = self
            .docs
            .iter_mut()
            .filter(|(_, doc)| matches!(doc.state, DocState::Prose(_)))
            .map(|(id, doc)| {
                doc.state.set_reader_locale(&self.reader_locale);
                *id
            })
            .collect();
        for document_id in prose {
            self.owe_layout(document_id);
        }
        for document_id in open {
            let command = AppCommand::Trame(ambre_trame::TrameCommand::SetReaderLocale {
                reader: self.reader_locale.clone(),
            });
            self.handle_app_command(document_id, command);
        }
    }

    /// Write the creator's locale into a document this reader created, once,
    /// as its first edit (`LOCALE-019`). The seed is no resolution: every
    /// later read takes the register (`LOCALE-012`).
    pub(crate) fn seed_locale(&mut self, document_id: Id<Document>) {
        let Some(locale) = self.locale_seeds.remove(&document_id) else {
            return;
        };
        let Some(doc) = self.docs.get(&document_id) else {
            return;
        };
        let command = doc.state.locale_command(locale);
        self.handle_app_command(document_id, command);
    }

    /// Create a document of `doc_type` for the launcher (`BUS-047`). The id
    /// is minted here, so this client is the creator. The creator's locale
    /// (`LOCALE-019`) and the defaults of a new document wait for the
    /// session identity (the Prose page rendering spec). They then form the
    /// first state. No relay row is asked for: the first send creates it, so
    /// a create works offline.
    pub(crate) fn create_document(&mut self, doc_type: DocType) {
        let document_id = Id::<Document>::mint();
        let Some(state) = self.fresh_state(document_id, doc_type) else {
            self.send_to_ui(UiEvent::CreateFailed { doc_type });
            return;
        };
        self.docs.insert(document_id, crate::LiveDoc::new(state));
        self.creating
            .insert(document_id, crate::Creation::Opening(doc_type));
        if !self.reader_locale.own.is_none() {
            self.locale_seeds
                .insert(document_id, self.reader_locale.own.clone());
        }
        self.seed_locale(document_id);
        self.seed_new_document(document_id);
        self.send_to_sync(SyncCommand::OpenDocument {
            document_id,
            doc_type,
            meta: None,
        });
    }

    /// Take in a file that landed as `document_id` (`DOCFILE-024`). The store
    /// holds its payload already. A Prose document is opened once here, so
    /// its review is claimed under the session identity. No other kind claims
    /// anything, so its page opens at once.
    pub(crate) fn land_file(
        &mut self,
        document_id: Id<Document>,
        doc_type: DocType,
        payload: ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) {
        let state = match doc_type {
            DocType::Prose => self.fresh_state(document_id, doc_type),
            _ => None,
        };
        let Some(state) = state else {
            self.send_to_ui(UiEvent::Created {
                document_id,
                doc_type,
            });
            return;
        };
        let mut doc = crate::LiveDoc::new(state);
        doc.held_restores.push(crate::live_doc::HeldRestore {
            snapshot: Some(payload),
            deltas: Vec::new(),
        });
        self.docs.insert(document_id, doc);
        self.creating
            .insert(document_id, crate::Creation::Landing(doc_type));
        self.send_to_sync(SyncCommand::OpenDocument {
            document_id,
            doc_type,
            meta: None,
        });
    }

    /// Import the payload of a file under its session identity, and claim its
    /// review. No delta carries the claim, as none carries the rest of the file.
    /// So the session is not kept as one that owes a send (`AUTHOR-028`).
    ///
    /// A payload this build refuses leaves the stored copy as the file wrote
    /// it: the page opens on it and names the refusal.
    fn claim_landed(
        &mut self,
        document_id: Id<Document>,
        doc_type: DocType,
        peer: ambre_core::PeerId,
        entry: ambre_core::PeerEntry,
    ) {
        let claimed = self.docs.get_mut(&document_id).is_some_and(|doc| {
            let payload = std::mem::take(&mut doc.held_restores)
                .into_iter()
                .find_map(|held| held.snapshot);
            doc.state.adopt_session(peer, entry)
                && payload.is_some_and(|payload| doc.state.import_snapshot(&payload).is_ok())
        });
        if claimed && let Some(doc) = self.docs.get_mut(&document_id) {
            doc.identity = Some(peer);
            doc.state.claim_landed_review();
            return;
        }
        self.creating.remove(&document_id);
        self.docs.remove(&document_id);
        self.send_to_sync(SyncCommand::CloseDocument { document_id });
        self.send_to_ui(UiEvent::Created {
            document_id,
            doc_type,
        });
    }

    /// Store the first state of a document the launcher asked for, once its
    /// session identity wrote it (`BUS-047`). The document leaves memory
    /// whole, and the store answers once the copy landed (`BUS-048`).
    pub(crate) fn store_created(&mut self, document_id: Id<Document>) {
        let Some(&(crate::Creation::Opening(doc_type) | crate::Creation::Landing(doc_type))) =
            self.creating.get(&document_id)
        else {
            return;
        };
        self.creating
            .insert(document_id, crate::Creation::Storing(doc_type));
        self.evict(document_id);
        self.send_to_persist(document_id, PersistWrite::Ack);
    }

    /// The store answered for the first state of a created document: the
    /// launcher opens it, or shows the failure and opens nothing (`BUS-048`).
    pub(crate) fn created(&mut self, document_id: Id<Document>, outcome: ambre_bus::StoreOutcome) {
        // An answer before the first state left is no answer for it.
        let Some(&crate::Creation::Storing(doc_type)) = self.creating.get(&document_id) else {
            return;
        };
        self.creating.remove(&document_id);
        self.send_to_ui(match outcome {
            ambre_bus::StoreOutcome::Landed => UiEvent::Created {
                document_id,
                doc_type,
            },
            ambre_bus::StoreOutcome::Lost => UiEvent::CreateFailed { doc_type },
        });
    }

    /// Write the text defaults of a new document into a document this client
    /// created, as an ordinary edit (the Prose page rendering spec). The
    /// launcher's create path alone asks for it. Like the locale seed, the
    /// edit waits for the identity.
    pub(crate) fn seed_new_document(&mut self, document_id: Id<Document>) {
        let Some(command) = self
            .docs
            .get(&document_id)
            .and_then(|doc| doc.state.new_document_command())
        else {
            return;
        };
        self.handle_app_command(document_id, command);
    }

    /// A new state for a document of `doc_type`, seeded with what the session
    /// already knows: the user, the display name and the faces.
    pub(crate) fn fresh_state(
        &self,
        document_id: Id<Document>,
        doc_type: DocType,
    ) -> Option<DocState> {
        let mut state = DocState::new(doc_type)?;
        self.seed_state(&mut state, document_id);
        Some(state)
    }

    /// Seed `state`, which shows `document_id`, with what the session knows.
    pub(crate) fn seed_state(&self, state: &mut DocState, document_id: Id<Document>) {
        if let DocState::Prose(state) = state {
            state.set_document_id(document_id);
        }
        // Seed the identity if the session is already authenticated; otherwise
        // the later `SessionReady` sweep covers this state.
        if let Some(user_id) = self.my_user_id {
            state.set_user_id(user_id);
        }
        if let Some(name) = &self.my_display_name {
            state.set_display_name(name);
        }
        // The faces that already arrived, so a document opened after boot
        // measures on the same set as one opened before it. A sealed measuring
        // context holds nothing until this runs.
        state.load_faces(self.faces.faces());
        // The reader's convention, so the first viewport reads under it.
        state.set_reader_locale(&self.reader_locale);
        state.set_personal_dictionary(&self.personal_dictionary);
        state.set_typed_punctuation(self.punctuation);
    }

    /// Write the document under the session identity Sync issued
    /// (`AUTHOR-002`), then apply the local restores that waited for it.
    ///
    /// A restore shown before the identity may have written under the
    /// provisional PeerID, and such an operation never travels (`AUTHOR-008`).
    /// The document is then rebuilt from a fresh state, and the restores run
    /// again under the identity (`AUTHOR-027`). Sync issues the identity before
    /// it fetches anything, so the rebuild drops nothing from the relay.
    ///
    /// The PeerID and its nonce are saved before any operation written under
    /// them, so a later open can send what this session leaves unsent
    /// (`AUTHOR-028`).
    ///
    /// The same identity issued twice is nothing new: the document reopened
    /// in the same session, and its unsent cursor stays where it is.
    pub(crate) fn adopt_session(
        &mut self,
        document_id: Id<Document>,
        peer: ambre_core::PeerId,
        entry: ambre_core::PeerEntry,
        nonce: FixedBytes<SessionNonce>,
    ) {
        let Some(doc) = self.docs.get(&document_id) else {
            // A channel or a space document is no entry of `docs`.
            return self.murmure_session(document_id, peer, entry);
        };
        if doc.identity == Some(peer) {
            return;
        }
        if let Some(&crate::Creation::Landing(doc_type)) = self.creating.get(&document_id) {
            return self.claim_landed(document_id, doc_type, peer, entry);
        }
        let rebuilt = if doc.held_restores.is_empty() {
            None
        } else {
            self.fresh_state(document_id, doc.state.doc_type())
        };
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        let former = rebuilt.map(|mut state| {
            state.follow_view(&doc.state);
            std::mem::replace(&mut doc.state, state)
        });
        if !doc.state.adopt_session(peer, entry) {
            return;
        }
        doc.identity = Some(peer);
        let held = std::mem::take(&mut doc.held_restores);
        let edits = std::mem::take(&mut doc.held_edits);
        self.send_to_persist(document_id, PersistWrite::Session { peer, nonce });
        for restore in held {
            self.restore_local(
                document_id,
                restore.snapshot,
                restore.deltas,
                Restore::Again,
            );
        }
        // The rebuilt document holds the text the view shows, so the view goes
        // on from what it applied (`AUTHOR-053`).
        if let (Some(mut former), Some(doc)) = (former, self.docs.get_mut(&document_id)) {
            doc.state.take_view_of(&mut former);
        }
        // The edits made before the identity, in the order they were made, on
        // top of the restored document (`AUTHOR-026`).
        self.replay_held(document_id, edits);
        self.send_unsent(document_id);
    }

    /// Take in the earlier sessions the local store kept for a document, and
    /// send what they left unsent once the relay's replay is done.
    pub(crate) fn note_earlier_sessions(
        &mut self,
        document_id: Id<Document>,
        sessions: Vec<(ambre_core::PeerId, FixedBytes<SessionNonce>)>,
    ) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        for (peer, nonce) in sessions {
            if !doc.earlier.iter().any(|(p, _)| *p == peer) {
                doc.earlier.push((peer, nonce));
            }
        }
        self.send_unsent(document_id);
    }

    /// Send, for each earlier session, the operations it wrote past what the
    /// relay is known to hold, sealed with that session's nonce
    /// (`AUTHOR-028`). A session the relay holds whole is forgotten.
    ///
    /// Runs once the relay's replay is done, since only then is its lower
    /// bound worth reading. An operation sent twice is harmless: an import
    /// skips what the document already holds.
    pub(crate) fn send_unsent(&mut self, document_id: Id<Document>) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        // A role that may not write sends nothing: every peer refuses what
        // it would send, and each open would send it again (`AUTHOR-042`,
        // audit `W432`).
        if doc.ready == Readiness::Opening
            || doc.identity.is_none()
            || !doc.held_restores.is_empty()
            || doc.edits() == Edits::Refused
        {
            return;
        }
        let held = doc.state.crdt().oplog_vv();
        let mut sends = Vec::new();
        let mut forgotten = Vec::new();
        for (peer, nonce) in std::mem::take(&mut doc.earlier) {
            if Some(peer) == doc.identity {
                continue;
            }
            let end = held.get(&peer.get()).copied().unwrap_or(0);
            let start = doc.relay.get(&peer.get()).copied().unwrap_or(0);
            if end <= start {
                forgotten.push(peer);
                continue;
            }
            let span = loro::IdSpan::new(peer.get(), start, end);
            match crate::delta_cut::cut(doc.state.crdt(), span) {
                Ok(deltas) => sends.extend(deltas.into_iter().map(|delta| (delta, nonce))),
                Err(e) => tracing::warn!(
                    "Logic: doc {document_id} could not export an earlier session's edits: {e}"
                ),
            }
        }
        for (payload, nonce) in sends {
            self.send_to_sync(SyncCommand::SendUnsent {
                document_id,
                payload,
                nonce,
            });
        }
        for peer in forgotten {
            self.send_to_persist(document_id, PersistWrite::ForgetSession { peer });
        }
    }
}
