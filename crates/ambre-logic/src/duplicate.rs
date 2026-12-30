//! The copy of a document (`ambre-spec-duplicate.md`).
//!
//! A copy is a document of its own: a new id, a new document key, and the
//! copier as its one member. It carries what a reader of the source sees, and
//! nothing of how the source came to it.
//!
//! The relay holds the copy as a draft until its name lands, and the name goes
//! last (`SRV-462`). So a copy that fails at any step is in no list, and the
//! relay erases it, at once or a day later (`SRV-463`).

use super::*;
use crate::converter_thread::{Job, JobOwner, Work};
use crate::copy_task::{Copied, CopyTarget, CopyTask};
use ambre_bus::sync_warning::SyncWarningCode;
use ambre_bus::{ApiFailure, ContentHash, DuplicateFailure, RestCommand, RestEvent};
use ambre_core::{Draft, Name, Validated};
use std::collections::VecDeque;

/// One copy on its way. It stays in place from its first step to its last.
pub(super) struct Duplicate {
    /// The request the view awaits, which names the copy here.
    id: Seq<Request>,
    source: Id<Document>,
    /// The document whose key seals the pictures of the source: the source,
    /// or the one it is an old version of.
    home: Id<Document>,
    doc_type: DocType,
    /// The name of the copy, in the language of the reader.
    name: Validated<Name>,
    step: Step,
    /// The request the step waits for: one of the relay, or a job of the
    /// converter thread.
    awaited: Option<Seq<Request>>,
    /// The draft the relay holds, once it made one.
    copy: Option<Id<Document>>,
    /// What the source showed. The converter thread holds it while it runs.
    task: Option<Box<CopyTask>>,
    /// The pictures not yet sealed again, each under its address in the
    /// source. One is in memory at a time.
    left: VecDeque<Validated<ContentHash>>,
}

/// What a copy waits for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The source holds everything the relay kept.
    Source,
    /// The relay holds the draft.
    Draft,
    /// The converter thread read the source.
    Read,
    /// The copy has its session and its key.
    Open,
    /// The picture at the front of the list is sealed again.
    Pictures,
    /// The converter thread wrote the content.
    Written,
    /// The relay holds every delta of the copy.
    Sent,
    /// The relay holds the name.
    Named,
}

impl LogicState {
    /// Copy `source` into a document of its own, named `name` (`DUP-001`).
    ///
    /// A source no view shows opens here, from its local copy and the relay,
    /// and leaves memory once it is read.
    pub(crate) fn duplicate(
        &mut self,
        id: Seq<Request>,
        source: Id<Document>,
        doc_type: DocType,
        name: Validated<Name>,
    ) {
        self.duplicates.push(Duplicate {
            id,
            source,
            home: self.home_of(source),
            doc_type,
            name,
            step: Step::Source,
            awaited: None,
            copy: None,
            task: None,
            left: VecDeque::new(),
        });
        match self.docs.get(&source).map(|doc| doc.ready) {
            Some(Readiness::Ready) if !self.replaying(source) => self.duplicate_ready(source),
            // It is on its way for a view, or for another copy.
            Some(_) => {}
            None => {
                self.evicted.entry(source).or_insert(Seq::<Relay>::new(0));
                self.handle_logic_command(LogicCommand::OpenDocument {
                    document_id: source,
                    doc_type,
                });
                self.unseen.insert(source);
            }
        }
    }

    /// The copy the view awaits under `id`.
    fn copying(&mut self, id: Seq<Request>) -> Option<&mut Duplicate> {
        self.duplicates.iter_mut().find(|held| held.id == id)
    }

    /// The copy that waits for the request `awaited`, which it then no longer
    /// awaits.
    fn answered(&mut self, awaited: Seq<Request>) -> Option<&mut Duplicate> {
        let held = self
            .duplicates
            .iter_mut()
            .find(|held| held.awaited == Some(awaited))?;
        held.awaited = None;
        Some(held)
    }

    /// Send `cmd` for the copy `id`, which waits for its answer in `step`.
    fn ask(&mut self, id: Seq<Request>, step: Step, cmd: RestCommand) {
        let request = ambre_bus::next_request();
        if let Some(held) = self.copying(id) {
            held.step = step;
            held.awaited = Some(request);
            self.send_to_sync(SyncCommand::Rest { id: request, cmd });
        }
    }

