//! The media of a Prose document and of a workbook, and the files each engine offloads to the
//! Sync worker.

use super::*;
use ambre_prose::logic::clipboard::PictureCopy;
use ambre_toile::logic::state::BoardCopy;

/// A copy answered with no file yet, whichever engine made it.
pub(crate) enum Copying {
    Prose(PictureCopy),
    Toile(Box<BoardCopy>),
}

impl Copying {
    fn next_file(&self) -> Option<&ambre_core::Validated<ambre_core::ContentHash>> {
        match self {
            Self::Prose(copy) => copy.next_file(),
            Self::Toile(copy) => copy.next_file(),
        }
    }

    fn take_file(&mut self, file: Option<ambre_core::Payload<ambre_core::MediaBytes>>) {
        match self {
            Self::Prose(copy) => copy.take_file(file),
            Self::Toile(copy) => copy.take_file(file),
        }
    }

    fn completed(self) -> Option<AppEvent> {
        match self {
            Self::Prose(copy) => copy.completed().map(AppEvent::Prose),
            Self::Toile(copy) => copy.completed().map(AppEvent::Toile),
        }
    }
}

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
        let copied = state.take_copied_pictures();
        for request in state.take_media_requests() {
            self.send_media(document_id, request);
        }
        if let Some(copy) = copied {
            self.fetch_copied(document_id, Copying::Prose(copy));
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
                work: crate::converter_thread::Work::Convert(conversion),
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

    /// Lower one media request of `document_id` and send it to the Sync
    /// worker, its answer routed back by its id.
    fn send_media(&mut self, document_id: Id<Document>, request: ambre_bus::MediaRequest) {
        let id = request.id();
        self.rest_routes.insert(id, document_id);
        self.send_to_sync(SyncCommand::Rest {
            id,
            cmd: request.lowered(document_id),
        });
    }

    /// Fan out what a workbook answered to its media flow, then send what it
    /// owes next.
    pub(crate) fn dispatch_trame_media(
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
        self.flush_trame_media(document_id);
    }

    /// Land what a workbook still runs before the answer of the request `id`
    /// writes it: a replay, an import or the pages of a PDF, as before any
    /// import.
    pub(crate) fn settle_before_media(&mut self, document_id: Id<Document>, id: Seq<Request>) {
        let state = self.docs.get(&document_id).map(|d| &d.state);
        if matches!(state, Some(DocState::Trame(state)) if state.media_lands(id)) {
            self.settle_import(document_id);
        }
    }

    /// Send the media requests a workbook owes the Sync worker, and its
    /// decodes to the converter thread (`ARCH-098`).
    pub(crate) fn flush_trame_media(&mut self, document_id: Id<Document>) {
        let Some(DocState::Trame(state)) = self.docs.get_mut(&document_id).map(|d| &mut d.state)
        else {
            return;
        };
        let requests = state.take_media_requests();
        let decodes = state.take_decode_requests();
        for request in requests {
            self.send_media(document_id, request);
        }
        for (ticket, conversion) in decodes {
            self.offload(crate::converter_thread::Job {
                ticket,
                owner: crate::converter_thread::JobOwner::Trame(document_id),
                work: crate::converter_thread::Work::Convert(conversion),
            });
        }
        // A picture of a pasted page is read as a file is.
        self.offload_trame_files(document_id);
    }

    /// Ask for the next file of `copy`. Once each was asked for, the clipboard
    /// takes the copy again, with the files that came.
    pub(crate) fn fetch_copied(&mut self, document_id: Id<Document>, copy: Copying) {
        if let Some(content_hash) = copy.next_file().cloned() {
            let id = ambre_bus::next_request();
            self.copying.insert(id, (document_id, copy));
            self.send_to_sync(SyncCommand::Rest {
                id,
                cmd: RestCommand::DownloadMedia {
                    document_id,
                    content_hash,
                },
            });
        } else if let Some(event) = copy.completed() {
            self.tell_view(document_id, UiEvent::Viewport { document_id, event });
        }
    }

    /// A file of a copy came. Gives `evt` back when it answers no copy.
    pub(crate) fn copy_fetched(&mut self, id: Seq<Request>, evt: RestEvent) -> Option<RestEvent> {
        let Some((document_id, mut copy)) = self.copying.remove(&id) else {
            return Some(evt);
        };
        copy.take_file(match evt {
            RestEvent::MediaDownloaded { data, .. } => Some(data),
            _ => None,
        });
        self.fetch_copied(document_id, copy);
        None
    }

    /// Whether `id` asked for a file of a copy, which did not come. The copy
    /// goes on without it.
    pub(crate) fn copy_failed(&mut self, id: Seq<Request>) -> bool {
        let Some((document_id, mut copy)) = self.copying.remove(&id) else {
            return false;
        };
        copy.take_file(None);
        self.fetch_copied(document_id, copy);
        true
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
                work: crate::converter_thread::Work::Convert(conversion),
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
                work: crate::converter_thread::Work::Convert(conversion),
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
                work: crate::converter_thread::Work::Convert(conversion),
            });
        }
    }
}
