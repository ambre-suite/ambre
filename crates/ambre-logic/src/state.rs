//! The Logic thread's state, and what one pass owes each document it wrote.

use super::*;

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
pub(super) enum AnswerFor {
    /// At the end of a pass, with the document still open.
    Open,
    /// As it closes: a log holding anything becomes a snapshot.
    Closing,
}

/// Where a create the launcher asked for stands (`BUS-047`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Creation {
    /// The document waits for its session identity, which its first state
    /// is written under.
    Opening(DocType),
    /// The same wait, for a file that landed (`DOCFILE-024`).
    Landing(DocType),
    /// The first state left for the local store, which has yet to answer.
    Storing(DocType),
}

/// All mutable state owned by the Logic thread.
pub(super) struct LogicState {
    /// Outbound queue: Logic -> UI Thread.
    to_ui: WorkerSender<UiEvent>,
    /// Outbound queue: Logic -> Sync (drained by the Main thread, relayed to
    /// the Sync worker via postMessage).
    pub(super) to_sync: WorkerSender<SyncCommand>,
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
    pub(super) docs: HashMap<Id<Document>, LiveDoc>,
    /// The Murmure runtime: every open channel, space and direct message
    /// request, routed to from the dispatch alone (`ARCH-121`).
    pub(super) murmure: dispatch::Murmure,
    /// The images fetched for a preview the relay has not answered, each
    /// with the channel whose view asked.
    pub(super) picturing:
        HashMap<Seq<Request>, (Id<Channel>, ambre_core::Validated<ambre_bus::ContentHash>)>,
    /// The copies with a file on its way, each with its document.
    /// They outlive it: a paste may come once it closed.
    pub(super) copying: HashMap<Seq<Request>, (Id<Document>, crate::data::media::Copying)>,
    /// Canonical per-user identifier, captured from `LogicEvent::SessionReady`
    /// `None` until the session is authenticated. Seeded into every open
    /// `DocState` on arrival, and into any document opened afterwards. An app
    /// that keys per-user state (Toile reactions, presence identity) always has
    /// it before the first edit.
    pub(super) my_user_id: Option<Id<User>>,
    /// The session's display name, from the same `SessionReady`. Seeded into a
    /// document opened afterwards, so a board opened later still labels this
    /// peer's cursor (`TOILE-UI-076`).
    pub(super) my_display_name: Option<ambre_core::Validated<ambre_core::DisplayName>>,
    /// P3 responses this Logic thread issued on behalf of a document
    /// (`toile-media`). A `Seq<Request>` present here routes its answering
    /// `RestEvent` (or correlated `ApiError`) back into the owning engine,
    /// instead of forwarding it to the UI. UI-issued requests are absent from
    /// this map and forward verbatim, exactly as before. An entry is inserted
    /// when a `ToileRequest` is lowered and removed when its response arrives.
    pub(super) rest_routes: HashMap<Seq<Request>, Id<Document>>,
    /// Sealed `.ambre` exports awaiting the Sync worker's answer
    /// (`DOCFILE-014`): the document whose file the worker holds, and the name
    /// the download will carry. A separate map from
    /// [`rest_routes`](Self::rest_routes) because the answer is not the
    /// engine's. The engine never learns of the seal, and the response becomes
    /// a display event here.
    ///
    /// Cleared with the document that owns it, so a seal outlived by its
    /// document answers nothing rather than downloading into a closed tab.
    pub(super) pending_seals: HashMap<Seq<Request>, PendingSeal>,
    /// Every font face the Main thread has fetched and shipped over
    /// (`LogicCommand::LoadFonts`), so a document opened later gets the same
    /// set (`CANVAS-067`, `PROSE-115`). The Logic thread cannot fetch, so this
    /// is the whole of what it can measure on.
    ///
    /// The one copy of each face on this thread (`CANVAS-097`). Every document
    /// and the export context hold handles on it, never bytes of their own. A
    /// context built later, for an export, seeds itself from here.
    pub(super) faces: ambre_draw::FaceRegistry,
    /// The reader's own locale and convention (`LogicCommand::SetReaderLocale`),
    /// so a document opened later reads under the same convention.
    pub(super) reader_locale: ambre_client_core::ReaderLocale,
    /// The reader's personal dictionary, as the settings last read it, so a
    /// document opened later checks under it too (`SETTINGS-071`).
    pub(super) personal_dictionary: ambre_client_core::PersonalDictionary,
    /// What the punctuation the reader types in Prose becomes
    /// (`SETTINGS-081`).
    pub(super) punctuation: ambre_client_core::TypedPunctuation,
    /// The settings document of the signed-in user, once the relay named it
    /// (`ambre-spec-user-settings.md`).
    pub(super) settings: Option<settings::SettingsSession>,
    /// Whether the store answered which settings document this device kept
    /// (`SETTINGS-031`).
    pub(super) kept_settings: settings_flow::KeptSettings,
    /// The changes of the view made before the relay named the settings
    /// document, in memory alone (`SETTINGS-058`, `SETTINGS-060`).
    pub(super) held_settings: settings::HeldChanges,
    /// The inviters of the account, between the opens that prove them, the
    /// settings document and the other threads (`SYNC-432`, `SYNC-433`).
    pub(super) account_inviters: account_inviters::AccountInviters,
    /// Whether a change of the interface language waits for the local copy
    /// to hold it before the page reloads (`SETTINGS-062`).
    pub(super) settings_reload: settings_flow::SettingsReload,
    /// The locale each document this reader created waits to be seeded with,
    /// until it opens (`LOCALE-019`).
    pub(super) locale_seeds: HashMap<Id<Document>, ambre_client_core::DocumentLocale>,
    /// The documents the launcher asked this thread to create, until the
    /// local store answers for their first state (`BUS-047`).
    pub(super) creating: HashMap<Id<Document>, Creation>,
    /// The copies on their way (`DUP-001`).
    pub(super) duplicates: Vec<duplicate::Duplicate>,
    /// The documents a copy alone holds in memory, which no view shows.
    pub(super) unseen: HashSet<Id<Document>>,
    /// The deletes of copies that failed, whose answers no view awaits.
    pub(super) discards: HashSet<Seq<Request>>,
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
    pub(super) export_cx: Option<parley::FontContext>,
    /// The converter modules, each loaded on the first command of its
    /// family, and the commands that wait for them (`converting`).
    pub(super) converters: converting::Converters,
    /// The jobs the converter thread runs for this thread (`ARCH-098`).
    pub(super) offload: converter_thread::Offload,
    /// What each document written during the current pass is owed once the
    /// pass ends: a layout, a snapshot, or both (`ARCH-017`). A burst of
    /// keystrokes then costs one layout and one export, not one per key.
    pub(super) owed: HashMap<Id<Document>, Owed>,
    /// The clock the send window reads (`SYNC-193`).
    pub(super) clock: SendClock,
    /// The clock that dates a version (`VERSION-003`).
    pub(super) wall: versions::WallClock,
    /// The documents that left memory when their view closed, each with the
    /// horizon its local copy holds. Sync keeps a light subscription for each
    /// (`RESID-004`), and a reopen resumes after the horizon (`RESID-010`).
    pub(super) evicted: HashMap<Id<Document>, Seq<Relay>>,
    /// The documents that open again, since the user got the right to write
    /// back after a refusal (`BUS-053`).
    pub(super) reopening: HashSet<Id<Document>>,
    /// The documents whose unsent change the browser refuses to store. While
    /// any is, no local edit is taken (`RESID-018`).
    pub(super) store_full: HashSet<Id<Document>>,
}

