//! The media of a Prose document, and the files each engine offloads to the
//! Sync worker.

use super::*;

impl LogicState {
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
        let copied = state.take_copied_picture();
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
        if let Some(copy) = copied {
            let id = ambre_bus::next_request();
            let content_hash = copy.address().clone();
            self.copying.insert(id, (document_id, copy));
            self.send_to_sync(SyncCommand::Rest {
                id,
                cmd: RestCommand::DownloadMedia {
                    document_id,
                    content_hash,
                },
            });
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

    /// The file of a copied picture came: the clipboard takes the copy again,
    /// whole. Gives `evt` back when it answers no copy.
    pub(crate) fn copy_fetched(&mut self, id: Seq<Request>, evt: RestEvent) -> Option<RestEvent> {
        let Some((document_id, copy)) = self.copying.remove(&id) else {
            return Some(evt);
        };
        if let RestEvent::MediaDownloaded { data, .. } = evt {
            self.send_to_ui(UiEvent::Viewport {
                document_id,
                event: AppEvent::Prose(copy.landed(data)),
            });
        }
        None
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
}
