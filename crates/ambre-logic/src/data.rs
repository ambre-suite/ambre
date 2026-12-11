// ambre-logic/src/data.rs
// ============================================================================
// Application data plane: route typed app commands to a document's state, apply
// remote CRDT deltas / ephemeral payloads, and export snapshots for compaction.
// All methods borrow `LogicState` and emit through its outbound senders.
// ============================================================================

use super::*;
// The deck's PDF export is answered here rather than inside `ToileState`.
// This file therefore names the two Toile bus types the rest of the module
// reaches only through `AppCommand` / `AppEvent`. A command that needs the
// converter module waits in `converting` first.
use ambre_bus::Mutation;
use ambre_bus::interop::{
    Direction, ExportedFile, FileFormat, InteropAnswer, InteropError, InteropRequest,
};
use ambre_bus::sync_warning::SyncWarningCode;
use ambre_toile::message::{ToileCommand, ToileEvent, ToileExport, ToileReport};

use ambre_core::LoroPayloadRef;

/// The exports of the data plane and the files they answer with.
mod export;
/// The restore, the creation and the seed of a document.
mod lifecycle;
/// Signed deltas, ephemerals, peers and snapshots from the other side.
mod remote;

pub(crate) use export::deck_file_answer;

impl LogicState {
    /// Route a typed application command to its document's state, send display
    /// events to the UI Thread, and forward CRDT/ephemeral payloads to Sync.
    ///
    /// The registry is **flat**. A document embedded in a Toile via a `doc_embed`
    /// is an ordinary entry here, keyed by its own `Id<Document>`. Its commands
    /// arrive addressed straight to it. Nesting adds no routing step. The child's
    /// view holds the child's id and emits through the same queue, so a command
    /// never travels through the parent.
    pub(crate) fn handle_app_command(&mut self, document_id: Id<Document>, command: AppCommand) {
        // The store refuses an unsent change: an edit taken now could be lost
        // with it (`RESID-018`). Reading, selecting and scrolling still pass.
        if command.is_mutating() && self.edits_paused() {
            tracing::warn!("Logic: dropping an edit on doc {document_id}: the local store is full");
            return;
        }
        // A running sheet export lets a scroll and a selection through. Any
        // other command could change what a page shows, so the export lands
        // whole first (`ARCH-031`).
        if let AppCommand::Trame(cmd) = &command
            && !cmd.lets_print_run()
        {
            self.settle_trame_print(document_id);
        }
        let Some(doc) = self.docs.get_mut(&document_id) else {
            tracing::warn!("Logic: no live document {document_id} for app command");
            return;
        };

        // Role gate (architecture): a read-only caller never reaches the
        // engine with a mutating command, so we do not offer an edit the server
        // would reject. UX only -- the server re-checks every write and stays the
        // sole authority. Read-only and ephemeral commands still pass, so a
        // viewer keeps scrolling, selecting, copying and showing a cursor.
        if command.is_mutating() && !doc.role.can_write_document() {
            tracing::warn!(
                "Logic: dropping mutating command on doc {document_id}: role {:?} is not writable",
                doc.role,
            );
            return;
        }
        // No edit before the session identity (`AUTHOR-002`): it would be
        // written under a PeerID no delta of this session may carry
        // (`AUTHOR-008`). Sync issues the identity as it handles the open, and
        // the edit is applied under it then (`AUTHOR-026`, `AUTHOR-029`).
        if command.is_mutating() && doc.identity.is_none() {
            if ambre_core::Count::of(doc.held_edits.len()) < HELD_EDITS_LIMIT {
                doc.held_edits.push(command);
            } else {
                tracing::warn!(
                    "Logic: dropping mutating command on doc {document_id}: {HELD_EDITS_LIMIT} \
                     edits already wait for the session identity"
                );
            }
            return;
        }
        // A command that reads or writes a file runs through the converter
        // module of its family. This thread loads it on the first such command
        // (`ARCH-081`). The deck's PDF export also needs the base font
        // faces the Main thread fetched at boot, which live here
        // (`toile-pdf-export`).
        if let Some(family) = converting::needs_converter(&command) {
            self.convert_for(family, document_id, command);
            return;
        }
        // The PNG export records its page here, beside the base font faces,
        // and the converter thread rasterizes it (`toile-import-export`). Its job
        // asks for the module itself, so no command waits on it.
        if let AppCommand::Toile(ToileCommand::Interop(InteropRequest::Export(ToileExport::Png(
            scope,
        )))) = command
        {
            self.export_toile_png(document_id, &scope);
            return;
        }
        // The native file is the same operation whichever engine owns the
        // document, so the two variants are intercepted together rather than
        // implemented twice (`DOCFILE-007`).
        if matches!(
            command,
            AppCommand::Toile(ToileCommand::Interop(InteropRequest::Export(
                ToileExport::Ambre
            ))) | AppCommand::Trame(ambre_trame::message::TrameCommand::Interop(
                InteropRequest::Export(ambre_trame::message::TrameExport::Ambre)
            )) | AppCommand::Prose(ambre_prose::message::ProseCommand::Interop(
                InteropRequest::Export(ambre_prose::message::ExportFormat::Ambre)
            ))
        ) {
            self.export_ambre_file(document_id);
            return;
        }
        // The sealed file is the same operation once more, and intercepted in
        // the same place for the same reason (`DOCFILE-007`, `DOCFILE-014`).
        // Matched by value rather than by discriminant: this moves the
        // passphrase out of the command and sends it no further than Sync.
        let command = match command {
            AppCommand::Toile(ToileCommand::Interop(InteropRequest::Export(
                ToileExport::AmbreSealed { passphrase },
            )))
            | AppCommand::Trame(ambre_trame::message::TrameCommand::Interop(
                InteropRequest::Export(ambre_trame::message::TrameExport::AmbreSealed {
                    passphrase,
                }),
            )) => {
                self.export_ambre_file_sealed(document_id, passphrase);
                return;
            }
            other => other,
        };
        let doc = &mut doc.state;

        // Each arm produces the same triple: display events, an optional CRDT
        // `update`, an optional `ephemeral` payload. The fan-out to UI / Sync /
        // persist is therefore factored into `dispatch_outcome`. That keeps the
        // arms to the single differing line (which `state` and which `AppEvent`
        // wrap).
        match (doc, command) {
            (DocState::Trame(state), AppCommand::Trame(cmd)) => {
                let outcome = state.handle_command(cmd);
                self.dispatch_outcome(
                    document_id,
                    outcome.display.into_iter().map(AppEvent::Trame).collect(),
                    outcome.update,
                    outcome.ephemeral,
                    // Trame issues no service-plane requests (no interop plane).
                    Vec::new(),
                );
            }
            (DocState::Toile(state), AppCommand::Toile(cmd)) => {
                let outcome = state.handle_command(cmd);
                self.dispatch_outcome(
                    document_id,
                    outcome.display.into_iter().map(AppEvent::Toile).collect(),
                    outcome.update,
                    outcome.ephemeral,
                    outcome.requests,
                );
            }
            (DocState::Prose(state), AppCommand::Prose(cmd)) => {
                let outcome = state.handle_view_command(cmd);
                self.dispatch_outcome(
                    document_id,
                    outcome.display.into_iter().map(AppEvent::Prose).collect(),
                    outcome.update,
                    outcome.ephemeral,
                    // Prose's own media requests leave with the pass's
                    // answers (`flush_prose_media`).
                    Vec::new(),
                );
                self.owe_layout(document_id);
            }
            // A mismatched (state, command) pair is impossible by routing. The
            // `document_id` selects a single `DocState`, and the UI only ever
            // sends the matching `AppCommand` variant for that document.
            (state, command) => tracing::warn!(
                "Logic: mismatched (state, command) pair for doc {document_id}: {:?} / {:?}",
                std::mem::discriminant(state),
                std::mem::discriminant(&command),
            ),
        }
    }