/// A sealed export waiting for the Sync worker's bytes: the document it
/// belongs to, and the name of the file the download will carry.
pub(super) struct PendingSeal {
    pub(super) document_id: Id<Document>,
    pub(super) filename: ambre_client_core::ExportFilename,
}

/// The answers a document is owed at the end of a pass (`ARCH-017`).
#[derive(Default)]
pub(super) struct Owed {
    /// The view's layout, handed over when it changed.
    layout: bool,
    /// What the view is told since the pass first changed the text of a Prose
    /// document. It leaves with the layout (`ARCH-151`).
    held: Vec<UiEvent>,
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
pub(super) enum SendClock {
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
    pub(super) fn now(self) -> Option<Instant<PageLoad>> {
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
    pub(super) fn new(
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
            copying: HashMap::new(),
            my_user_id: None,
            my_display_name: None,
            rest_routes: HashMap::new(),
            pending_seals: HashMap::new(),
            faces: ambre_draw::FaceRegistry::new(),
            reader_locale: ambre_client_core::ReaderLocale::default(),
            personal_dictionary: ambre_client_core::PersonalDictionary::default(),
            punctuation: ambre_client_core::TypedPunctuation::default(),
            settings: None,
            kept_settings: settings_flow::KeptSettings::Reading,
            held_settings: settings::HeldChanges::default(),
            account_inviters: account_inviters::AccountInviters::default(),
            settings_reload: settings_flow::SettingsReload::NotOwed,
            locale_seeds: HashMap::new(),
            creating: HashMap::new(),
            duplicates: Vec::new(),
            unseen: HashSet::new(),
            discards: HashSet::new(),
            export_cx: None,
            converters: converting::Converters::default(),
            offload: converter_thread::Offload::default(),
            owed: HashMap::new(),
            clock: SendClock::Unread,
            wall: versions::WallClock::Unread,
            evicted: HashMap::new(),
            reopening: HashSet::new(),
            store_full: HashSet::new(),
        }
    }

    // -- Outbound --------------------------------------------------------------

    pub(super) fn send_to_ui(&self, event: UiEvent) {
        if let Err(error) = self.to_ui.send(event) {
            tracing::warn!("[Logic->UI] not delivered: {error:?}");
        }
    }

