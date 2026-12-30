//! Per-document state: one variant per application document type, and the
//! checks of who wrote a delta.

use super::*;
use ambre_core::{ContentHash, Validated};

/// Per-document state, one variant per application document type.
///
/// A closed sum mirroring [`AppCommand`] / [`AppEvent`]. The dispatcher matches
/// the `(DocState, AppCommand)` pair to route a typed command to the right
/// document model: no trait object, no downcast.
///
/// `pub` since `ambre-spec-fixtures.md`: the fixture loader hands one back and
/// the round-trip belt of quantifies over its variants, neither of which a
/// crate-private enum allows.
pub enum DocState {
    // Boxed, because the per-document states differ widely in size (a
    // `TrameState` is several KB, a `ToileState` far smaller). A bare enum
    // would size every slot to the largest variant. One heap indirection per
    // open document is negligible and keeps the registry entry pointer-sized.
    Trame(Box<TrameState>),
    Toile(Box<ToileState>),
    Prose(Box<ProseState>),
    // Future: Murmure(MurmureState), ...
}

/// The variant, never the contents. Neither `TrameState` nor `ToileState` is
/// `Debug`. Both hold a whole `LoroDoc`, and printing one would dump a document
/// into a log line, which the zero-knowledge posture rules out. What a caller
/// actually wants here is which engine it is holding, which is what an error
/// message (`FixtureError`, the dispatcher's mismatch warning) needs.
impl std::fmt::Debug for DocState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DocState::{:?}", self.doc_type())
    }
}

/// The events of a workbook, as its view takes them.
fn app_events(events: Vec<ambre_trame::TrameEvent>) -> Vec<AppEvent> {
    events.into_iter().map(AppEvent::Trame).collect()
}

impl DocState {
    /// The users with a session open on the document, sorted by id, as its
    /// presence knows them (`CHROME-264`).
    pub(super) fn live_peers(&self) -> Vec<Id<User>> {
        let mut peers = match self {
            DocState::Trame(state) => state.live_peers(),
            DocState::Toile(state) => state.live_peers(),
            DocState::Prose(state) => state.live_peers(),
        };
        ambre_core::order::sort_by_id(&mut peers, |peer| *peer);
        peers
    }

    /// Build the state for a freshly-opened document of `doc_type`.
    ///
    /// Returns `None` for document types whose logic is not yet implemented.
    pub fn new(doc_type: DocType) -> Option<Self> {
        match doc_type {
            DocType::Trame => Some(DocState::Trame(Box::new(TrameState::new()))),
            DocType::Toile => Some(DocState::Toile(Box::new(ToileState::new()))),
            // `None` when the CRDT engine refused the scaffolding: the document
            // is not opened rather than opened empty (`PROSE-027`).
            DocType::Prose => ProseState::new().map(|state| DocState::Prose(Box::new(state))),
            // The settings document is held by `settings::SettingsDoc`, and no
            // view shows it (`ambre-spec-user-settings.md`).
            DocType::Settings => None,
            DocType::Murmure => {
                tracing::warn!(
                    "Logic: no state implemented for {:?}, document will not render",
                    doc_type
                );
                None
            }
        }
    }

    /// The document's `doc_type`, recovered from the live variant. The inverse of
    /// [`new`](Self::new), and what the fixture driver writes into a manifest.
    pub fn doc_type(&self) -> DocType {
        match self {
            DocState::Trame(_) => DocType::Trame,
            DocState::Toile(_) => DocType::Toile,
            DocState::Prose(_) => DocType::Prose,
        }
    }