    /// The documents a conversion is still being applied to: a board, a
    /// workbook or a Prose document (`ARCH-030`).
    pub(crate) fn boards_with_pending_work(&self) -> Vec<Id<Document>> {
        self.docs
            .iter()
            .filter(|(_, doc)| state_has_pending_work(&doc.state))
            .map(|(id, _)| *id)
            .collect()
    }

    /// Whether any board still has an import to apply, or a deck export to
    /// record. The loop then comes back without waiting for a message
    /// (`ARCH-030`, `toile-pdf-export`).
    pub(crate) fn has_pending_work(&self) -> bool {
        self.docs.values().any(|doc| {
            !doc.replay.is_empty()
                || doc.deck_export.as_deref().is_some_and(|recording| {
                    deck_export::stage(recording) == deck_export::Stage::Recording
                })
                || state_has_pending_work(&doc.state)
        })
    }

    /// Apply the next slice of a board's running import and fan it out
    /// (`ARCH-030`). A document with nothing running answers nothing.
    pub(crate) fn resume_import(&mut self, document_id: Id<Document>) {
        match self.docs.get_mut(&document_id).map(|d| &mut d.state) {
            Some(DocState::Toile(state)) if state.has_pending_work() => {
                let outcome = state.resume();
                self.dispatch_toile_outcome(document_id, outcome);
            }
            // A sheet's PDF export, one page per pass (`ARCH-030`).
            Some(DocState::Trame(state)) if state.is_printing() => {
                self.run_trame_print(document_id, ambre_trame::PrintPace::Slice);
            }
            // An Excel import, one slice per pass.
            Some(DocState::Trame(state)) if state.has_pending_work() => {
                let outcome = state.resume();
                self.dispatch_trame_outcome(document_id, outcome);
            }
            // A Prose import or export, one slice per pass.
            Some(DocState::Prose(_)) => self.run_prose_conversion(document_id, Pace::Slice),
            _ => {}
        }
    }