    /// Tell the view of a document one thing.
    ///
    /// A change of a Prose text waits for the end of the pass, and so does all
    /// that follows it. The view would otherwise act on a key between the
    /// change and the layout made with it (`ARCH-151`).
    pub(super) fn tell_view(&mut self, document_id: Id<Document>, event: UiEvent) {
        use ambre_prose::message::ProseEvent::{Synced, TextChanged};
        let held = self
            .owed
            .get(&document_id)
            .is_some_and(|owed| !owed.held.is_empty());
        let changes = matches!(
            event,
            UiEvent::Viewport {
                event: AppEvent::Prose(TextChanged { .. } | Synced { .. }),
                ..
            }
        );
        if held || changes {
            self.owed.entry(document_id).or_default().held.push(event);
        } else {
            self.send_to_ui(event);
        }
    }

    /// Lay a document out, then hand the view what was held and the new layout
    /// together.
    pub(super) fn show_document(&mut self, document_id: Id<Document>) {
        let layout = self
            .docs
            .get_mut(&document_id)
            .and_then(|doc| doc.state.layout_event());
        self.release_held(document_id);
        if let Some(event) = layout {
            self.send_to_ui(UiEvent::Viewport { document_id, event });
        }
    }

    /// Hand the view what the pass held for it.
    fn release_held(&mut self, document_id: Id<Document>) {
        let owed = self.owed.get_mut(&document_id);
        let held = owed.map_or_else(Vec::new, |owed| std::mem::take(&mut owed.held));
        for event in held {
            self.send_to_ui(event);
        }
    }

    /// Owe the view a document's layout. Called after every path that writes
    /// the document or its faces, so the view never lays text out itself
    /// (`PROSE-UI-006`). The layout leaves once, when the pass ends.
    pub(super) fn owe_layout(&mut self, document_id: Id<Document>) {
        self.owed.entry(document_id).or_default().layout = true;
    }

    /// Owe local persistence a snapshot of a document the pass changed.
    pub(super) fn owe_snapshot(&mut self, document_id: Id<Document>) {
        self.owed.entry(document_id).or_default().snapshot = true;
    }

    /// Owe local persistence one change the pass made to a document.
    pub(super) fn owe_delta(
        &mut self,
        document_id: Id<Document>,
        delta: ambre_core::Payload<ambre_core::DeltaBytes>,
    ) {
        self.owed.entry(document_id).or_default().deltas.push(delta);
    }

    /// Owe the relay one change the pass wrote on this peer. It leaves at the
    /// end of the pass, through the send window (`SYNC-192`).
    pub(super) fn owe_send(
        &mut self,
        document_id: Id<Document>,
        delta: ambre_core::Payload<ambre_core::DeltaBytes>,
    ) {
        self.owed.entry(document_id).or_default().sends.push(delta);
    }

    /// Hand every document the pass wrote its owed answers (`ARCH-017`), then
    /// send what each window ended holding (`SYNC-193`).
    pub(super) fn answer_pass(&mut self) {
        let owed: Vec<Id<Document>> = self.owed.keys().copied().collect();
        for document_id in owed {
            self.answer_document(document_id, AnswerFor::Open);
        }
        self.release_windows();
    }

    /// Send what each window holds once it ended (`SYNC-193`).
    pub(super) fn release_windows(&mut self) {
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
    pub(super) fn send_due(&self) -> Option<Instant<PageLoad>> {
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
    pub(super) fn flush_windows(&mut self) {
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

    /// Forgets what waits to leave for the relay, which holds the document no
    /// more. The local store keeps each of those changes (`RESID-048`).
    pub(super) fn drop_sends(&mut self, document_id: Id<Document>) {
        if let Some(owed) = self.owed.get_mut(&document_id) {
            owed.sends.clear();
        }
        if let Some(doc) = self.docs.get_mut(&document_id) {
            doc.window.flush();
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
        if doc.standing != Standing::Readable {
            // Nothing leaves a document this build cannot read (`RESID-053`).
            doc.window.flush();
            return;
        }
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
    pub(super) fn answer_document(&mut self, document_id: Id<Document>, moment: AnswerFor) {
        if self.owed.get(&document_id).is_some_and(|owed| owed.layout) {
            self.show_document(document_id);
        } else {
            // A slice of an import owes no layout before its last one.
            self.release_held(document_id);
        }
        let owed = self.owed.remove(&document_id).unwrap_or_default();
        if !self.docs.contains_key(&document_id) {
            return;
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
        // The state is not the document, so the copy of the device stays
        // (`RESID-053`).
        if doc.standing != Standing::Readable {
            return;
        }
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

    pub(super) fn send_to_sync(&self, cmd: SyncCommand) {
        if let Err(error) = self.to_sync.send(cmd) {
            tracing::warn!("[Logic->Sync] not delivered: {error:?}");
        }
    }

    /// Hand one write to the Main thread for local persistence. Best-effort: a
    /// dropped receiver only means no local save, so it is non-fatal.
    pub(super) fn send_to_persist(&self, document_id: Id<Document>, write: PersistWrite) {
        if self.to_persist.send((document_id, write)).is_err() {
            tracing::warn!("[Logic->Persist] receiver dropped, write not saved");
        }
    }
}