    /// Load a full Loro snapshot into this state, returning the display events
    /// the app emits.
    ///
    /// **Production code, ungated** (`FIXTURE-007`): `ambre-logic` ships to wasm,
    /// and this is the enum-level entry point a local restore goes through. Its
    /// Toile arm is why `ToileState::import_snapshot` is ungated too -- gating
    /// that would make an ordinary client build fail to compile here.
    ///
    /// Lifted to the enum because a loader cannot address two engines that spell
    /// the same operation differently (`TrameState::import_snapshot` versus, up
    /// to this phase, `ToileState::apply_remote`).
    ///
    /// # Errors
    /// The schema gate's verdict, unchanged (`ambre-spec-schema-version.md`). It
    /// is a document written by a newer client, a migration the owning
    /// application cannot run, or bytes the CRDT engine refuses. On any of them
    /// the state is untouched (`SCHEMA-012`). That is why this is a `Result` and
    /// not an event. A caller that ignored it would carry on with a document it
    /// never loaded.
    pub fn import_snapshot(
        &mut self,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) -> Result<Vec<AppEvent>, SchemaError> {
        match self {
            DocState::Trame(state) => Ok(state
                .import_snapshot(payload)?
                .into_iter()
                .map(AppEvent::Trame)
                .collect()),
            DocState::Toile(state) => Ok(state
                .import_snapshot(payload)?
                .into_iter()
                .map(AppEvent::Toile)
                .collect()),
            DocState::Prose(state) => Ok(state
                .import_snapshot(payload)?
                .into_iter()
                .map(AppEvent::Prose)
                .collect()),
        }
    }

    /// Merge what the relay sent, a delta as it is and a snapshot once the
    /// schema gate passed it, and answer the display events (`SCHEMA-006`).
    ///
    /// # Errors
    /// Every refusal of the schema gate. The state is then untouched
    /// (`SCHEMA-012`).
    pub(super) fn merge_remote(
        &mut self,
        payload: ambre_core::LoroPayloadRef<'_>,
    ) -> Result<Vec<AppEvent>, SchemaError> {
        use ambre_core::LoroPayloadRef::{Delta, Snapshot};
        Ok(match self {
            DocState::Trame(state) => app_events(match payload {
                Delta(delta) => state.apply_remote(delta),
                Snapshot(snapshot) => state.apply_served_snapshot(snapshot)?,
            }),
            DocState::Toile(state) => match payload {
                Delta(delta) => state.apply_remote(delta),
                Snapshot(snapshot) => state.apply_served_snapshot(snapshot)?,
            }
            .into_iter()
            .map(AppEvent::Toile)
            .collect(),
            DocState::Prose(state) => match payload {
                Delta(delta) => state.apply_remote(delta),
                Snapshot(snapshot) => state.apply_served_snapshot(snapshot)?,
            }
            .into_iter()
            .map(AppEvent::Prose)
            .collect(),
        })
    }

    /// Import a batch of deltas, whichever application owns the document, and
    /// answer its display events.
    pub fn apply_remote_batch(
        &mut self,
        payloads: &[ambre_core::Payload<ambre_core::DeltaBytes>],
    ) -> Vec<AppEvent> {
        match self {
            DocState::Trame(state) => state
                .apply_remote_batch(payloads)
                .into_iter()
                .map(AppEvent::Trame)
                .collect(),
            DocState::Toile(state) => state
                .apply_remote_batch(payloads)
                .into_iter()
                .map(AppEvent::Toile)
                .collect(),
            DocState::Prose(state) => state
                .apply_remote_batch(payloads)
                .into_iter()
                .map(AppEvent::Prose)
                .collect(),
        }
    }

    /// The schema version this document carries (`SCHEMA-004`), whichever
    /// application owns it. Each declares its own number, so the value is only
    /// comparable against that application's own current version.
    #[must_use]
    pub fn schema_version(&self) -> ambre_core::Version<ambre_core::Schema> {
        match self {
            DocState::Trame(state) => state.schema_version(),
            DocState::Toile(state) => state.schema_version(),
            DocState::Prose(state) => state.schema_version(),
        }
    }