    /// Take `pace` of a Prose document's running conversion, and fan it
    /// out. The module call it ends on leaves for the converter thread.
    fn run_prose_conversion(&mut self, document_id: Id<Document>, pace: Pace) {
        let Some(DocState::Prose(state)) = self.docs.get_mut(&document_id).map(|d| &mut d.state)
        else {
            return;
        };
        if !state.has_pending_work() {
            return;
        }
        let outcome = match pace {
            Pace::Slice => state.resume_conversion(),
            Pace::Whole => state.settle_conversion(),
        };
        // A layout measures the whole document, so one per slice would cost
        // the import the square of its length. The view is owed one when the
        // conversion ends, and a page it asks for meanwhile is served.
        let ended = !state.has_pending_work();
        self.dispatch_outcome(
            document_id,
            outcome.display.into_iter().map(AppEvent::Prose).collect(),
            outcome.update,
            outcome.ephemeral,
            Vec::new(),
        );
        // The walk of a text export or the pages of a PDF that ended owe the
        // converter thread their write.
        self.offload_prose_files(document_id);
        if ended {
            self.owe_layout(document_id);
        }
    }

    /// Land a board's running import whole, now (`ARCH-031`). Called
    /// before what reads the board here rather than in the engine: the exports
    /// this thread serves itself, a remote delta, and a close. A remote delta
    /// merged mid-import would also end the import's undo group in Loro.
    ///
    /// A history replay still being imported lands whole first too
    /// (`SYNC-131`).
    pub(crate) fn settle_import(&mut self, document_id: Id<Document>) {
        self.settle_replay(document_id);
        self.settle_board_import(document_id);
    }

