// ambre-logic/src/lib.rs
// ============================================================================
// Logic thread entry point -- runs in a dedicated wasm_thread, shares the heap
// with the UI Thread and the Sync thread.
//
// Responsibilities:
//   - Own all per-document state via the typed `DocState` registry.
//   - Dispatch typed `LogicCommand`s from the UI Thread: `App` commands route
//     to the owning document's state; lifecycle commands forward to Sync.
//   - Dispatch `LogicEvent`s from the Sync thread back to the UI as `UiEvent`s.
//   - Compute viewport display events (P1 < 15 ms, P2 < 50 ms).
//
// Out of scope:
//   - Cryptography, compression, network -- handled exclusively by ambre-sync.
//   - Rendering -- handled by the UI Thread (wgpu + QuadRenderer + GlyphAtlas).
//
// Transport: UI <-> Logic uses `ambre_bus::conduit` queues in the shared memory
// of the Main instance, carrying typed Rust values by move (no postcard, no
// `Any`). Logic-bound `SyncCommand`s are sent to a link whose receiver is on
// the Main thread, which relays them to the separate Sync worker via
// `postMessage`. `LogicEvent`s arrive the same way in reverse.
// ============================================================================

use ambre_core::Count;
use std::collections::{HashMap, HashSet};

/// IndexedDB-backed local snapshot store. Compiled only for wasm, since its
/// callbacks need a live event loop. The store itself is driven by the Main
/// thread (see `ambre-app`), not by this blocking Logic loop.
#[cfg(target_arch = "wasm32")]
pub mod persistence;

/// The closed sums of the content plane, over every application's own
/// command and event (`BUS-002`, `BUS-032`).
pub mod app;

// The `impl LogicState` block is spread across sibling modules:
//   - `data`:     application data plane (app commands, remote deltas, snapshots)
//   - `dispatch`: the two inbound dispatchers (+ their host-side tests)
//   Murmure keeps its own runtime in its crate (`ambre_murmure::logic::runtime`),
//   and `dispatch` alone routes to it (`ARCH-121`).
/// The host tests of Murmure's channels, driven through the dispatch.
#[cfg(test)]
mod channels;
pub mod converter_thread;
mod converting;
mod data;
mod deck_export;
/// The host tests of Murmure's direct messages, driven through the dispatch.
#[cfg(test)]
mod direct;
mod dispatch;
mod pictures;
/// A history replay imported in slices (`SYNC-131`).
mod replay;
/// Which documents this thread holds, and the reopen of one that left
/// (`ambre-spec-residency.md`).
mod residency;
/// The order of the local store's writes while their rows are sealed
/// (`RESID-025`).
pub mod seal_queue;
/// The window that sends a burst of a document's deltas as one
/// (`SYNC-192`).
mod send_window;
// The settings document of the signed-in user.
pub mod settings;
// How the settings document rides the Logic thread.
mod settings_flow;
/// The snapshot check against the signed deltas (`AUTHOR-016`).
mod snapshot_check;
/// The host tests of Murmure's spaces, driven through the dispatch.
#[cfg(test)]
mod spaces;
/// What the local store holds, and which copies leave it (`RESID-002`).
pub mod store_ledger;
/// The host tests of the channels never opened, driven through the dispatch.
#[cfg(test)]
mod unopened;
/// The load bench of a view's queue (`ambre-spec-budgets.md section 6`).
#[cfg(test)]
mod view_load;
/// The deltas that wait on an operation no delta carries (`AUTHOR-025`).
mod waiting;
/// The send window through the thread (`SYNC-192` to `SYNC-196`).
#[cfg(test)]
mod window_tests;

/// Document-fixture loader, registry and driver (`ambre-spec-fixtures.md`).
///
/// Fixture code (I4): behind the non-default `fixtures` feature, because this
/// crate **does** ship to wasm. `DocState::import_snapshot` / `export_snapshot`
/// are the ungated production exceptions and live in this file, not here.
#[cfg(feature = "fixtures")]
pub mod fixtures;

use ambre_bus::conduit::{Doorbell, Receiver, WorkerSender};
use ambre_bus::{
    DocType, LogicEvent, Relay, Request, RestCommand, RestEvent, Role, Seq, SignedDelta,
    SnapshotPurpose, SnapshotVerdict, SyncCommand,
};
pub use app::{AppCommand, AppEvent, LogicCommand, UiEvent};

use ambre_core::id::{Channel, Document, Id, Snapshot, User};
#[cfg(test)]
use ambre_core::id::{Message, Meta, Segment, Space};
use ambre_core::schema::SchemaError;
use ambre_core::{ConverterModule, FixedBytes, PageLoad, SessionNonce};

use ambre_prose::ProseState;
use ambre_toile::{ToileRequest, ToileState};
use ambre_trame::TrameState;

// -----------------------------------------------------------------------------
// DocState -- typed per-document state
// -----------------------------------------------------------------------------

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