    /// Hand `task` to the converter thread for the copy `id`, which waits for
    /// its answer in `step`.
    fn run_copy(&mut self, id: Seq<Request>, step: Step, task: Box<CopyTask>) {
        let ticket = ambre_bus::next_request();
        if let Some(held) = self.copying(id) {
            held.step = step;
            held.awaited = Some(ticket);
            self.offload(Job {
                ticket,
                owner: JobOwner::Copy,
                work: Work::Copy(task),
            });
        }
    }

    /// `document_id` holds everything the relay kept: a copy of it starts, or
    /// a copy that is this document goes on.
    pub(crate) fn duplicate_ready(&mut self, document_id: Id<Document>) {
        let ready: Vec<_> = self
            .duplicates
            .iter()
            .filter(|held| match held.step {
                Step::Source => held.source == document_id,
                Step::Open => held.copy == Some(document_id),
                _ => false,
            })
            .map(|held| (held.id, held.step, held.doc_type))
            .collect();
        for (id, step, doc_type) in ready {
            if step == Step::Open {
                self.next_picture(id);
                continue;
            }
            // The registry entries of the source went to the Sync worker to be
            // checked just before this. The worker answers in order, so the
            // answer to the draft comes once each author is known.
            let cmd = RestCommand::CreateDocument {
                doc_type,
                name: Validated::default(),
                draft: Draft::InTheMaking,
            };
            self.ask(id, Step::Draft, cmd);
        }
    }

    /// Whether a copy has yet to read `document_id`, which then stays in
    /// memory though its view closed.
    pub(crate) fn duplicate_reads(&mut self, document_id: Id<Document>) -> bool {
        let reads = self.duplicates.iter().any(|held| {
            held.source == document_id && matches!(held.step, Step::Source | Step::Draft)
        });
        if reads {
            self.unseen.insert(document_id);
        }
        reads
    }

    /// The answer `evt` to the request `request`. Gives it back when no copy
    /// awaits it.
    pub(crate) fn duplicate_answered(
        &mut self,
        request: Seq<Request>,
        evt: RestEvent,
    ) -> Option<RestEvent> {
        let Some(held) = self.answered(request) else {
            return Some(evt);
        };
        let id = held.id;
        match (held.step, held.copy, evt) {
            (Step::Draft, _, RestEvent::DocumentCreated { document_id, .. }) => {
                held.copy = Some(document_id);
                self.read_source(id);
            }
            (Step::Pictures, Some(copy), RestEvent::MediaDownloaded { data, .. }) => {
                let cmd = RestCommand::UploadMedia {
                    document_id: copy,
                    data,
                };
                self.ask(id, Step::Pictures, cmd);
            }
            (Step::Pictures, _, RestEvent::MediaUploaded { content_hash, .. }) => {
                if let (Some(address), Some(task)) = (held.left.pop_front(), &mut held.task) {
                    task.pictures.push((address, content_hash));
                }
                self.next_picture(id);
            }
            (Step::Named, Some(copy), RestEvent::DocumentRenamed { .. }) => {
                self.duplicates.retain(|held| held.id != id);
                self.send_to_ui(UiEvent::Duplicated {
                    id,
                    outcome: Ok(copy),
                });
            }
            // An answer of another kind is a fault of this client.
            _ => self.duplicate_failed(id, DuplicateFailure::Unreadable),
        }
        None
    }

    /// The relay holds the draft: take what the source shows, in one export,
    /// and have the converter thread read it (`DUP-012`).
    fn read_source(&mut self, id: Seq<Request>) {
        let Some((source, doc_type)) = self.copying(id).map(|held| (held.source, held.doc_type))
        else {
            return;
        };
        // A running import is in the copy whole.
        self.settle_import(source);
        // A copy of what this build cannot read would be a blank one
        // (`RESID-053`).
        if self.standing(source) != Standing::Readable {
            return self.duplicate_failed(id, DuplicateFailure::Unreadable);
        }
        let (Some(state), Some(reader)) = (
            self.docs.get(&source).map(|doc| &doc.state),
            self.my_user_id,
        ) else {
            return self.duplicate_failed(id, DuplicateFailure::Unreadable);
        };
        let mut signers = state.signers().entries();
        // This session signs its own operations, and no delta names it here.
        signers.push((
            ambre_core::PeerId::new(state.crdt().peer_id()),
            Some(reader),
            FixedBytes::from_array([0; 16]),
        ));
        let task = Box::new(CopyTask {
            doc_type,
            source: state.export_snapshot(),
            signers,
            reader,
            pictures: Vec::new(),
            target: None,
        });
        self.run_copy(id, Step::Read, task);
        self.leave_source(source);
    }