    /// Land a board's running import whole, now: [`settle_import`] without
    /// the replay, for the import of one replay slice.
    ///
    /// [`settle_import`]: Self::settle_import
    fn settle_board_import(&mut self, document_id: Id<Document>) {
        self.settle_trame_print(document_id);
        match self.docs.get_mut(&document_id).map(|d| &mut d.state) {
            Some(DocState::Toile(state)) if state.has_pending_work() => {
                let outcome = state.settle();
                self.dispatch_toile_outcome(document_id, outcome);
            }
            Some(DocState::Trame(state)) if state.has_pending_work() => {
                let outcome = state.settle();
                self.dispatch_trame_outcome(document_id, outcome);
            }
            Some(DocState::Prose(_)) => self.run_prose_conversion(document_id, Pace::Whole),
            _ => {}
        }
    }

    /// Start a sheet's PDF export (`ARCH-030`). The pages are cut now,
    /// and each later pass of the loop draws one. A running import or an
    /// earlier export lands whole first. A refusal answers at once, by name.
    pub(crate) fn start_trame_print(
        &mut self,
        document_id: Id<Document>,
        options: ambre_trame::message::PdfExport,
    ) {
        self.settle_import(document_id);
        let fonts_ready = self.export_cx.is_some();
        let Some(DocState::Trame(state)) = self.docs.get_mut(&document_id).map(|d| &mut d.state)
        else {
            tracing::warn!("Logic: sheet PDF export asked of a document that is not a workbook");
            return;
        };
        // The faces are fetched once at boot, so a missing context is a race
        // with startup: the next attempt succeeds.
        let started = if fonts_ready {
            state.print_start(options)
        } else {
            Err(ambre_core::StopCause::FontsLoading)
        };
        if let Err(cause) = started {
            let answer = ambre_trame::TrameEvent::Interop(InteropAnswer::failed(
                Direction::Export,
                InteropError::Stopped(cause),
            ));
            self.dispatch_outcome(
                document_id,
                vec![AppEvent::Trame(answer)],
                None,
                None,
                Vec::new(),
            );
        }
    }

    /// Walk `pace` of a sheet's running PDF export, through the export
    /// context, and fan out what it answers. The write of the file leaves for
    /// the converter thread, and the Logic thread never waits for it
    /// (`ARCH-124`). The export writes nothing, so no slice carries a delta
    /// (`PDF-002`).
    pub(crate) fn run_trame_print(
        &mut self,
        document_id: Id<Document>,
        pace: ambre_trame::PrintPace,
    ) {
        let Self {
            docs, export_cx, ..
        } = self;
        let Some(DocState::Trame(state)) = docs.get_mut(&document_id).map(|d| &mut d.state) else {
            return;
        };
        if !state.is_printing() {
            return;
        }
        let outcome = match export_cx.as_mut() {
            Some(font_cx) => state.print_slice(font_cx, pace),
            None => state.print_stop(ambre_core::StopCause::FontsLoading),
        };
        self.dispatch_trame_outcome(document_id, outcome);
        // The last page owes the write of the file (`ARCH-124`).
        self.offload_trame_files(document_id);
    }

    /// Land a sheet's running PDF export whole, now: before a command that
    /// could change what a page shows, a remote delta, or a close.
    pub(crate) fn settle_trame_print(&mut self, document_id: Id<Document>) {
        self.run_trame_print(document_id, ambre_trame::PrintPace::Whole);
    }

    fn dispatch_trame_outcome(
        &mut self,
        document_id: Id<Document>,
        outcome: ambre_trame::TrameOutcome,
    ) {
        self.dispatch_outcome(
            document_id,
            outcome.display.into_iter().map(AppEvent::Trame).collect(),
            outcome.update,
            outcome.ephemeral,
            Vec::new(),
        );
    }

    fn dispatch_toile_outcome(
        &mut self,
        document_id: Id<Document>,
        outcome: ambre_toile::ToileOutcome,
    ) {
        // A sample this board sends ages the peers it knows, so the set of
        // collaborators may shrink with it.
        let aged = outcome.ephemeral.is_some();
        self.dispatch_outcome(
            document_id,
            outcome.display.into_iter().map(AppEvent::Toile).collect(),
            outcome.update,
            outcome.ephemeral,
            outcome.requests,
        );
        if aged {
            self.tell_peers(document_id);
        }
    }

