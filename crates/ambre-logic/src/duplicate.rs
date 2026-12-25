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
use ambre_bus::sync_warning::SyncWarningCode;
use ambre_bus::{ApiFailure, ContentHash, DuplicateFailure, RestCommand, RestEvent};
use ambre_core::{Draft, Name, Octets, Validated};
use std::collections::VecDeque;

/// The bytes one delta of a copy aims at. The relay takes a delta of 4 MiB
/// (`ambre-spec-budgets.md` section 8), and the seal adds little to it.
const DELTA_GOAL: Count<Octets> = Count::<Octets>::new(1024 * 1024);

/// One copy on its way.
pub(super) struct Duplicate {
    /// The request the view awaits.
    id: Seq<Request>,
    source: Id<Document>,
    doc_type: DocType,
    /// The name of the copy, in the language of the reader.
    name: Validated<Name>,
    step: Step,
}

/// What a copy waits for.
enum Step {
    /// The source holds everything the relay kept.
    Source,
    /// The relay holds the draft, the answer to this request.
    Draft(Seq<Request>),
    /// The copy has its session and its key.
    Open(Making),
    /// The picture at the front of the list, the answer to this request.
    Pictures(Making, Seq<Request>),
    /// The relay holds every delta of the copy.
    Sent(Id<Document>),
    /// The relay holds the name, the answer to this request.
    Named(Id<Document>, Seq<Request>),
}

/// The copy between its creation and its content.
struct Making {
    copy: Id<Document>,
    /// What the source showed.
    from: DocState,
    /// The pictures not yet sealed again, each under its address in the
    /// source. One is in memory at a time.
    left: VecDeque<Validated<ContentHash>>,
    /// The address each picture took in the copy.
    pictures: ambre_core::hash::HashMap<Validated<ContentHash>, Validated<ContentHash>>,
}

impl Step {
    /// The draft the relay holds for this copy, if any.
    fn copy(&self) -> Option<Id<Document>> {
        match self {
            Step::Source | Step::Draft(_) => None,
            Step::Open(making) | Step::Pictures(making, _) => Some(making.copy),
            Step::Sent(copy) | Step::Named(copy, _) => Some(*copy),
        }
    }

    /// The request this step waits for, if any.
    fn request(&self) -> Option<Seq<Request>> {
        match self {
            Step::Draft(id) | Step::Pictures(_, id) | Step::Named(_, id) => Some(*id),
            Step::Source | Step::Open(_) | Step::Sent(_) => None,
        }
    }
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
            doc_type,
            name,
            step: Step::Source,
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

    /// `document_id` holds everything the relay kept: a copy of it starts, or
    /// a copy that is this document goes on.
    pub(crate) fn duplicate_ready(&mut self, document_id: Id<Document>) {
        // The registry entries of the source went to the Sync worker to be
        // checked just before this. The worker answers in order, so the
        // answer to the draft comes once each author is known.
        let mut asked = Vec::new();
        for held in &mut self.duplicates {
            if held.source == document_id && matches!(held.step, Step::Source) {
                let request = ambre_bus::next_request();
                held.step = Step::Draft(request);
                asked.push((request, held.doc_type));
            }
        }
        for (id, doc_type) in asked {
            self.send_to_sync(SyncCommand::Rest {
                id,
                cmd: RestCommand::CreateDocument {
                    doc_type,
                    name: Validated::default(),
                    draft: Draft::InTheMaking,
                },
            });
        }
        let opened = self.duplicates.iter().position(
            |held| matches!(&held.step, Step::Open(making) if making.copy == document_id),
        );
        if let Some(at) = opened {
            let held = self.duplicates.swap_remove(at);
            if let Step::Open(making) = held.step {
                self.next_picture(held.id, held.source, held.doc_type, held.name, making);
            }
        }
    }

    /// Whether a copy has yet to read `document_id`, which then stays in
    /// memory though its view closed.
    pub(crate) fn duplicate_reads(&mut self, document_id: Id<Document>) -> bool {
        let reads = self.duplicates.iter().any(|held| {
            held.source == document_id && matches!(held.step, Step::Source | Step::Draft(_))
        });
        if reads {
            self.unseen.insert(document_id);
        }
        reads
    }