    /// The whole document as a native `.ambre` file, as the display event the
    /// owning application surfaces (`DOCFILE-001`, `DOCFILE-007`).
    ///
    /// Minted here for the same reason as [`refusal_event`](Self::refusal_event).
    /// The container is one for every application, and the event that carries its
    /// bytes to the browser is each application's own. `document_id` comes from
    /// the registry that keyed this state -- the engine does not know its own
    /// identity, and the header needs it.
    ///
    /// The file name is a constant per application, like every other export in
    /// the suite (`board.svg`, `deck.pdf`). The document's own name is encrypted
    /// and lives on the Sync thread, which this one cannot read (`ZK-001`).
    pub(super) fn ambre_file_event(&self, document_id: Id<Document>) -> AppEvent {
        match self.ambre_file_bytes(document_id) {
            Some((filename, data)) => self
                .export_complete_event(filename, data.into_role::<ambre_client_core::FileBytes>()),
            // A document the engine could not read becomes no file
            // (`TOILE-IO-069`). The user is told instead.
            None => self.export_failed_event(ambre_core::StopCause::DocumentUnreadable),
        }
    }

    /// The file name and the plaintext container behind
    /// [`ambre_file_event`](Self::ambre_file_event), apart from the event.
    ///
    /// The sealed export needs exactly these two, and needs them *before*
    /// there is an event to carry them. The bytes travel to the Sync worker and
    /// come back changed, while the name waits here (`DOCFILE-014`).
    /// `None` when the engine could not read the document: no file is written
    /// at all (`TOILE-IO-069`).
    pub(super) fn ambre_file_bytes(
        &self,
        document_id: Id<Document>,
    ) -> Option<(
        ambre_client_core::ExportFilename,
        ambre_core::Payload<ambre_core::PlaintextContainer>,
    )> {
        let (stem, plaintext) = match self {
            DocState::Trame(state) => ("workbook", state.export_ambre_plaintext(document_id)?),
            DocState::Toile(state) => ("board", state.export_ambre_plaintext(document_id)?),
            DocState::Prose(state) => ("document", state.export_ambre_plaintext(document_id)?),
        };
        let filename = ambre_client_core::ExportFilename::named(
            stem,
            ambre_client_core::ExportExtension::Ambre,
        );
        Some((filename, plaintext))
    }

    /// A finished native export, as the shared display event the owning
    /// application surfaces (`INTEROP-001`). The bytes are whatever the caller
    /// has: a plaintext container, or the sealed one the Sync worker returned.
    /// The surface downloads either the same way, and never tells them apart.
    pub(super) fn export_complete_event(
        &self,
        filename: ambre_client_core::ExportFilename,
        data: ambre_core::Payload<ambre_client_core::FileBytes>,
    ) -> AppEvent {
        let file = ambre_bus::interop::ExportedFile {
            filename,
            media_type: ambre_core::MediaType::from("application/octet-stream"),
            data,
        };

        match self {
            DocState::Trame(_) => AppEvent::Trame(ambre_trame::message::TrameEvent::Interop(
                ambre_bus::interop::InteropAnswer::ExportReady {
                    file,
                    report: ambre_bus::interop::ConversionReport::new(
                        ambre_bus::interop::Direction::Export,
                        ambre_bus::interop::FileFormat::Ambre,
                    ),
                },
            )),
            DocState::Toile(_) => AppEvent::Toile(ambre_toile::message::ToileEvent::Interop(
                ambre_bus::interop::InteropAnswer::ExportReady {
                    file,
                    report: ambre_bus::interop::ConversionReport::new(
                        ambre_bus::interop::Direction::Export,
                        ambre_bus::interop::FileFormat::Ambre,
                    ),
                },
            )),
            DocState::Prose(_) => AppEvent::Prose(ambre_prose::message::ProseEvent::Interop(
                ambre_bus::interop::InteropAnswer::ExportReady {
                    file,
                    report: ambre_bus::interop::ConversionReport::new(
                        ambre_bus::interop::Direction::Export,
                        ambre_bus::interop::FileFormat::Ambre,
                    ),
                },
            )),
        }
    }