    /// The converter thread answers the job `ticket` of a copy with `copied`,
    /// and gives `task` back. A copy that failed meanwhile awaits nothing.
    pub(crate) fn duplicate_copied(
        &mut self,
        ticket: Seq<Request>,
        task: Box<CopyTask>,
        copied: Option<Copied>,
    ) {
        let Some(held) = self.answered(ticket) else {
            return;
        };
        let (id, doc_type) = (held.id, held.doc_type);
        match (held.copy, copied) {
            (Some(copy), Some(Copied::Pictures(left))) => {
                held.task = Some(task);
                held.left = left.into();
                held.step = Step::Open;
                // The state gives the copy its registry entry, and nothing else.
                if let Some(state) = self.fresh_state(copy, doc_type) {
                    self.docs.insert(copy, LiveDoc::new(state));
                }
                self.send_to_sync(SyncCommand::OpenDocument {
                    document_id: copy,
                    doc_type,
                    meta: None,
                });
            }
            (Some(copy), Some(Copied::Written { snapshot, deltas })) => {
                held.step = Step::Sent;
                for payload in deltas {
                    self.send_to_sync(SyncCommand::SendUpdate {
                        document_id: copy,
                        payload,
                        summary: None,
                    });
                }
                // The Sync worker says when the relay holds each delta
                // (`RESID-009`). The local copy is the one just written, and
                // not the blank state that leaves memory.
                self.evict(copy);
                self.send_to_persist(copy, PersistWrite::Snapshot(snapshot));
            }
            _ => self.duplicate_failed(id, DuplicateFailure::Unreadable),
        }
    }

    /// Seal the next picture again under the key of the copy, or have the
    /// content written once each picture has its address there.
    fn next_picture(&mut self, id: Seq<Request>) {
        let Some(held) = self.copying(id) else {
            return;
        };
        if let Some(content_hash) = held.left.front().cloned() {
            let cmd = RestCommand::DownloadMedia {
                document_id: held.home,
                content_hash,
            };
            return self.ask(id, Step::Pictures, cmd);
        }
        let (task, copy) = (held.task.take(), held.copy);
        let target = copy.and_then(|copy| self.docs.get(&copy)).and_then(|doc| {
            Some(CopyTarget {
                peer: doc.identity?,
                blank: doc.state.export_snapshot(),
            })
        });
        match task {
            Some(mut task) if target.is_some() => {
                task.target = target;
                self.run_copy(id, Step::Written, task);
            }
            _ => self.duplicate_failed(id, DuplicateFailure::Unreadable),
        }
    }

    /// The relay holds every delta of `document_id`: the copy takes its name,
    /// which puts it in the list of its owner (`SRV-462`).
    pub(crate) fn duplicate_sent(&mut self, document_id: Id<Document>) {
        let Some((id, name)) = self
            .duplicates
            .iter()
            .find(|held| held.step == Step::Sent && held.copy == Some(document_id))
            .map(|held| (held.id, held.name.clone()))
        else {
            return;
        };
        self.ask(
            id,
            Step::Named,
            RestCommand::RenameDocument { document_id, name },
        );
    }

    /// The request `request` of a copy failed. `false` when no copy awaits it.
    pub(crate) fn duplicate_refused(&mut self, request: Seq<Request>, failure: ApiFailure) -> bool {
        let Some(held) = self.answered(request) else {
            return false;
        };
        let id = held.id;
        // A picture the relay lost is missing in the source too, and the copy
        // shows the same gap.
        if held.step == Step::Pictures
            && matches!(
                failure,
                ApiFailure::Relay {
                    code: Some(ambre_core::RefusalCode::NotFound),
                    ..
                }
            )
        {
            held.left.pop_front();
            self.next_picture(id);
        } else {
            self.duplicate_failed(id, DuplicateFailure::Relay(failure));
        }
        true
    }