    /// The answer `evt` to the request `id`. Gives it back when no copy
    /// awaits it.
    pub(crate) fn duplicate_answered(
        &mut self,
        id: Seq<Request>,
        evt: RestEvent,
    ) -> Option<RestEvent> {
        let Some(at) = self
            .duplicates
            .iter()
            .position(|held| held.step.request() == Some(id))
        else {
            return Some(evt);
        };
        let Duplicate {
            id: ticket,
            source,
            doc_type,
            name,
            step,
        } = self.duplicates.swap_remove(at);
        match (step, evt) {
            (Step::Draft(_), RestEvent::DocumentCreated { document_id, .. }) => {
                self.read_source(ticket, source, doc_type, name, document_id);
            }
            (Step::Pictures(making, _), RestEvent::MediaDownloaded { data, .. }) => {
                let request = ambre_bus::next_request();
                self.send_to_sync(SyncCommand::Rest {
                    id: request,
                    cmd: RestCommand::UploadMedia {
                        document_id: making.copy,
                        data,
                    },
                });
                self.duplicates.push(Duplicate {
                    id: ticket,
                    source,
                    doc_type,
                    name,
                    step: Step::Pictures(making, request),
                });
            }
            (Step::Pictures(mut making, _), RestEvent::MediaUploaded { content_hash, .. }) => {
                if let Some(address) = making.left.pop_front() {
                    making.pictures.insert(address, content_hash);
                }
                self.next_picture(ticket, source, doc_type, name, making);
            }
            (Step::Named(copy, _), RestEvent::DocumentRenamed { .. }) => {
                self.send_to_ui(UiEvent::Duplicated {
                    id: ticket,
                    outcome: Ok(copy),
                });
            }
            // An answer of another kind is a fault of this client.
            (step, _) => {
                let failure = DuplicateFailure::Unreadable;
                self.duplicate_failed(ticket, source, step.copy(), failure);
            }
        }
        None
    }

    /// The relay holds the draft `copy`: read what the source shows, and open
    /// the copy under a session of its own.
    fn read_source(
        &mut self,
        id: Seq<Request>,
        source: Id<Document>,
        doc_type: DocType,
        name: Validated<Name>,
        copy: Id<Document>,
    ) {
        self.settle_import(source);
        let from = self
            .docs
            .get(&source)
            .and_then(|held| held.state.for_copy());
        let state = self.fresh_state(copy, doc_type);
        let (Some(from), Some(state)) = (from, state) else {
            return self.duplicate_failed(id, source, Some(copy), DuplicateFailure::Unreadable);
        };
        let making = Making {
            copy,
            left: from.picture_addresses().into(),
            from,
            pictures: Default::default(),
        };
        self.duplicates.push(Duplicate {
            id,
            source,
            doc_type,
            name,
            step: Step::Open(making),
        });
        self.leave_source(source);
        self.docs.insert(copy, LiveDoc::new(state));
        self.send_to_sync(SyncCommand::OpenDocument {
            document_id: copy,
            doc_type,
            meta: None,
        });
    }

    /// Seal the next picture again under the key of the copy, or write the
    /// content once each picture has its address there.
    fn next_picture(
        &mut self,
        id: Seq<Request>,
        source: Id<Document>,
        doc_type: DocType,
        name: Validated<Name>,
        making: Making,
    ) {
        if let Some(content_hash) = making.left.front().cloned() {
            let request = ambre_bus::next_request();
            self.send_to_sync(SyncCommand::Rest {
                id: request,
                cmd: RestCommand::DownloadMedia {
                    document_id: source,
                    content_hash,
                },
            });
            self.duplicates.push(Duplicate {
                id,
                source,
                doc_type,
                name,
                step: Step::Pictures(making, request),
            });
            return;
        }
        let Making {
            copy,
            from,
            pictures,
            ..
        } = making;
        if !self.write_copy(copy, &from, &pictures) {
            return self.duplicate_failed(id, source, Some(copy), DuplicateFailure::Unreadable);
        }
        self.duplicates.push(Duplicate {
            id,
            source,
            doc_type,
            name,
            step: Step::Sent(copy),
        });
        // It leaves memory as any closed document does: whole, into the local
        // store. The Sync worker says when the relay holds each delta
        // (`RESID-009`).
        self.evict(copy);
    }