    /// An export that produced no file, as the shared display event the owning
    /// application surfaces (`INTEROP-011`).
    pub(super) fn export_failed_event(&self, cause: ambre_core::StopCause) -> AppEvent {
        let error = ambre_bus::interop::InteropError::Stopped(cause);
        let direction = ambre_bus::interop::Direction::Export;
        match self {
            DocState::Trame(_) => AppEvent::Trame(ambre_trame::message::TrameEvent::Interop(
                ambre_bus::interop::InteropAnswer::failed(direction, error),
            )),
            DocState::Toile(_) => AppEvent::Toile(ambre_toile::message::ToileEvent::Interop(
                ambre_bus::interop::InteropAnswer::failed(direction, error),
            )),
            DocState::Prose(_) => AppEvent::Prose(ambre_prose::message::ProseEvent::Interop(
                ambre_bus::interop::InteropAnswer::failed(direction, error),
            )),
        }
    }

    /// Export this state's full Loro snapshot.
    ///
    /// **Production code, ungated** (`FIXTURE-007`), and the other half of the
    /// round trip asserts on every variant.
    /// `LogicState::export_covered_snapshot` cannot serve that belt: it takes a
    /// `Id<Document>` and needs a live registry entry, where the belt quantifies
    /// over a bare `DocState`.
    pub fn export_snapshot(&self) -> ambre_core::Payload<ambre_core::SnapshotBytes> {
        match self {
            DocState::Trame(state) => state.export_snapshot(),
            DocState::Toile(state) => state.export_snapshot(),
            DocState::Prose(state) => state.export_snapshot(),
        }
    }

    /// Take out of this state what no reader shows, before a copy reads it
    /// (`DUP-002`). `signers` binds its review. A board hides nothing, and its
    /// comments stay behind.
    pub fn clean_for_copy(&mut self, signers: ambre_crdt::authored::Signers) {
        match self {
            DocState::Trame(state) => state.clean_for_copy(signers),
            DocState::Toile(_) => {}
            DocState::Prose(state) => state.clean_for_copy(signers),
        }
    }

    /// The address of each picture the document shows, in one order.
    pub fn picture_addresses(&self) -> Vec<Validated<ContentHash>> {
        match self {
            DocState::Trame(state) => state.picture_addresses(),
            DocState::Toile(state) => state.picture_addresses(),
            DocState::Prose(state) => state.picture_addresses(),
        }
    }

    /// The document `payload` holds, in a state no peer writes: a snapshot, or
    /// the state of an old version, which carries no history.
    ///
    /// # Errors
    /// Bytes this build cannot read, or a document a newer one wrote.
    pub fn over(
        doc_type: DocType,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) -> Result<Self, SchemaError> {
        match doc_type {
            DocType::Trame => TrameState::over(payload).map(|state| Self::Trame(Box::new(state))),
            DocType::Toile => ToileState::over(payload).map(|state| Self::Toile(Box::new(state))),
            DocType::Prose => ProseState::over(payload).map(|state| Self::Prose(Box::new(state))),
            DocType::Murmure | DocType::Settings => Err(SchemaError::PayloadRejected),
        }
    }

    /// The versions the document lists, the newest first.
    pub(super) fn versions(&self) -> Vec<ambre_core::DocVersion> {
        match self {
            DocState::Trame(state) => state.versions(),
            DocState::Toile(state) => state.versions(),
            DocState::Prose(state) => state.versions(),
        }
    }

    /// Run `write` over the list of versions, and answer the delta it leaves.
    pub(super) fn write_versions<T>(
        &mut self,
        write: impl FnOnce(&loro::LoroDoc) -> T,
    ) -> (T, Option<ambre_core::Payload<ambre_core::DeltaBytes>>) {
        match self {
            DocState::Trame(state) => state.write_versions(write),
            DocState::Toile(state) => state.write_versions(write),
            DocState::Prose(state) => state.write_versions(write),
        }
    }

    /// Write back what `then` shows, a state of this document at an earlier
    /// version (`VERSION-008`). A refusal of the CRDT engine comes beside the
    /// answer.
    pub(super) fn restore(&mut self, then: &Self) -> (Restored, loro::LoroResult<()>) {
        match self {
            DocState::Trame(state) => {
                let (outcome, written) = state.restore(then.crdt());
                (Restored::Trame(outcome), written)
            }
            DocState::Toile(state) => {
                let (outcome, written) = state.restore(then.crdt());
                (Restored::Toile(outcome), written)
            }
            DocState::Prose(state) => {
                let (outcome, written) = state.restore(then.crdt());
                (Restored::Prose(outcome), written)
            }
        }
    }