    /// Fan an already-typed outcome out to the UI Thread (display events), to
    /// Sync (`SendUpdate` / `SendEphemeral`), and to local persistence, which
    /// logs the same delta. Shared by every `AppCommand` arm; the arm only
    /// decides which `AppEvent` variant wraps the display events.
    pub(crate) fn dispatch_outcome(
        &mut self,
        document_id: Id<Document>,
        display: Vec<AppEvent>,
        update: Option<ambre_core::Payload<ambre_core::DeltaBytes>>,
        ephemeral: Option<ambre_core::Payload<ambre_core::EphemeralBytes>>,
        requests: Vec<ToileRequest>,
    ) {
        for event in display {
            self.send_to_ui(UiEvent::Viewport { document_id, event });
        }
        if let Some(payload) = update {
            tracing::debug!(
                "[Logic] owing SendUpdate doc={document_id} delta_size={}",
                payload.len().get(),
            );
            // The delta that leaves for the relay is the one saved: it holds
            // every operation the command wrote. It is saved in its own pass,
            // and leaves through the send window (`SYNC-192`, `SYNC-196`).
            self.owe_delta(document_id, payload.clone());
            self.owe_send(document_id, payload);
        }
        if let Some(payload) = ephemeral {
            self.send_to_sync(SyncCommand::SendEphemeral {
                document_id,
                payload,
            });
        }
        // Lower each Toile-level service request to a `RestCommand`, supplying the
        // owning `document_id` (which the engine does not hold). Record the route
        // as well, so the answering `RestEvent` / `ApiError` is fed back into the
        // engine instead of forwarded to the UI (`toile-media`).
        for request in requests {
            // A JPEG thumbnail leaves for the converter thread, never the
            // relay (`ARCH-097`).
            if let ToileRequest::DecodePicture { id, request } = request {
                self.offload(crate::converter_thread::Job {
                    ticket: id,
                    owner: crate::converter_thread::JobOwner::Toile(document_id),
                    conversion: ambre_convert::Conversion::DecodeJpeg(request),
                });
                continue;
            }
            let Some((id, cmd)) = self.lower_request(document_id, request) else {
                continue;
            };
            self.rest_routes.insert(id, document_id);
            self.send_to_sync(SyncCommand::Rest { id, cmd });
        }
    }

    /// Lower one [`ToileRequest`] into the `(Seq<Request>, RestCommand)` pair the
    /// Sync plane expects, filling in the `document_id` the engine cannot name.
    /// The `Seq<Request>` is the one Toile allocated -- it owns the correlation.
    /// A request the converter thread serves lowers to nothing here.
    fn lower_request(
        &self,
        document_id: Id<Document>,
        request: ToileRequest,
    ) -> Option<(Seq<Request>, RestCommand)> {
        match request {
            ToileRequest::UploadMedia { id, data } => {
                Some((id, RestCommand::UploadMedia { document_id, data }))
            }
            ToileRequest::DownloadMedia { id, content_hash } => Some((
                id,
                RestCommand::DownloadMedia {
                    document_id,
                    content_hash,
                },
            )),
            ToileRequest::DecodePicture { .. } => None,
        }
    }