impl DocState {
    /// The users with a session open on the document, sorted by id, as its
    /// presence knows them (`CHROME-264`).
    fn live_peers(&self) -> Vec<Id<User>> {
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

    /// The refusal, as the display event the owning application surfaces
    /// (`SCHEMA-008`). The gate is shared; the wording and the toast are the
    /// app's, so the event is minted here rather than in the dispatcher.
    fn refusal_event(&self, error: &SchemaError) -> AppEvent {
        tracing::warn!("Logic: the schema gate refused a document: {error}");
        match self {
            DocState::Trame(_) => {
                AppEvent::Trame(ambre_trame::message::TrameEvent::DocumentRefused {
                    refusal: error.refusal(),
                })
            }
            DocState::Toile(_) => AppEvent::Toile(
                ambre_toile::message::ToileEvent::DocumentRefused(error.refusal()),
            ),
            DocState::Prose(_) => {
                AppEvent::Prose(ambre_prose::message::ProseEvent::DocumentRefused {
                    refusal: error.refusal(),
                })
            }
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
    fn ambre_file_event(&self, document_id: Id<Document>) -> AppEvent {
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
    fn ambre_file_bytes(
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
    fn export_complete_event(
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
    fn export_failed_event(&self, cause: ambre_core::StopCause) -> AppEvent {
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

    /// The CRDT document, read-only, whichever application owns it. The
    /// snapshot check reads it and never writes (`AUTHOR-018`).
    fn crdt(&self) -> &loro::LoroDoc {
        match self {
            DocState::Trame(state) => state.crdt(),
            DocState::Toile(state) => state.crdt(),
            DocState::Prose(state) => state.crdt(),
        }
    }

    /// Seed the canonical `Id<User>` into the underlying app state once the
    /// session is authenticated. Only apps that key per-user state on it react;
    /// Trame's own `my_user_id` (`trame-engine`) is a separate slice.
    fn set_user_id(&mut self, user_id: Id<User>) {
        match self {
            DocState::Toile(state) => state.set_user_id(user_id),
            DocState::Prose(state) => state.set_user_id(user_id),
            DocState::Trame(_) => {}
        }
    }

    /// Hand the document the reader's own locale and convention. Only Trame
    /// formats and parses numbers on the reader's behalf (`LOCALE-015`).
    fn set_reader_locale(&mut self, reader: &ambre_client_core::ReaderLocale) {
        match self {
            DocState::Trame(state) => state.adopt_reader_locale(reader.clone()),
            // The reader's language is the spelling fallback of a document
            // that names none.
            DocState::Prose(state) => state.set_spelling_reader(reader.own.tag().cloned()),
            DocState::Toile(_) => {}
        }
    }

    /// The command that writes `locale` into this document's register.
    fn locale_command(&self, locale: ambre_client_core::DocumentLocale) -> AppCommand {
        match self {
            DocState::Trame(_) => {
                AppCommand::Trame(ambre_trame::TrameCommand::SetDocumentLocale { locale })
            }
            DocState::Toile(_) => {
                AppCommand::Toile(ambre_toile::ToileCommand::SetDocumentLocale { locale })
            }
            DocState::Prose(_) => {
                AppCommand::Prose(ambre_prose::ProseCommand::SetDocumentLocale { locale })
            }
        }
    }

    /// The command that writes the text defaults of a new document, for the
    /// application that has them. Only Prose sets a body face of its own
    /// (the Prose page rendering spec).
    fn new_document_command(&self) -> Option<AppCommand> {
        match self {
            DocState::Prose(_) => Some(AppCommand::Prose(
                ambre_prose::ProseCommand::SeedNewDocument,
            )),
            DocState::Trame(_) | DocState::Toile(_) => None,
        }
    }

    /// Hand the document the font faces the application has loaded
    /// (`CANVAS-067`, `PROSE-115`).
    ///
    /// Only Prose measures text on the Logic thread: pagination shapes on a
    /// sealed context, which holds nothing until these arrive (`PROSE-114`).
    /// Trame and Toile measure on the UI thread, which owns its own context.
    fn load_faces(&mut self, faces: &[ambre_draw::FontFace]) {
        match self {
            DocState::Prose(state) => state.load_faces(faces),
            DocState::Trame(_) | DocState::Toile(_) => {}
        }
    }

    /// The layout the view draws, when it changed since the last one handed
    /// over (`PROSE-UI-006`). Only Prose lays text out on this thread.
    fn layout_event(&mut self) -> Option<AppEvent> {
        match self {
            DocState::Prose(state) => state.layout_event().map(AppEvent::Prose),
            DocState::Trame(_) | DocState::Toile(_) => None,
        }
    }

    /// The events that draw this document whole, for a view that lost one
    /// (`BUS-042`). Prose answers none: its view keeps a text it reconciles
    /// change by change, which a resent state does not repair (`BUS-043`).
    fn whole_state(&self) -> Vec<AppEvent> {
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
    fn face_count(&self) -> ambre_core::Count<ambre_prose::logic::Faces> {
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
    fn set_display_name(&mut self, name: &ambre_core::Validated<ambre_core::DisplayName>) {
        match self {
            DocState::Toile(state) => state.set_display_name(name.clone()),
            DocState::Prose(state) => state.set_display_name(name.clone()),
            DocState::Trame(_) => {}
        }
    }

    /// Write under the session identity Sync issued (`AUTHOR-002`), whichever
    /// application owns the document. `false` when the engine refused it.
    fn adopt_session(&mut self, peer: ambre_core::PeerId, entry: ambre_core::PeerEntry) -> bool {
        match self {
            DocState::Trame(state) => state.adopt_session(peer, entry),
            DocState::Toile(state) => state.adopt_session(peer, entry),
            DocState::Prose(state) => state.adopt_session(peer, entry),
        }
    }
}

/// Whether every operation `payload` carries was written under `peer`, the
/// PeerID Sync derived from the delta's signer and nonce (`AUTHOR-012`).
///
/// Read before any engine imports the delta, from the change headers alone, so
/// a refusal leaves the document untouched (`AUTHOR-014`). Only an update blob
/// passes: a snapshot carries the whole history, every author's included.
/// Bytes the engine cannot read are refused too, since nothing in them can be
/// attributed.
fn authored_by(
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
fn peer_unclaimed(
    doc: &loro::LoroDoc,
    peer: ambre_core::PeerId,
    nonce: &FixedBytes<SessionNonce>,
) -> bool {
    use ambre_core::crdt::CrdtName as _;
    let registry = doc.get_map(ambre_core::crdt::FoundationRoot::Peers.as_str());
    ambre_crdt::session::peer_unclaimed(&registry, peer, nonce)
}

/// How a document's window gives up what it holds.
#[derive(Debug, Clone, Copy)]
enum WindowEnd {
    /// At the end of the window open at that instant, or at once with no
    /// clock.
    Due(Option<Instant<PageLoad>>),
    /// At once, whatever the window: the document or the session ends.
    Flush,
}

/// When a document is handed what it is owed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AnswerFor {
    /// At the end of a pass, with the document still open.
    Open,
    /// As it closes: a log holding anything becomes a snapshot.
    Closing,
}

/// [`authored_by`] for a payload of either form: a binary update, or the JSON
/// update a segment delta travels as (the Murmure messages spec).
#[cfg(test)]
fn sent_by(payload: &[u8], peer: ambre_core::PeerId) -> bool {
    authored_by(&payload.to_vec().into(), peer)
        || serde_json::from_slice::<loro::json::JsonSchema>(payload).is_ok_and(|update| {
            !update.changes.is_empty() && update.changes.iter().all(|c| c.id.peer == peer.get())
        })
}

// -----------------------------------------------------------------------------
// LiveDoc -- an open document and the caller's role on it
// -----------------------------------------------------------------------------

/// One open document: its typed state plus this client's role on **that**
/// document (architecture).
///
/// The role gates mutating `AppCommand`s in [`LogicState::handle_app_command`].
/// This is a **UX gate only** -- it avoids offering edits the server would
/// reject; the server remains the sole authority and re-checks every write.
struct LiveDoc {
    state: DocState,
    /// How many deltas local persistence holds past the snapshot this session
    /// last saved. At [`DELTAS_PER_SNAPSHOT`] the next save is a snapshot.
    /// `None` until this session saved one, since a delta only makes sense on
    /// top of a snapshot. A document freshly seeded holds a root block of its
    /// own, which a replay of deltas alone would duplicate.
    logged: Option<Count<LoggedDeltas>>,
    /// Starts `Role::Owner` because a document is materialised optimistically at
    /// `OpenDocument`, before Sync has fetched the members response. Edits route
    /// immediately, exactly as they did before this gate existed. The real role
    /// arrives on `DocumentReady` and supersedes it. A downgrade landing a beat
    /// late is harmless -- the server rejects any write we should not have made.
    role: Role,
    /// The PeerID this session writes the document under, once Sync issued it
    /// (`AUTHOR-002`). Until then no edit is taken: an operation written under
    /// the provisional PeerID could never travel (`AUTHOR-008`).
    identity: Option<ambre_core::PeerId>,
    /// The local restores that arrived before the identity, applied once it
    /// lands. A restore may write under the document's PeerID, and that write
    /// must be one the session can send.
    held_restores: Vec<HeldRestore>,
    /// The edits made before the identity, applied under it once it lands
    /// (`AUTHOR-026`). None reaches the document before (`AUTHOR-029`).
    held_edits: Vec<AppCommand>,
    /// The relay's number of each delta applied since the last snapshot, and
    /// what it carries. A snapshot check reads it (`AUTHOR-016`).
    ledger: ambre_crdt::ledger::SeqLedger,
    /// The deltas still missing a dependency (`AUTHOR-025`).
    waiting: waiting::Waiting,
    /// Set by `DocumentReady`: every delta the relay kept is replayed, so a
    /// delta still waiting below the ledger's contiguous end waits for ever.
    ready: Readiness,
    /// The operations this client has seen arrive from the relay: a lower
    /// bound of what the relay holds. An operation of an earlier session
    /// past it is sent again (`AUTHOR-028`).
    relay: loro::VersionVector,
    /// The earlier sessions of this user on the document, read back from the
    /// local store: each PeerID with the nonce it derives from.
    earlier: Vec<(ambre_core::PeerId, FixedBytes<SessionNonce>)>,
    /// The document reopens from the local store after leaving memory, at
    /// this horizon. Sync is asked to open it once the read lands
    /// (`RESID-010`).
    restoring: Option<Seq<Relay>>,
    /// The deltas of a replay not yet imported, oldest first, with their seq,
    /// one slice a pass (`SYNC-131`).
    replay: std::collections::VecDeque<(Seq<Relay>, ambre_core::Payload<ambre_core::DeltaBytes>)>,
    /// `DocumentReady` landed while the replay was still being imported:
    /// what reads the whole replay runs after its last slice.
    ready_held: HeldReady,
    /// The deck export still recording pages, one per pass (`toile-pdf-export`).
    /// It goes with the document: a closed board answers no file.
    deck_export: Option<Box<deck_export::Recording>>,
    /// The deltas that wait to leave for the relay as one (`SYNC-192`).
    window: send_window::SendWindow,
    /// The collaborators the view last heard of (`CHROME-264`), so an
    /// unchanged set is not sent again.
    peers_told: Vec<Id<User>>,
}

ambre_core::define_flag! {
    /// Whether `DocumentReady` landed for a live document.
    enum Readiness {
        /// The relay has not said every kept delta was replayed.
        Opening,
        /// Every delta the relay kept is replayed.
        Ready,
    }

    /// Whether a `DocumentReady` waits for the last slice of a replay.
    enum HeldReady {
        /// No ready waits.
        Absent,
        /// A ready landed mid-replay and runs after its last slice.
        Held,
    }
}

/// What a local restore leaves behind.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Restore {
    /// Shown before the session identity, then dropped when the identity
    /// rebuilds the document (`AUTHOR-027`). Nothing of it is saved.
    Shown,
    /// Applied under the session identity, and saved like any other state.
    Kept,
}

/// A local restore held until the document has its session identity.
struct HeldRestore {
    snapshot: Option<ambre_core::Payload<ambre_core::SnapshotBytes>>,
    deltas: Vec<ambre_core::Payload<ambre_core::DeltaBytes>>,
}

impl LiveDoc {
    fn new(state: DocState) -> Self {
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
        }
    }

    /// Note the operations a blob from the relay carries (`AUTHOR-028`). A
    /// PeerID's bound grows only when the blob starts at or below it, so a gap
    /// the relay never received is not counted as held. A blob the engine
    /// cannot read adds nothing, which keeps the bound low.
    fn relay_saw(&mut self, payload: ambre_core::LoroPayloadRef<'_>) {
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

#[cfg(test)]
impl LogicState {
    /// Open a document as the client does, Sync's answer included: the
    /// `OpenDocument`, then the session identity Sync issues for it.
    pub(crate) fn open_with_identity(&mut self, document_id: Id<Document>, doc_type: DocType) {
        self.handle_logic_command(LogicCommand::OpenDocument {
            document_id,
            doc_type,
        });
        self.grant_identity(document_id);
    }

    /// The session identity Sync would issue for `document_id`, under a PeerID
    /// no other call of this test binary hands out.
    pub(crate) fn grant_identity(&mut self, document_id: Id<Document>) -> ambre_core::PeerId {
        let peer = test_peer();
        self.handle_logic_event(LogicEvent::SessionIdentity {
            document_id,
            peer,
            entry: test_entry(peer),
            nonce: FixedBytes::from_array([0; 16]),
        });
        peer
    }
}

#[cfg(test)]
impl LogicState {
    /// Name the signed-in user on this thread and in the Murmure runtime,
    /// with none of the effects of a session that begins.
    pub(crate) fn set_user(&mut self, user_id: Id<User>) {
        self.my_user_id = Some(user_id);
        self.rt_mut().set_user(user_id);
    }

    /// Hold an open channel, as the staged open does, without the relay's
    /// round trips. Each document is under its session identity, and the
    /// relay already holds it.
    pub(crate) fn hold_channel(&mut self, channel: ambre_murmure::ChannelState) {
        let documents = channel.document_ids();
        self.rt_mut()
            .channels_mut()
            .insert(channel.channel_id(), channel);
        for document_id in documents {
            self.grant_identity(document_id);
            self.rt_mut().forget_unsent(document_id);
        }
    }
}

/// A PeerID no other call of this test binary hands out.
#[cfg(test)]
fn test_peer() -> ambre_core::PeerId {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0x1000);
    ambre_core::PeerId::new(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

/// A registry entry for `peer`, as Sync would issue it; no test reads its
/// signature.
#[cfg(test)]
fn test_entry(peer: ambre_core::PeerId) -> ambre_core::PeerEntry {
    let mut user = [0; 16];
    user[..8].copy_from_slice(&peer.get().to_le_bytes());
    ambre_core::PeerEntry {
        user: Id::<User>::from_bytes(user),
        nonce: FixedBytes::from_array([0; 16]),
        signature: FixedBytes::from_array([0; 64]),
    }
}

/// `channel` with every document under a session identity of its own, as
/// another client writing it would hold it.
#[cfg(test)]
fn identified(mut channel: ambre_murmure::ChannelState) -> ambre_murmure::ChannelState {
    for document_id in channel.document_ids() {
        let peer = test_peer();
        channel
            .adopt_session(
                document_id,
                peer,
                ambre_core::Payload::<ambre_core::PeerEntryBytes>::new(
                    peer.get().to_le_bytes().to_vec(),
                ),
            )
            .expect("adopt");
    }
    channel
}

/// How many deltas a document's local log holds before the next save folds
/// them into a snapshot. A keystroke then costs a delta, not a whole export,
/// while a restore never replays more than this many.
const DELTAS_PER_SNAPSHOT: Count<LoggedDeltas> = Count::<LoggedDeltas>::new(256);

mod logged {
    /// How many deltas a document's local log holds past its last snapshot.
    pub enum LoggedDeltas {}

    impl ambre_core::NarrowCount for LoggedDeltas {
        const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
            ambre_core::StaticKey::new("LoggedDeltas");
    }
}
use ambre_bus::Instant;
use logged::LoggedDeltas;

/// How many edits a document holds while it waits for its session identity
/// (`ambre-spec-budgets.md` section 6). The wait is one message from the Sync
/// worker, or the unlock of a session opened before it. Past the cap a new
/// edit is dropped and logged, so the ones held keep the order they were made
/// in.
const HELD_EDITS_LIMIT: ambre_core::Count<HeldEdits> = ambre_core::Count::new(256);

/// The edits a document holds while it waits for its session identity.
enum HeldEdits {}

impl ambre_core::NarrowCount for HeldEdits {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("HeldEdits");
}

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

/// Where a create the launcher asked for stands (`BUS-047`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Creation {
    /// The document waits for its session identity, which its first state
    /// is written under.
    Opening(DocType),
    /// The first state left for the local store, which has yet to answer.
    Storing(DocType),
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

// -----------------------------------------------------------------------------
// LogicState
// -----------------------------------------------------------------------------

/// All mutable state owned by the Logic thread.
struct LogicState {
    /// Outbound queue: Logic -> UI Thread.
    to_ui: WorkerSender<UiEvent>,
    /// Outbound queue: Logic -> Sync (drained by the Main thread, relayed to
    /// the Sync worker via postMessage).
    to_sync: WorkerSender<SyncCommand>,
    /// Outbound queue: Logic -> Main, carrying document snapshots and deltas
    /// for local persistence. The Main thread owns the IndexedDB store, whose
    /// callbacks need a live event loop this blocking loop cannot offer. Here we
    /// only export the bytes and hand them over.
    to_persist: WorkerSender<(Id<Document>, PersistWrite)>,
    /// Live document state, keyed by `document_id`.
    ///
    /// Pre-seeded on `OpenDocument` (which carries the `doc_type`) so UI edits
    /// route immediately, before any snapshot/delta arrives. Removed on
    /// `CloseDocument` / `DeleteDocument` / `Logout`.
    docs: HashMap<Id<Document>, LiveDoc>,
    /// The Murmure runtime: every open channel, space and direct message
    /// request, routed to from the dispatch alone (`ARCH-121`).
    murmure: dispatch::Murmure,
    /// The images fetched for a preview the relay has not answered, each
    /// with the channel whose view asked.
    picturing: HashMap<Seq<Request>, (Id<Channel>, ambre_core::Validated<ambre_bus::ContentHash>)>,
    /// Canonical per-user identifier, captured from `LogicEvent::SessionReady`
    /// `None` until the session is authenticated. Seeded into every open
    /// `DocState` on arrival, and into any document opened afterwards. An app
    /// that keys per-user state (Toile reactions, presence identity) always has
    /// it before the first edit.
    my_user_id: Option<Id<User>>,
    /// The session's display name, from the same `SessionReady`. Seeded into a
    /// document opened afterwards, so a board opened later still labels this
    /// peer's cursor (`TOILE-UI-076`).
    my_display_name: Option<ambre_core::Validated<ambre_core::DisplayName>>,
    /// P3 responses this Logic thread issued on behalf of a document
    /// (`toile-media`). A `Seq<Request>` present here routes its answering
    /// `RestEvent` (or correlated `ApiError`) back into the owning engine,
    /// instead of forwarding it to the UI. UI-issued requests are absent from
    /// this map and forward verbatim, exactly as before. An entry is inserted
    /// when a `ToileRequest` is lowered and removed when its response arrives.
    rest_routes: HashMap<Seq<Request>, Id<Document>>,
    /// Sealed `.ambre` exports awaiting the Sync worker's answer
    /// (`DOCFILE-014`): the document whose file the worker holds, and the name
    /// the download will carry. A separate map from
    /// [`rest_routes`](Self::rest_routes) because the answer is not the
    /// engine's. The engine never learns of the seal, and the response becomes
    /// a display event here.
    ///
    /// Cleared with the document that owns it, so a seal outlived by its
    /// document answers nothing rather than downloading into a closed tab.
    pending_seals: HashMap<Seq<Request>, PendingSeal>,
    /// Every font face the Main thread has fetched and shipped over
    /// (`LogicCommand::LoadFonts`), so a document opened later gets the same
    /// set (`CANVAS-067`, `PROSE-115`). The Logic thread cannot fetch, so this
    /// is the whole of what it can measure on.
    ///
    /// The one copy of each face on this thread (`CANVAS-097`). Every document
    /// and the export context hold handles on it, never bytes of their own. A
    /// context built later, for an export, seeds itself from here.
    faces: ambre_draw::FaceRegistry,
    /// The reader's own locale and convention (`LogicCommand::SetReaderLocale`),
    /// so a document opened later reads under the same convention.
    reader_locale: ambre_client_core::ReaderLocale,
    /// The settings document of the signed-in user, once the relay named it
    /// (`ambre-spec-user-settings.md`).
    settings: Option<settings::SettingsSession>,
    /// Whether the store answered which settings document this device kept
    /// (`SETTINGS-031`).
    kept_settings: settings_flow::KeptSettings,
    /// The locale each document this reader created waits to be seeded with,
    /// until it opens (`LOCALE-019`).
    locale_seeds: HashMap<Id<Document>, ambre_client_core::DocumentLocale>,
    /// The documents the launcher asked this thread to create, until the
    /// local store answers for their first state (`BUS-047`).
    creating: HashMap<Id<Document>, Creation>,
    /// Base fonts for PDF export (`toile-pdf-export`), seeded once by
    /// [`LogicCommand::LoadFonts`]. `None` until the Main thread's boot-time
    /// fetch lands; a fresh `FontContext` here would have zero faces and emit no
    /// glyphs, so export waits on this. Lives on the Logic thread because that is
    /// where the export pass runs, and the thread cannot fetch it itself. It is
    /// sealed (`PDF-007`): no face of the machine is discoverable from it.
    ///
    /// Read by the PDF-export handler (`data::export_toile_pdf`), and seeded at
    /// boot so the faces are warm before the first export rather than fetched
    /// under it.
    export_cx: Option<parley::FontContext>,
    /// The converter modules, each loaded on the first command of its
    /// family, and the commands that wait for them (`converting`).
    converters: converting::Converters,
    /// The jobs the converter thread runs for this thread (`ARCH-098`).
    offload: converter_thread::Offload,
    /// What each document written during the current pass is owed once the
    /// pass ends: a layout, a snapshot, or both (`ARCH-017`). A burst of
    /// keystrokes then costs one layout and one export, not one per key.
    owed: HashMap<Id<Document>, Owed>,
    /// The clock the send window reads (`SYNC-193`).
    clock: SendClock,
    /// The documents that left memory when their view closed, each with the
    /// horizon its local copy holds. Sync keeps a light subscription for each
    /// (`RESID-004`), and a reopen resumes after the horizon (`RESID-010`).
    evicted: HashMap<Id<Document>, Seq<Relay>>,
    /// The documents whose unsent change the browser refuses to store. While
    /// any is, no local edit is taken (`RESID-018`).
    store_full: HashSet<Id<Document>>,
}

/// A sealed export waiting for the Sync worker's bytes: the document it
/// belongs to, and the name of the file the download will carry.
struct PendingSeal {
    document_id: Id<Document>,
    filename: ambre_client_core::ExportFilename,
}

/// The answers a document is owed at the end of a pass (`ARCH-017`).
#[derive(Default)]
struct Owed {
    /// The view's layout, handed over when it changed.
    layout: bool,
    /// A full snapshot for local persistence, in place of any delta.
    snapshot: bool,
    /// The changes the pass made, each logged as it came.
    deltas: Vec<ambre_core::Payload<ambre_core::DeltaBytes>>,
    /// The changes the pass wrote on this peer, which leave for the relay
    /// through the send window (`SYNC-192`).
    sends: Vec<ambre_core::Payload<ambre_core::DeltaBytes>>,
}

/// The clock the send window reads (`SYNC-193`).
#[derive(Debug, Clone, Copy)]
enum SendClock {
    /// No clock: each delta leaves at the end of its pass, since nothing
    /// would end a window. A state built outside [`run`] reads none.
    Unread,
    /// The thread's monotonic clock, which [`run`] reads.
    Live,
    /// A simulated instant, which a test sets.
    #[cfg(test)]
    At(Instant<PageLoad>),
}

impl SendClock {
    /// The instant now, or `None` with no clock.
    fn now(self) -> Option<Instant<PageLoad>> {
        match self {
            Self::Unread => None,
            Self::Live => live_clock(),
            #[cfg(test)]
            Self::At(now) => Some(now),
        }
    }
}

/// The worker's monotonic clock, as `performance.now()` reads it.
#[cfg(target_arch = "wasm32")]
fn live_clock() -> Option<Instant<PageLoad>> {
    pass_clock()
}

/// The process's monotonic clock, counted from its first reading.
#[cfg(not(target_arch = "wasm32"))]
fn live_clock() -> Option<Instant<PageLoad>> {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let start = START.get_or_init(std::time::Instant::now);
    Some(Instant::<PageLoad>::new(
        start.elapsed().as_secs_f64() * 1_000.0,
    ))
}

impl LogicState {
    fn new(
        to_ui: WorkerSender<UiEvent>,
        to_sync: WorkerSender<SyncCommand>,
        to_persist: WorkerSender<(Id<Document>, PersistWrite)>,
    ) -> Self {
        Self {
            to_ui,
            to_sync,
            to_persist,
            docs: HashMap::new(),
            murmure: dispatch::Murmure::default(),
            picturing: HashMap::new(),
            my_user_id: None,
            my_display_name: None,
            rest_routes: HashMap::new(),
            pending_seals: HashMap::new(),
            faces: ambre_draw::FaceRegistry::new(),
            reader_locale: ambre_client_core::ReaderLocale::default(),
            settings: None,
            kept_settings: settings_flow::KeptSettings::Reading,
            locale_seeds: HashMap::new(),
            creating: HashMap::new(),
            export_cx: None,
            converters: converting::Converters::default(),
            offload: converter_thread::Offload::default(),
            owed: HashMap::new(),
            clock: SendClock::Unread,
            evicted: HashMap::new(),
            store_full: HashSet::new(),
        }
    }

    // -- Outbound --------------------------------------------------------------

    fn send_to_ui(&self, event: UiEvent) {
        if let Err(error) = self.to_ui.send(event) {
            tracing::warn!("[Logic->UI] not delivered: {error:?}");
        }
    }

    /// Owe the view a document's layout. Called after every path that writes
    /// the document or its faces, so the view never lays text out itself
    /// (`PROSE-UI-006`). The layout leaves once, when the pass ends.
    fn owe_layout(&mut self, document_id: Id<Document>) {
        self.owed.entry(document_id).or_default().layout = true;
    }

    /// Owe local persistence a snapshot of a document the pass changed.
    fn owe_snapshot(&mut self, document_id: Id<Document>) {
        self.owed.entry(document_id).or_default().snapshot = true;
    }

    /// Owe local persistence one change the pass made to a document.
    fn owe_delta(
        &mut self,
        document_id: Id<Document>,
        delta: ambre_core::Payload<ambre_core::DeltaBytes>,
    ) {
        self.owed.entry(document_id).or_default().deltas.push(delta);
    }

    /// Owe the relay one change the pass wrote on this peer. It leaves at the
    /// end of the pass, through the send window (`SYNC-192`).
    fn owe_send(
        &mut self,
        document_id: Id<Document>,
        delta: ambre_core::Payload<ambre_core::DeltaBytes>,
    ) {
        self.owed.entry(document_id).or_default().sends.push(delta);
    }

    /// Hand every document the pass wrote its owed answers (`ARCH-017`), then
    /// send what each window ended holding (`SYNC-193`).
    fn answer_pass(&mut self) {
        let owed: Vec<Id<Document>> = self.owed.keys().copied().collect();
        for document_id in owed {
            self.answer_document(document_id, AnswerFor::Open);
        }
        self.release_windows();
    }

    /// Send what each window holds once it ended (`SYNC-193`).
    fn release_windows(&mut self) {
        let now = self.clock.now();
        let due: Vec<Id<Document>> = self
            .docs
            .iter()
            .filter(|(_, doc)| doc.window.due().is_some())
            .map(|(id, _)| *id)
            .collect();
        for document_id in due {
            self.send_window(document_id, Vec::new(), WindowEnd::Due(now));
        }
        self.release_settings(now);
    }

    /// The earliest instant a window ends holding a delta, which the thread
    /// wakes for without a message (`SYNC-193`).
    fn send_due(&self) -> Option<Instant<PageLoad>> {
        self.docs
            .values()
            .filter_map(|doc| doc.window.due())
            .chain(
                self.settings
                    .as_ref()
                    .and_then(settings::SettingsSession::due),
            )
            .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
    }

    /// Send every delta each window holds, and what the pass owes: the
    /// session ends, so no later pass would send them (`SYNC-195`).
    fn flush_windows(&mut self) {
        let held: Vec<Id<Document>> = self.docs.keys().copied().collect();
        for document_id in held {
            let sends = self
                .owed
                .get_mut(&document_id)
                .map(|owed| std::mem::take(&mut owed.sends))
                .unwrap_or_default();
            self.send_window(document_id, sends, WindowEnd::Flush);
        }
    }

    /// Offer `sends` to a document's window, and send what leaves as one
    /// delta where the deltas form one run (`SYNC-194`).
    fn send_window(
        &mut self,
        document_id: Id<Document>,
        sends: Vec<ambre_core::Payload<ambre_core::DeltaBytes>>,
        end: WindowEnd,
    ) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        let leaving = match end {
            WindowEnd::Due(now) => doc.window.offer(now, sends),
            WindowEnd::Flush => {
                let mut leaving = doc.window.flush();
                leaving.extend(sends);
                leaving
            }
        };
        for payload in send_window::merge(doc.state.crdt(), leaving) {
            tracing::debug!(
                "[Logic->Sync] pushing SendUpdate doc={document_id} delta_size={}",
                payload.len().get(),
            );
            // A document command carries no activity summary: only Murmure
            // writes one today (the Murmure messages spec).
            self.send_to_sync(SyncCommand::SendUpdate {
                document_id,
                payload,
                summary: None,
            });
        }
    }

    /// Hand one document what it is owed: its layout when that changed, then
    /// what local persistence needs. The view comes first, since the keystroke
    /// waits on it and the save does not.
    ///
    /// The save is the pass's deltas. A snapshot takes their place when one
    /// was asked for, once the log is long enough, or when a close finds the
    /// log holding anything. A document already closed is owed nothing.
    fn answer_document(&mut self, document_id: Id<Document>, moment: AnswerFor) {
        let owed = self.owed.remove(&document_id).unwrap_or_default();
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        if owed.layout
            && let Some(event) = doc.state.layout_event()
        {
            self.send_to_ui(UiEvent::Viewport { document_id, event });
        }
        // The changes leave for the relay after the view, through the window.
        // A document that closes sends its whole window first (`SYNC-195`).
        let end = match moment {
            AnswerFor::Open => WindowEnd::Due(self.clock.now()),
            AnswerFor::Closing => WindowEnd::Flush,
        };
        self.send_window(document_id, owed.sends, end);
        // The pictures that layout carries, and those a command asked for,
        // leave for the Sync worker after it.
        self.flush_prose_media(document_id);
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        let logged = doc
            .logged
            .map(|n| n.plus(Count::<LoggedDeltas>::of(owed.deltas.len())));
        let written = !owed.deltas.is_empty();
        let compact = owed.snapshot
            || match logged {
                None => written,
                Some(n) => {
                    n > DELTAS_PER_SNAPSHOT
                        || (moment == AnswerFor::Closing && n > Count::<LoggedDeltas>::ZERO)
                }
            };
        if compact {
            doc.logged = Some(Count::<LoggedDeltas>::ZERO);
            let snapshot = doc.state.export_snapshot();
            self.send_to_persist(document_id, PersistWrite::Snapshot(snapshot));
        } else {
            doc.logged = logged;
            for delta in owed.deltas {
                // The store row is sealed next, so it leaves as bare bytes.
                self.send_to_persist(document_id, PersistWrite::Delta(delta));
            }
        }
    }

    fn send_to_sync(&self, cmd: SyncCommand) {
        if let Err(error) = self.to_sync.send(cmd) {
            tracing::warn!("[Logic->Sync] not delivered: {error:?}");
        }
    }

    /// Hand one write to the Main thread for local persistence. Best-effort: a
    /// dropped receiver only means no local save, so it is non-fatal.
    fn send_to_persist(&self, document_id: Id<Document>, write: PersistWrite) {
        if self.to_persist.send((document_id, write)).is_err() {
            tracing::warn!("[Logic->Persist] receiver dropped, write not saved");
        }
    }
}

impl LogicState {
    /// Apply the messages already queued on both channels, then answer.
    ///
    /// The pass takes only what waited when it began. A sender that never
    /// pauses therefore delays the answer by one queue's worth, not forever.
    ///
    /// A board whose import was running when the pass began then takes one
    /// more slice of it (`ARCH-030`). An import the pass started already
    /// applied its first slice, so no pass applies two. A history replay
    /// takes its next slice the same way (`SYNC-131`), and a deck export
    /// records its next page (`toile-pdf-export`).
    fn drain_pass(&mut self, from_ui: &Receiver<LogicCommand>, from_sync: &Receiver<LogicEvent>) {
        let importing = self.boards_with_pending_work();
        let replaying = self.docs_replaying();
        let exporting = self.decks_exporting();
        for command in from_ui.try_iter_now() {
            self.handle_logic_command(command);
        }
        for event in from_sync.try_iter_now() {
            self.handle_logic_event(event);
        }
        self.take_converted();
        for document_id in importing {
            self.resume_import(document_id);
        }
        for document_id in replaying {
            self.resume_replay(document_id);
        }
        for document_id in exporting {
            self.resume_deck_export(document_id);
        }
        // Every conversion of the pass ran: a module that grew gives its
        // memory back now (`ARCH-125`).
        self.converters.give_back();
        self.answer_pass();
    }
}

/// The worker's clock, in milliseconds, or `None` off the browser.
#[cfg(target_arch = "wasm32")]
fn pass_clock() -> Option<Instant<PageLoad>> {
    let performance = js_sys::Reflect::get(&js_sys::global(), &"performance".into()).ok()?;
    let now = js_sys::Reflect::get(&performance, &"now".into()).ok()?;
    let now: js_sys::Function = wasm_bindgen::JsCast::dyn_into(now).ok()?;
    now.call0(&performance)
        .ok()?
        .as_f64()
        .map(Instant::<PageLoad>::new)
}

#[cfg(not(target_arch = "wasm32"))]
fn pass_clock() -> Option<Instant<PageLoad>> {
    None
}

/// Stamp one pass on the worker's timeline as `ambre:logic-pass`, beside the
/// keystroke probes of the view (`ambre-spec-budgets.md` section 1). It is
/// read on the worker's own clock, so it says how long the pass took, never
/// when against the view's marks.
#[cfg(target_arch = "wasm32")]
fn stamp_pass(start: Option<Instant<PageLoad>>) {
    let (Some(start), Some(end)) = (start, pass_clock()) else {
        return;
    };
    let Ok(performance) = js_sys::Reflect::get(&js_sys::global(), &"performance".into()) else {
        return;
    };
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"start".into(), &start.get().into());
    let _ = js_sys::Reflect::set(&options, &"end".into(), &end.get().into());
    let Ok(measure) = js_sys::Reflect::get(&performance, &"measure".into()) else {
        return;
    };
    let Ok(measure) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(measure) else {
        return;
    };
    let _ = measure.call2(&performance, &"ambre:logic-pass".into(), &options);
}

#[cfg(not(target_arch = "wasm32"))]
fn stamp_pass(_start: Option<Instant<PageLoad>>) {}

// -----------------------------------------------------------------------------
// Entry point: drain both inbound queues, then park on the doorbell.
// -----------------------------------------------------------------------------

/// Run the Logic thread to completion.
///
/// Binds `bell`, the doorbell both inbound queues ring, then loops. While
/// nothing is queued it parks. Once a message is queued it applies every
/// message waiting, then answers each document it wrote once (`ARCH-017`).
/// Exits when **both** inbound queues are drained and disconnected (the UI
/// thread and the Sync relay both gone).
///
/// Parking is `Atomics.wait` on this worker, which the browser allows off the
/// main thread. A send from the main thread unparks it with `Atomics.notify`,
/// and never waits itself (`ARCH-022`).
pub fn run(
    bell: Doorbell,
    from_ui: Receiver<LogicCommand>,
    to_ui: WorkerSender<UiEvent>,
    to_sync: WorkerSender<SyncCommand>,
    from_sync: Receiver<LogicEvent>,
    to_persist: WorkerSender<(Id<Document>, PersistWrite)>,
    converter: converter_thread::ConverterThreads,
) {
    tracing::info!("Ambre Logic thread starting");
    let Some(waiter) = bell.bind() else {
        // The thread cannot wait for work, so it ends here. The UI thread
        // hears why before the channels close (`ARCH-009`).
        tracing::error!("Ambre Logic thread: the doorbell is bound to another thread");
        let _ = to_ui.try_send(UiEvent::FatalError {
            cause: ambre_bus::FatalCause::DoorbellTaken,
        });
        return;
    };
    let mut state = LogicState::new(to_ui, to_sync, to_persist);
    state.offload = converter_thread::Offload::started(converter);
    state.clock = SendClock::Live;

    loop {
        // A board still importing brings the loop back without a message: the
        // next pass applies its next slice (`ARCH-030`).
        // An answer of the converter thread rings the same bell (`ARCH-098`).
        // A job in flight bounds the park, so a thread that never answers
        // trips its deadline with nothing queued (`ARCH-108`).
        while from_ui.is_empty()
            && from_sync.is_empty()
            && !state.has_pending_work()
            && !state.offload.has_answers()
            && !state.offload.is_due(converter_thread::now())
        {
            if from_ui.is_disconnected() && from_sync.is_disconnected() {
                // Re-check: a last message may have landed before the drop.
                if from_ui.is_empty() && from_sync.is_empty() {
                    tracing::info!(
                        "Ambre Logic thread exiting (both inbound channels disconnected)"
                    );
                    // Dropping `state` closes the outbound senders, which the
                    // UI thread and the Sync relay observe as `Disconnected`.
                    return;
                }
                break;
            }
            // A window holding a delta brings the loop back at its end, with
            // no message (`SYNC-193`). A job in flight bounds the park at its
            // deadline (`ARCH-108`). The nearer of the two wins.
            let send_in = match (state.send_due(), state.clock.now()) {
                (Some(due), Some(now)) if due <= now => break,
                (Some(due), Some(now)) => Some(
                    std::time::Duration::try_from_secs_f64(
                        (due.since_epoch() - now.since_epoch()).get() / 1_000.0,
                    )
                    .unwrap_or(std::time::Duration::ZERO),
                ),
                _ => None,
            };
            let offload_in = state.offload.wake_in(converter_thread::now());
            match (send_in, offload_in) {
                (Some(a), Some(b)) => waiter.wait_at_most(a.min(b)),
                (Some(timeout), None) | (None, Some(timeout)) => waiter.wait_at_most(timeout),
                (None, None) => waiter.wait(),
            }
        }
        let start = pass_clock();
        state.drain_pass(&from_ui, &from_sync);
        stamp_pass(start);
    }
}

/// An outbound link for a test, wide enough that no test fills it. No thread
/// binds its bell, so a full one hands the value back instead of parking.
#[cfg(test)]
fn test_link<T>() -> (WorkerSender<T>, Receiver<T>) {
    ambre_bus::conduit::to_main(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<4096>(),
        &Doorbell::new(),
    )
}

/// A delta the relay delivers at `seq`, signed under the one PeerID its
/// operations carry, as Sync would hand it over.
#[cfg(test)]
fn remote_delta(
    seq: u64,
    payload: ambre_core::Payload<ambre_core::DeltaBytes>,
) -> ambre_bus::SignedDelta {
    let peer = loro::LoroDoc::decode_import_blob_meta(payload.as_bytes(), false)
        .ok()
        .and_then(|meta| meta.partial_end_vv.keys().next().copied())
        .unwrap_or_default();
    ambre_bus::SignedDelta {
        seq: ambre_core::Seq::<ambre_core::Relay>::new(seq),
        payload,
        nonce: FixedBytes::from_array([0; 16]),
        peer: ambre_core::PeerId::new(peer),
        user: None,
        summary: None,
    }
}

/// `ARCH-009`: a Logic thread that cannot bind its doorbell says so to the
/// UI thread before it returns. `ARCH-015`: on that way out it sends nothing
/// to the relay and writes nothing to local persistence.
#[cfg(test)]
#[test]
fn a_logic_thread_that_cannot_wait_emits_a_fatal_event() {
    let bell = Doorbell::new();
    let taken = bell.clone();
    let bound = std::thread::spawn(move || taken.bind().is_some()).join();
    assert!(matches!(bound, Ok(true)), "another thread holds the bell");
    let (_from_ui_tx, from_ui) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let (to_ui, ui) = test_link();
    let (to_sync, sync) = test_link();
    let (_from_sync_tx, from_sync) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let (to_persist, persist) = test_link();
    run(
        bell,
        from_ui,
        to_ui,
        to_sync,
        from_sync,
        to_persist,
        converter_thread::ConverterThreads::on_demand(converter_thread::ConverterSpawner::new(
            move || Some(converter_thread::converter_channels(&Doorbell::new()).0),
        )),
    );
    let told: Vec<_> = ui.try_iter().collect();
    assert!(
        matches!(told.as_slice(), [UiEvent::FatalError { .. }]),
        "one fatal event, then the end: {told:?}"
    );
    assert!(
        sync.try_recv().is_err(),
        "the failing thread sent to the relay"
    );
    assert!(
        persist.try_recv().is_err(),
        "the failing thread wrote the document"
    );
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "pass_tests.rs"]
mod pass_tests;

/// The unit tests of this module.
#[cfg(test)]
#[path = "authorship_tests.rs"]
mod authorship_tests;