    /// The command that takes back the last edit of this session.
    pub(super) fn undo_command(&self) -> AppCommand {
        match self {
            DocState::Trame(_) => AppCommand::Trame(ambre_trame::message::TrameCommand::Undo),
            DocState::Toile(_) => AppCommand::Toile(ambre_toile::message::ToileCommand::Undo),
            DocState::Prose(_) => AppCommand::Prose(ambre_prose::message::ProseCommand::Undo),
        }
    }

    /// The events that draw this document on a canvas that held another one.
    /// The layout of a Prose document leaves apart, with its pass.
    pub(super) fn shown_afresh(&mut self) -> Vec<AppEvent> {
        if let DocState::Prose(state) = self {
            state.view_starts_over();
            return self.authored_lists();
        }
        self.whole_state()
    }

    /// Write this document into the new one `copy`, under the session of
    /// `copy`, for `reader` (`DUP-002`). `pictures` names the address each
    /// picture took there. The caller commits.
    ///
    /// # Errors
    /// Loro's refusal of a write. The caller drops `copy`.
    pub(crate) fn write_copy(
        &self,
        copy: &loro::LoroDoc,
        reader: Id<User>,
        pictures: &ambre_crdt::replant::Pictures,
    ) -> loro::LoroResult<()> {
        match self {
            DocState::Trame(state) => state.write_copy(copy, reader, pictures),
            DocState::Toile(state) => state.write_copy(copy, pictures),
            DocState::Prose(state) => state.write_copy(copy, reader, pictures),
        }
    }

    /// The CRDT document, read-only, whichever application owns it. The
    /// snapshot check reads it and never writes (`AUTHOR-018`).
    pub(super) fn crdt(&self) -> &loro::LoroDoc {
        match self {
            DocState::Trame(state) => state.crdt(),
            DocState::Toile(state) => state.crdt(),
            DocState::Prose(state) => state.crdt(),
        }
    }

    /// The signers of the deltas the document accepted (`AUTHOR-040`).
    #[must_use]
    pub fn signers(&self) -> &ambre_crdt::authored::Signers {
        match self {
            DocState::Trame(state) => state.signers(),
            DocState::Toile(state) => state.signers(),
            DocState::Prose(state) => state.signers(),
        }
    }

    /// Record the signer of a delta the check accepted, before its import
    /// runs. A comment and a reaction read their author through it
    /// (`AUTHOR-039`), and the next delta under the PeerID reads its claim
    /// (`AUTHOR-040`).
    pub(super) fn admit_signer(&mut self, delta: &ambre_bus::SignedDelta) {
        match self {
            DocState::Trame(state) => state.admit_signer(delta.peer, delta.user, delta.nonce),
            DocState::Toile(state) => state.admit_signer(delta.peer, delta.user, delta.nonce),
            DocState::Prose(state) => state.admit_signer(delta.peer, delta.user, delta.nonce),
        }
    }

    /// Record that `user` signs the operations of `peer`.
    pub(super) fn admit_signer_of(
        &mut self,
        peer: ambre_core::PeerId,
        user: Option<Id<User>>,
        nonce: FixedBytes<SessionNonce>,
    ) {
        match self {
            DocState::Trame(state) => state.admit_signer(peer, user, nonce),
            DocState::Toile(state) => state.admit_signer(peer, user, nonce),
            DocState::Prose(state) => state.admit_signer(peer, user, nonce),
        }
    }

    /// The registry entries no signer answers for yet, which the Sync worker
    /// checks after an open from a snapshot or the local copy (`AUTHOR-043`).
    pub(super) fn unvouched(&self) -> Vec<(ambre_core::PeerId, ambre_core::PeerEntry)> {
        self.signers().unvouched(self.crdt())
    }