    /// Feed a service-plane response routed back to a document
    /// (`toile-media`) into its engine and fan the resulting outcome out.
    /// Only a Toile document issues service requests, so a route pointing at any
    /// other state is a bug; we log and drop rather than panic. The engine
    /// silently ignores an id it no longer tracks (import undone / doc reopened).
    pub(crate) fn route_service_event(
        &mut self,
        document_id: Id<Document>,
        id: Seq<Request>,
        evt: RestEvent,
    ) {
        // A stored file a deck export asked for
        // (`ambre-spec-toile-pdf-export.md section 3`). Any answer other than
        // the opened bytes leaves the picture to its thumbnail.
        if self.deck_fetch_owed(document_id, id).is_some() {
            let data = match evt {
                RestEvent::MediaDownloaded { data, .. } => Some(data),
                _ => None,
            };
            self.answer_deck_fetch(document_id, id, data);
            return;
        }
        let Some(doc) = self.docs.get_mut(&document_id) else {
            tracing::warn!("Logic: routed RestEvent for closed doc {document_id}, dropping");
            return;
        };
        // A picture's bytes or address, answered to the Prose document that
        // asked (`features/ambre-spec-prose-images.md section 3`).
        if let DocState::Prose(state) = &mut doc.state {
            if let Some(outcome) = state.handle_media_event(id, evt) {
                self.dispatch_prose_media(document_id, outcome);
            }
            return;
        }
        let DocState::Toile(state) = &mut doc.state else {
            tracing::warn!("Logic: routed RestEvent for non-Toile doc {document_id}, dropping");
            return;
        };
        let outcome = state.handle_service_event(id, evt);
        self.dispatch_outcome(
            document_id,
            outcome.display.into_iter().map(AppEvent::Toile).collect(),
            outcome.update,
            outcome.ephemeral,
            outcome.requests,
        );
    }

    /// Fan out what a Prose document answered to its media flow. A picture
    /// chosen from a file writes its block here, so the view is owed a
    /// layout like after any command.
    pub(crate) fn dispatch_prose_media(
        &mut self,
        document_id: Id<Document>,
        outcome: ambre_prose::ProseOutcome,
    ) {
        self.dispatch_outcome(
            document_id,
            outcome.display.into_iter().map(AppEvent::Prose).collect(),
            outcome.update,
            outcome.ephemeral,
            Vec::new(),
        );
        self.owe_layout(document_id);
    }

    /// Lower and send the media requests a Prose document owes the Sync
    /// worker, each routed back to it by its id. Prose makes no network call
    /// and names no key: the document id is added here.
    pub(crate) fn flush_prose_media(&mut self, document_id: Id<Document>) {
        let Some(DocState::Prose(state)) = self.docs.get_mut(&document_id).map(|d| &mut d.state)
        else {
            return;
        };
        for request in state.take_media_requests() {
            let (id, cmd) = match request {
                ambre_prose::message::MediaRequest::Upload { id, data } => {
                    (id, RestCommand::UploadMedia { document_id, data })
                }
                ambre_prose::message::MediaRequest::Download { id, content_hash } => (
                    id,
                    RestCommand::DownloadMedia {
                        document_id,
                        content_hash,
                    },
                ),
            };
            self.rest_routes.insert(id, document_id);
            self.send_to_sync(SyncCommand::Rest { id, cmd });
        }
        // The picture decodes leave for the converter thread, and the Logic
        // thread never waits for them (`ARCH-098`).
        let Some(DocState::Prose(state)) = self.docs.get_mut(&document_id).map(|d| &mut d.state)
        else {
            return;
        };
        let mut jobs = state.take_decode_requests();
        // The spelling checks leave the same way, and the view learns at once
        // what a change of language cleared.
        let (checks, spelled) = state.spell_pass();
        jobs.extend(checks);
        for (ticket, conversion) in jobs {
            self.offload(crate::converter_thread::Job {
                ticket,
                owner: crate::converter_thread::JobOwner::Prose(document_id),
                conversion,
            });
        }
        if !spelled.display.is_empty() {
            self.dispatch_outcome(
                document_id,
                spelled.display.into_iter().map(AppEvent::Prose).collect(),
                None,
                None,
                Vec::new(),
            );
        }
        self.offload_prose_files(document_id);
    }