    /// The job `ticket` of a copy got no answer: the converter thread is gone.
    pub(crate) fn duplicate_unrun(&mut self, ticket: Seq<Request>) {
        if let Some(id) = self.answered(ticket).map(|held| held.id) {
            self.duplicate_failed(id, DuplicateFailure::Unreadable);
        }
    }

    /// `document_id` cannot be read any more: every copy that has yet to read
    /// it fails for `failure`, and so does the copy that it is. `true` when
    /// no view shows it, so the failure of the copy says it all.
    pub(crate) fn duplicate_lost(
        &mut self,
        document_id: Id<Document>,
        failure: DuplicateFailure,
    ) -> bool {
        let unseen = self.unseen.contains(&document_id) || self.is_making(document_id);
        while let Some(id) = self
            .duplicates
            .iter()
            .find(|held| {
                held.copy == Some(document_id)
                    || held.source == document_id
                        && matches!(held.step, Step::Source | Step::Draft | Step::Pictures)
            })
            .map(|held| held.id)
        {
            self.duplicate_failed(id, failure);
        }
        unseen
    }

    /// Sync warns about `document_id`. `true` when it is a copy on its way,
    /// which fails when the relay or the local store refused a part of it.
    pub(crate) fn duplicate_warned(
        &mut self,
        document_id: Id<Document>,
        code: SyncWarningCode,
    ) -> bool {
        if !self.is_making(document_id) {
            return false;
        }
        let failure = match code {
            SyncWarningCode::StorageFull => DuplicateFailure::StorageFull,
            SyncWarningCode::UpdateRefused => DuplicateFailure::Unreadable,
            _ => return true,
        };
        self.duplicate_lost(document_id, failure)
    }

    /// Whether the edits of `document_id` leave turned. `true` when it is a
    /// copy on its way, which fails once a part of it will never leave.
    pub(crate) fn duplicate_sending(
        &mut self,
        document_id: Id<Document>,
        sending: ambre_bus::Sending,
    ) -> bool {
        self.is_making(document_id)
            && (sending != ambre_bus::Sending::Stopped
                || self.duplicate_lost(document_id, DuplicateFailure::Unreadable))
    }

    /// Whether `document_id` is a copy on its way, which no view shows.
    fn is_making(&self, document_id: Id<Document>) -> bool {
        self.duplicates
            .iter()
            .any(|held| held.copy == Some(document_id))
    }

    /// The copy `id` failed: the relay erases its draft with what it holds,
    /// and this device keeps nothing of it (`DUP-007`).
    fn duplicate_failed(&mut self, id: Seq<Request>, failure: DuplicateFailure) {
        let Some(at) = self.duplicates.iter().position(|held| held.id == id) else {
            return;
        };
        let Duplicate { source, copy, .. } = self.duplicates.swap_remove(at);
        tracing::warn!("Logic: a copy failed: {failure:?}");
        self.leave_source(source);
        if let Some(copy) = copy {
            self.docs.remove(&copy);
            self.evicted.remove(&copy);
            self.owed.remove(&copy);
            self.forget_pending_seals(Some(copy));
            self.send_to_persist(copy, PersistWrite::Erase);
            self.send_to_sync(SyncCommand::CloseDocument { document_id: copy });
            // No view awaits the answer. A delete that fails too leaves the
            // draft to the pass of the relay (`SRV-463`).
            let request = ambre_bus::next_request();
            self.discards.insert(request);
            self.send_to_sync(SyncCommand::Rest {
                id: request,
                cmd: RestCommand::DeleteDocument { document_id: copy },
            });
        }
        self.send_to_ui(UiEvent::Duplicated {
            id,
            outcome: Err(failure),
        });
    }

    /// A source that opened for its copy alone leaves memory, once no copy
    /// has to read it.
    fn leave_source(&mut self, source: Id<Document>) {
        if self.unseen.contains(&source) && !self.duplicate_reads(source) {
            self.unseen.remove(&source);
            self.evict(source);
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "duplicate_tests.rs"]
mod tests;