    /// Record a registry entry the Sync worker vouched for, as the signer of
    /// its PeerID (`AUTHOR-043`).
    pub(super) fn admit_vouched(
        &mut self,
        peer: ambre_core::PeerId,
        entry: &ambre_core::PeerEntry,
    ) {
        let user = Some(entry.user);
        match self {
            DocState::Trame(state) => state.admit_signer(peer, user, entry.nonce),
            DocState::Toile(state) => state.admit_signer(peer, user, entry.nonce),
            DocState::Prose(state) => state.admit_signer(peer, user, entry.nonce),
        }
    }

    /// The events that draw again what reads its authors through the signers
    /// (`AUTHOR-039`). Trame binds the replies of its cell comments.
    pub(super) fn authored_lists(&self) -> Vec<AppEvent> {
        match self {
            DocState::Trame(state) => vec![AppEvent::Trame(state.sheet_comments())],
            DocState::Toile(state) => state
                .whole_state()
                .into_iter()
                .map(AppEvent::Toile)
                .collect(),
            DocState::Prose(state) => state
                .authored_lists()
                .into_iter()
                .map(AppEvent::Prose)
                .collect(),
        }
    }

    /// Tell the document the role of this user. Only Trame reads it, for its
    /// protected ranges.
    pub(super) fn set_own_role(&mut self, role: ambre_core::Role) -> Vec<AppEvent> {
        match self {
            DocState::Trame(state) => app_events(state.set_own_role(role)),
            DocState::Toile(_) | DocState::Prose(_) => Vec::new(),
        }
    }

    /// Tell the document its members, as the relay lists them. A row the
    /// membership log does not verify names no owner (`SYNC-108`).
    pub(super) fn set_members(&mut self, members: &[ambre_bus::MemberInfo]) -> Vec<AppEvent> {
        match self {
            DocState::Trame(state) => app_events(
                state.set_members(
                    members
                        .iter()
                        .filter(|m| m.standing == ambre_bus::MemberStanding::Verified)
                        .map(|m| ambre_trame::message::DocumentMember {
                            user_id: m.user_id,
                            name: m.display_name.clone(),
                            role: m.role,
                        })
                        .collect(),
                ),
            ),
            DocState::Toile(_) | DocState::Prose(_) => Vec::new(),
        }
    }

    /// Claim the review a file brought, whose authors nothing proves
    /// (`DOCFILE-024`). Prose and Trame keep a name beside the user.
    pub(super) fn claim_landed_review(&mut self) {
        match self {
            DocState::Prose(state) => state.claim_landed_review(),
            DocState::Trame(state) => state.claim_landed_review(),
            DocState::Toile(_) => {}
        }
    }

    /// Seed the canonical `Id<User>` into the underlying app state once the
    /// session is authenticated. A comment reply carries it, in every app.
    pub(super) fn set_user_id(&mut self, user_id: Id<User>) {
        match self {
            DocState::Toile(state) => state.set_user_id(user_id),
            DocState::Prose(state) => state.set_user_id(user_id),
            DocState::Trame(state) => state.set_user_id(user_id),
        }
    }

    /// Hand the document the reader's own locale and convention. Only Trame
    /// formats and parses numbers on the reader's behalf (`LOCALE-015`).
    pub(super) fn set_reader_locale(&mut self, reader: &ambre_client_core::ReaderLocale) {
        match self {
            DocState::Trame(state) => state.adopt_reader_locale(reader.clone()),
            // The reader's language is the spelling fallback of a document
            // that names none.
            DocState::Prose(state) => state.set_spelling_reader(reader.own.tag().cloned()),
            DocState::Toile(_) => {}
        }
    }

    /// Hand the document the reader's personal dictionary. Only Prose checks
    /// spelling (`SETTINGS-071`).
    pub(super) fn set_personal_dictionary(
        &mut self,
        dictionary: &ambre_client_core::PersonalDictionary,
    ) {
        match self {
            DocState::Prose(state) => state.set_personal_dictionary(dictionary),
            DocState::Trame(_) | DocState::Toile(_) => {}
        }
    }