    /// Hand the converter thread the file reads and writes a Trame workbook
    /// owes, and never wait for them (`ARCH-123`, `ARCH-098`).
    pub(crate) fn offload_trame_files(&mut self, document_id: Id<Document>) {
        let Some(DocState::Trame(state)) = self.docs.get_mut(&document_id).map(|d| &mut d.state)
        else {
            return;
        };
        for (ticket, conversion) in state.take_file_requests() {
            self.offload(crate::converter_thread::Job {
                ticket,
                owner: crate::converter_thread::JobOwner::TrameFile(document_id),
                conversion,
            });
        }
    }

    /// Hand the converter thread the file reads and writes a Toile board
    /// owes, and never wait for them (`ARCH-129`, `ARCH-098`).
    pub(crate) fn offload_toile_files(&mut self, document_id: Id<Document>) {
        let Some(DocState::Toile(state)) = self.docs.get_mut(&document_id).map(|d| &mut d.state)
        else {
            return;
        };
        for (ticket, conversion) in state.take_file_requests() {
            self.offload(crate::converter_thread::Job {
                ticket,
                owner: crate::converter_thread::JobOwner::ToileFile(document_id),
                conversion,
            });
        }
    }

    /// Hand the converter thread the file reads and writes a Prose document
    /// owes, and never wait for them (`ARCH-122`, `ARCH-098`).
    pub(crate) fn offload_prose_files(&mut self, document_id: Id<Document>) {
        let Some(DocState::Prose(state)) = self.docs.get_mut(&document_id).map(|d| &mut d.state)
        else {
            return;
        };
        for (ticket, conversion) in state.take_file_requests() {
            self.offload(crate::converter_thread::Job {
                ticket,
                owner: crate::converter_thread::JobOwner::ProseFile(document_id),
                conversion,
            });
        }
    }

    /// Feed a correlated service-plane failure back into a document's engine
    /// (`toile-media`): a failed media upload aborts its pending import.
    pub(crate) fn route_service_error(
        &mut self,
        document_id: Id<Document>,
        id: Seq<Request>,
        failure: ambre_bus::ApiFailure,
    ) {
        // A stored file the Sync worker could not fetch or open: a blob the
        // relay altered, or one no key of the chain opens. The picture goes
        // out from its thumbnail, counted in the report.
        if self.deck_fetch_owed(document_id, id).is_some() {
            tracing::debug!("Logic: a deck export's stored file failed: {failure:?}");
            self.answer_deck_fetch(document_id, id, None);
            return;
        }
        let Some(doc) = self.docs.get_mut(&document_id) else {
            tracing::warn!("Logic: routed ApiError for closed doc {document_id}, dropping");
            return;
        };
        // A picture the Sync worker did not store or serve: the reason stays
        // here, and the document holds the failure by its kind alone.
        if let DocState::Prose(state) = &mut doc.state {
            tracing::debug!("Logic: a Prose picture request failed: {failure:?}");
            if let Some(outcome) = state.handle_media_error(id) {
                self.dispatch_prose_media(document_id, outcome);
            }
            return;
        }
        let DocState::Toile(state) = &mut doc.state else {
            tracing::warn!("Logic: routed ApiError for non-Toile doc {document_id}, dropping");
            return;
        };
        let outcome = state.handle_service_error(id, failure);
        self.dispatch_outcome(
            document_id,
            outcome.display.into_iter().map(AppEvent::Toile).collect(),
            outcome.update,
            outcome.ephemeral,
            outcome.requests,
        );
    }
}

/// How much of a Prose document's running conversion one call takes.
#[derive(Clone, Copy)]
enum Pace {
    /// One slice (`ARCH-030`).
    Slice,
    /// Every step left (`ARCH-031`).
    Whole,
}

/// Whether a document's engine holds an import still to apply, or a Prose
/// export still to walk (`ARCH-030`).
fn state_has_pending_work(state: &DocState) -> bool {
    match state {
        DocState::Toile(s) => s.has_pending_work(),
        DocState::Trame(s) => s.has_pending_work(),
        DocState::Prose(s) => s.has_pending_work(),
    }
}