    /// Write `from` into the open document `copy`, and send it as deltas of
    /// its session. `false` when the engine refused.
    fn write_copy(
        &mut self,
        copy: Id<Document>,
        from: &DocState,
        pictures: &ambre_core::hash::HashMap<Validated<ContentHash>, Validated<ContentHash>>,
    ) -> bool {
        let Some(reader) = self.my_user_id else {
            return false;
        };
        let Some(doc) = self.docs.get_mut(&copy) else {
            return false;
        };
        let Some(peer) = doc.identity else {
            return false;
        };
        if !from.write_copy(&mut doc.state, reader, pictures) {
            return false;
        }
        let Some(deltas) = deltas_of(doc.state.crdt(), peer) else {
            return false;
        };
        for payload in deltas {
            self.send_to_sync(SyncCommand::SendUpdate {
                document_id: copy,
                payload,
                summary: None,
            });
        }
        true
    }

    /// The relay holds every delta of `document_id`: the copy takes its name,
    /// which puts it in the list of its owner (`SRV-462`).
    pub(crate) fn duplicate_sent(&mut self, document_id: Id<Document>) {
        let request = ambre_bus::next_request();
        let Some(held) = self
            .duplicates
            .iter_mut()
            .find(|held| matches!(held.step, Step::Sent(copy) if copy == document_id))
        else {
            return;
        };
        held.step = Step::Named(document_id, request);
        let name = held.name.clone();
        self.send_to_sync(SyncCommand::Rest {
            id: request,
            cmd: RestCommand::RenameDocument { document_id, name },
        });
    }

    /// The request `id` of a copy failed. `false` when no copy awaits it.
    pub(crate) fn duplicate_refused(&mut self, id: Seq<Request>, failure: ApiFailure) -> bool {
        let Some(at) = self
            .duplicates
            .iter()
            .position(|held| held.step.request() == Some(id))
        else {
            return false;
        };
        let mut held = self.duplicates.swap_remove(at);
        // A picture the relay lost is missing in the source too, and the copy
        // shows the same gap.
        if let Step::Pictures(making, _) = &mut held.step
            && matches!(
                failure,
                ApiFailure::Relay {
                    code: Some(ambre_core::RefusalCode::NotFound),
                    ..
                }
            )
        {
            making.left.pop_front();
            if let Step::Pictures(making, _) = held.step {
                self.next_picture(held.id, held.source, held.doc_type, held.name, making);
            }
            return true;
        }
        let failure = DuplicateFailure::Relay(failure);
        self.duplicate_failed(held.id, held.source, held.step.copy(), failure);
        true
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
        while let Some(at) = self.duplicates.iter().position(|held| {
            held.step.copy() == Some(document_id)
                || held.source == document_id
                    && matches!(
                        held.step,
                        Step::Source | Step::Draft(_) | Step::Pictures(..)
                    )
        }) {
            let held = self.duplicates.swap_remove(at);
            self.duplicate_failed(held.id, held.source, held.step.copy(), failure);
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
            SyncWarningCode::EditRefused | SyncWarningCode::UpdateRefused => {
                DuplicateFailure::Unreadable
            }
            _ => return true,
        };
        self.duplicate_lost(document_id, failure)
    }

    /// Whether `document_id` is a copy on its way, which no view shows.
    fn is_making(&self, document_id: Id<Document>) -> bool {
        self.duplicates
            .iter()
            .any(|held| held.step.copy() == Some(document_id))
    }

    /// A copy failed: the relay erases its draft with what it holds, and this
    /// device keeps nothing of it (`DUP-007`).
    fn duplicate_failed(
        &mut self,
        id: Seq<Request>,
        source: Id<Document>,
        copy: Option<Id<Document>>,
        failure: DuplicateFailure,
    ) {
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

/// Everything the session `peer` wrote into `doc`, as deltas in their order.
/// Each one is near [`DELTA_GOAL`] at most, or holds one operation alone.
/// `None` when the engine cannot export.
fn deltas_of(
    doc: &loro::LoroDoc,
    peer: ambre_core::PeerId,
) -> Option<Vec<ambre_core::Payload<ambre_core::DeltaBytes>>> {
    let end = doc.oplog_vv().get(&peer.get()).copied()?;
    let mut deltas = Vec::new();
    // The parts not exported yet, the first one last.
    let mut left = vec![(0, end)];
    while let Some((from, to)) = left.pop() {
        let span = loro::IdSpan::new(peer.get(), from, to);
        let bytes = doc
            .export(loro::ExportMode::updates_in_range(vec![span]))
            .ok()?;
        let whole = Count::<Octets>::of(bytes.len()) <= DELTA_GOAL;
        let half = from.midpoint(to);
        if whole || half == from {
            deltas.push(ambre_core::Payload::new(bytes));
        } else {
            left.push((half, to));
            left.push((from, half));
        }
    }
    Some(deltas)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "duplicate_tests.rs"]
mod tests;