    /// Hand Prose what the punctuation the reader types becomes
    /// (`SETTINGS-081`).
    pub(super) const fn set_typed_punctuation(
        &mut self,
        punctuation: ambre_client_core::TypedPunctuation,
    ) {
        match self {
            DocState::Prose(state) => state.set_typed_punctuation(punctuation),
            DocState::Trame(_) | DocState::Toile(_) => {}
        }
    }

    /// The command that writes the locale a new document takes from its
    /// creator (`LOCALE-019`).
    pub(super) fn locale_command(&self, locale: ambre_client_core::DocumentLocale) -> AppCommand {
        match self {
            DocState::Trame(_) => {
                AppCommand::Trame(ambre_trame::TrameCommand::SeedDocumentLocale { locale })
            }
            DocState::Toile(_) => {
                AppCommand::Toile(ambre_toile::ToileCommand::SeedDocumentLocale { locale })
            }
            DocState::Prose(_) => {
                AppCommand::Prose(ambre_prose::ProseCommand::SeedDocumentLocale { locale })
            }
        }
    }

    /// The command that writes the defaults of a new document, for the
    /// application that has them. Prose sets a body face of its own (the
    /// Prose page rendering spec), and Toile a grid unit (the Toile viewport spec).
    pub(super) fn new_document_command(&self) -> Option<AppCommand> {
        match self {
            DocState::Prose(_) => Some(AppCommand::Prose(
                ambre_prose::ProseCommand::SeedNewDocument,
            )),
            DocState::Toile(_) => Some(AppCommand::Toile(
                ambre_toile::ToileCommand::SeedNewDocument,
            )),
            DocState::Trame(_) => None,
        }
    }

    /// Hand the document the font faces the application has loaded
    /// (`CANVAS-067`, `PROSE-115`).
    ///
    /// Prose and Trame measure text on the Logic thread: the pages, and the
    /// height of a row nobody sized. Each shapes on a sealed context, which
    /// holds nothing until these arrive (`PROSE-114`). Toile measures on
    /// the UI thread, which owns its own context.
    pub(super) fn load_faces(&mut self, faces: &[ambre_draw::FontFace]) {
        match self {
            DocState::Prose(state) => state.load_faces(faces),
            DocState::Trame(state) => state.load_faces(faces),
            DocState::Toile(_) => {}
        }
    }

    /// The layout the view draws, when it changed since the last one handed
    /// over (`PROSE-UI-006`). Only Prose hands one over: a sheet measures the
    /// rows it shows in slices of its own.
    pub(super) fn layout_event(&mut self) -> Option<AppEvent> {
        match self {
            DocState::Prose(state) => state.layout_event().map(AppEvent::Prose),
            DocState::Trame(_) | DocState::Toile(_) => None,
        }
    }

    /// Go on with the view of `former`, the state this one replaces
    /// (`AUTHOR-053`). Prose alone counts what its view applied.
    pub(super) fn take_view_of(&mut self, former: &mut Self) {
        if let (DocState::Prose(state), DocState::Prose(former)) = (self, former) {
            state.take_view_of(former);
        }
    }

    /// The events that draw this document whole, for a view that lost one
    /// (`BUS-042`). Prose answers none: its view keeps a text it reconciles
    /// change by change, which a resent state does not repair (`BUS-043`).
    pub(super) fn whole_state(&self) -> Vec<AppEvent> {
        match self {
            DocState::Trame(state) => state
                .whole_state()
                .into_iter()
                .map(AppEvent::Trame)
                .collect(),
            DocState::Toile(state) => state
                .whole_state()
                .into_iter()
                .map(AppEvent::Toile)
                .collect(),
            DocState::Prose(_) => Vec::new(),
        }
    }

    /// How many faces this document measures on, zero for an engine that
    /// measures nothing on this thread (`PROSE-115`).
    #[cfg(test)]
    pub(super) fn face_count(&self) -> ambre_core::Count<ambre_prose::logic::Faces> {
        match self {
            DocState::Prose(state) => state.face_count(),
            DocState::Trame(_) | DocState::Toile(_) => {
                ambre_core::Count::<ambre_prose::logic::Faces>::ZERO
            }
        }
    }

