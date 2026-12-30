//! The outcome of an application command, fanned out to the UI thread, to
//! Sync and to the local store.

use super::*;

impl LogicState {
    /// Fan out what a workbook answered, then send the files it owes: its
    /// media requests, its decodes, its file reads and writes. One way out for
    /// every answer, since a command may owe a file and write nothing yet.
    pub(crate) fn dispatch_trame_outcome(
        &mut self,
        document_id: Id<Document>,
        outcome: ambre_trame::TrameOutcome,
    ) {
        self.dispatch_outcome(
            document_id,
            outcome.display.into_iter().map(AppEvent::Trame).collect(),
            outcome.update,
            outcome.ephemeral,
            // Trame issues no service-plane requests of its own.
            Vec::new(),
        );
        self.flush_trame_media(document_id);
    }

    pub(crate) fn dispatch_toile_outcome(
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
            self.tell_view(document_id, UiEvent::Viewport { document_id, event });
        }
        // An open version belongs to this thread alone (`VERSION-007`).
        if self.is_version(document_id) {
            if update.is_some() {
                tracing::error!("Logic: a version was written, and the write is dropped");
            }
            return self.send_requests(document_id, requests);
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
            self.owe_send(document_id, payload.clone());
            self.mark_automatic(document_id, &payload);
        }
        if let Some(payload) = ephemeral {
            self.send_to_sync(SyncCommand::SendEphemeral {
                document_id,
                payload,
            });
        }
        self.send_requests(document_id, requests);
    }

    /// Send what a board asks of the relay and of the converter thread.
    fn send_requests(&mut self, document_id: Id<Document>, requests: Vec<ToileRequest>) {
        // Lower each Toile-level service request to a `RestCommand`, supplying the
        // owning `document_id` (which the engine does not hold). Record the route
        // as well, so the answering `RestEvent` / `ApiError` is fed back into the
        // engine instead of forwarded to the UI (`toile-media`).
        for request in requests {
            // A picture to decode leaves for the converter thread, never the
            // relay (`ARCH-097`).
            if let ToileRequest::DecodePicture { id, request } = request {
                self.offload(crate::converter_thread::Job {
                    ticket: id,
                    owner: crate::converter_thread::JobOwner::Toile(document_id),
                    work: crate::converter_thread::Work::Convert(request),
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
}