    /// Seed the session's display name beside the `Id<User>`, from the same
    /// `SessionReady`. Toile stamps it on every outbound presence sample, so a
    /// collaborator reads a name rather than a hex prefix (`TOILE-UI-076`). It
    /// is cosmetic and decides nothing (`PRESENCE-004`).
    pub(super) fn set_display_name(
        &mut self,
        name: &ambre_core::Validated<ambre_core::DisplayName>,
    ) {
        match self {
            DocState::Toile(state) => state.set_display_name(name.clone()),
            DocState::Prose(state) => state.set_display_name(name.clone()),
            DocState::Trame(state) => state.set_display_name(name.clone()),
        }
    }

    /// Go on from what the view of `shown` asked for and holds, since this
    /// state replaces it under the same view (`AUTHOR-055`). It runs before the
    /// restore, whose answers take these counts. Prose takes its own after the
    /// restore, by `take_view_of`.
    pub(super) fn follow_view(&mut self, shown: &Self) {
        match (self, shown) {
            (DocState::Trame(state), DocState::Trame(shown)) => state.follow_view(shown),
            (DocState::Toile(state), DocState::Toile(shown)) => state.follow_view(shown),
            _ => {}
        }
    }

    /// Write under the session identity Sync issued (`AUTHOR-002`), whichever
    /// application owns the document. `false` when the engine refused it.
    pub(super) fn adopt_session(
        &mut self,
        peer: ambre_core::PeerId,
        entry: ambre_core::PeerEntry,
    ) -> bool {
        match self {
            DocState::Trame(state) => state.adopt_session(peer, entry),
            DocState::Toile(state) => state.adopt_session(peer, entry),
            DocState::Prose(state) => state.adopt_session(peer, entry),
        }
    }
}

/// What a restore answers, by application.
pub(super) enum Restored {
    Trame(ambre_trame::TrameOutcome),
    Toile(ambre_toile::ToileOutcome),
    Prose(ambre_prose::ProseOutcome),
}

/// Whether every operation `payload` carries was written under `peer`, the
/// PeerID Sync derived from the delta's signer and nonce (`AUTHOR-012`).
///
/// Read before any engine imports the delta, from the change headers alone, so
/// a refusal leaves the document untouched (`AUTHOR-014`). Only an update blob
/// passes: a snapshot carries the whole history, every author's included.
/// Bytes the engine cannot read are refused too, since nothing in them can be
/// attributed.
pub(super) fn authored_by(
    payload: &ambre_core::Payload<ambre_core::DeltaBytes>,
    peer: ambre_core::PeerId,
) -> bool {
    match loro::LoroDoc::decode_import_blob_meta(payload.as_bytes(), false) {
        Ok(meta) => {
            meta.mode == loro::EncodedBlobMode::Updates
                && meta.partial_end_vv.keys().all(|p| *p == peer.get())
        }
        Err(_) => false,
    }
}

/// Whether the registry of `doc` leaves `peer` free for the session that
/// opened with `nonce` (`AUTHOR-032`).
///
/// A PeerID is 64 bits, so a writer can search a key and a nonce that derive
/// the PeerID of another member (`ambre-spec-op-authorship.md` section 6).
/// The first session that registers a PeerID keeps it: an entry that session
/// wrote under its own PeerID, with another nonce, refuses the delta. An
/// entry another peer wrote claims nothing, since no session may write the
/// entry of another (`AUTHOR-011`), so a planted entry stalls no one.
///
/// The verdict reads the document as the deltas before this one left it. So
/// two peers given the same deltas in one order agree (`AUTHOR-007`).
pub(super) fn peer_unclaimed(
    doc: &loro::LoroDoc,
    peer: ambre_core::PeerId,
    nonce: &FixedBytes<SessionNonce>,
) -> bool {
    use ambre_core::crdt::CrdtName as _;
    let registry = doc.get_map(ambre_core::crdt::FoundationRoot::Peers.as_str());
    ambre_crdt::session::peer_unclaimed(&registry, peer, nonce)
}
