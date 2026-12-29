use super::*;
use crate::converter_thread::{ConverterThread, Offload, converter_channels};
use ambre_bus::conduit::Doorbell;
use ambre_bus::conduit::Receiver;
use ambre_bus::sync_warning::SyncWarningCode;
use ambre_core::RefusalCode;
use ambre_core::index::Pos;
use ambre_prose::message::{DocChar, ProseCommand};

const TICKET: u64 = 0xd0;

/// One Logic thread, and what it sent.
struct Bench {
    state: LogicState,
    source: Id<Document>,
    ui: Receiver<UiEvent>,
    sync: Receiver<SyncCommand>,
    persist: Receiver<(Id<Document>, PersistWrite)>,
    /// The converter thread, served by hand. `None` once it is gone.
    converter: Option<ConverterThread>,
}

fn drain<T>(rx: &Receiver<T>) -> Vec<T> {
    rx.try_iter().collect()
}

fn address(digit: char) -> Validated<ContentHash> {
    Validated::parse(digit.to_string().repeat(64)).expect("an address")
}

impl Bench {
    /// A signed-in thread, and a source of `doc_type` it does not hold.
    fn new() -> Self {
        let (to_ui, ui) = test_link();
        let (to_sync, sync) = test_link();
        let (to_persist, persist) = test_link();
        let mut state = LogicState::new(to_ui, to_sync, to_persist);
        state.set_user(Id::<User>::mint());
        let (link, ends) = converter_channels(&Doorbell::new());
        state.offload = Offload::over(link);
        Self {
            state,
            source: Id::<Document>::mint(),
            ui,
            sync,
            persist,
            converter: Some(ConverterThread::new(ends).0),
        }
    }

    /// The same, with a Prose source open in a view: "Hello" and a picture
    /// for each address of `pictures`.
    fn opened(pictures: &[Validated<ContentHash>]) -> Self {
        let mut bench = Self::new();
        let source = bench.source;
        bench.state.open_with_identity(source, DocType::Prose);
        bench.ready(source);
        if let Some(doc) = bench.state.docs.get_mut(&source)
            && let DocState::Prose(prose) = &mut doc.state
        {
            let block_id = prose.root_blocks()[0];
            prose.handle_command(ProseCommand::InsertText {
                block_id,
                pos: Pos::<DocChar>::ZERO,
                text: "Hello".to_owned(),
            });
            for content_hash in pictures {
                prose.insert_picture(
                    None,
                    Some(block_id),
                    content_hash,
                    &Validated::new("a square"),
                    ambre_core::Size::new(ambre_core::Px::new(9.0), ambre_core::Px::new(9.0)),
                );
            }
        }
        bench.forget();
        bench
    }

    /// The converter thread runs what waits, and one pass takes its answers.
    fn serve(&mut self) {
        if let Some(converter) = &mut self.converter {
            converter.serve();
        }
        self.state.take_converted();
    }

    /// Type `text` before what the open source shows.
    fn type_in_source(&mut self, text: &str) {
        let doc = self.state.docs.get_mut(&self.source).expect("the source");
        let DocState::Prose(prose) = &mut doc.state else {
            panic!("a Prose source");
        };
        let block_id = prose.root_blocks()[0];
        prose.handle_command(ProseCommand::InsertText {
            block_id,
            pos: Pos::<DocChar>::ZERO,
            text: text.to_owned(),
        });
    }

    /// The deltas of `copy` the thread sent since the last look.
    fn deltas(&self, copy: Id<Document>) -> Vec<ambre_core::Payload<ambre_core::DeltaBytes>> {
        deltas_in(&drain(&self.sync), copy)
    }

    fn forget(&self) {
        drain(&self.sync);
        drain(&self.ui);
        drain(&self.persist);
    }

    fn ready(&mut self, document_id: Id<Document>) {
        self.state.handle_logic_event(LogicEvent::DocumentReady {
            document_id,
            role: Role::Owner,
        });
    }

    fn duplicate(&mut self) {
        self.state.handle_logic_command(LogicCommand::Duplicate {
            id: Seq::<Request>::new(TICKET),
            document_id: self.source,
            doc_type: DocType::Prose,
            name: Validated::parse("Copy of Report").expect("a name"),
        });
    }

    /// The one request the thread sent the relay since the last look.
    fn asked(&self) -> (Seq<Request>, RestCommand) {
        let mut asked: Vec<_> = drain(&self.sync)
            .into_iter()
            .filter_map(|command| match command {
                SyncCommand::Rest { id, cmd } => Some((id, cmd)),
                _ => None,
            })
            .collect();
        assert_eq!(asked.len(), 1, "one request: {asked:?}");
        asked.remove(0)
    }

    fn answer(&mut self, id: Seq<Request>, evt: RestEvent) {
        self.state
            .handle_logic_event(LogicEvent::Rest { id: Some(id), evt });
    }

    fn refuse(&mut self, id: Seq<Request>, code: RefusalCode) {
        self.state.handle_logic_event(LogicEvent::ApiError {
            id: Some(id),
            request: ambre_bus::ApiRequest::Rest,
            failure: refused(code),
        });
    }

    /// Answer the draft with a new document, open it, and return its id.
    fn drafted(&mut self) -> Id<Document> {
        let (id, cmd) = self.asked();
        assert!(
            matches!(&cmd, RestCommand::CreateDocument { draft: Draft::InTheMaking, name, .. } if name.as_str().is_empty()),
            "a draft with no name: {cmd:?}"
        );
        let copy = Id::<Document>::mint();
        self.answer(
            id,
            RestEvent::DocumentCreated {
                document_id: copy,
                doc_type: DocType::Prose,
            },
        );
        assert!(
            !drain(&self.sync)
                .iter()
                .any(|sent| matches!(sent, SyncCommand::OpenDocument { .. })),
            "the source is not read yet"
        );
        self.open_copy(copy);
        copy
    }

    /// The source is read, and the relay opens `copy`.
    fn open_copy(&mut self, copy: Id<Document>) {
        self.serve();
        assert!(
            drain(&self.sync)
                .iter()
                .any(|sent| matches!(sent, SyncCommand::OpenDocument { document_id, .. } if *document_id == copy)),
            "the copy opens"
        );
        // However late the relay answers, no write precedes the open.
        self.serve();
        assert!(
            !drain(&self.sync).iter().any(|sent| matches!(
                sent,
                SyncCommand::SendUpdate { document_id, .. }
                    | SyncCommand::ReleaseDocument { document_id, .. } if *document_id == copy
            )),
            "nothing is written before the relay opens the copy"
        );
        self.state.grant_identity(copy);
        drain(&self.sync);
        self.ready(copy);
    }

    fn outcomes(&self) -> Vec<Result<Id<Document>, DuplicateFailure>> {
        drain(&self.ui)
            .into_iter()
            .filter_map(|event| match event {
                UiEvent::Duplicated { id, outcome } => {
                    assert_eq!(id, Seq::<Request>::new(TICKET));
                    Some(outcome)
                }
                _ => None,
            })
            .collect()
    }

    /// The copy failed: one delete goes, nothing of it stays here, and the
    /// view hears of it once.
    fn assert_undone(&mut self, copy: Id<Document>, failure: DuplicateFailure) {
        let sent = drain(&self.sync);
        let deletes: Vec<Seq<Request>> = sent
            .iter()
            .filter_map(|command| match command {
                SyncCommand::Rest {
                    id,
                    cmd: RestCommand::DeleteDocument { document_id },
                } if *document_id == copy => Some(*id),
                _ => None,
            })
            .collect();
        assert_eq!(deletes.len(), 1, "one delete: {sent:?}");
        assert!(!self.state.docs.contains_key(&copy));
        assert!(!self.state.evicted.contains_key(&copy));
        assert!(
            matches!(
                drain(&self.persist).iter().rfind(|(id, _)| *id == copy),
                Some((_, PersistWrite::Erase))
            ),
            "the local copy goes last"
        );
        assert_eq!(self.outcomes(), [Err(failure)]);
        // The answer of the delete reaches no view.
        self.answer(deletes[0], RestEvent::DocumentDeleted { document_id: copy });
        assert!(drain(&self.ui).is_empty());
        assert!(self.state.duplicates.is_empty());
    }
}

fn refused(code: RefusalCode) -> ApiFailure {
    ApiFailure::Relay {
        status: code.status(),
        code: Some(code),
    }
}

/// The deltas of `copy` in `sent`, in their order.
fn deltas_in(
    sent: &[SyncCommand],
    copy: Id<Document>,
) -> Vec<ambre_core::Payload<ambre_core::DeltaBytes>> {
    sent.iter()
        .filter_map(|command| match command {
            SyncCommand::SendUpdate {
                document_id,
                payload,
                ..
            } if *document_id == copy => Some(payload.clone()),
            _ => None,
        })
        .collect()
}

/// What a fresh reader of the copy sees once it applied `deltas`.
fn read_by_another(deltas: &[ambre_core::Payload<ambre_core::DeltaBytes>]) -> DocState {
    let state = DocState::new(DocType::Prose).expect("a document");
    for delta in deltas {
        state
            .crdt()
            .import(delta.as_bytes())
            .expect("the delta imports");
    }
    state
}

/// `DUP-001`, `DUP-008`: the draft, each picture sealed again, the content,
/// then the name last. The view hears of the copy once the relay holds it all.
#[test]
fn a_copy_takes_its_name_last() {
    let old = address('a');
    let mut bench = Bench::opened(std::slice::from_ref(&old));
    bench.duplicate();
    let copy = bench.drafted();

    let (id, cmd) = bench.asked();
    assert!(
        matches!(&cmd, RestCommand::DownloadMedia { document_id, content_hash } if *document_id == bench.source && *content_hash == old),
        "the picture of the source: {cmd:?}"
    );
    bench.answer(
        id,
        RestEvent::MediaDownloaded {
            document_id: bench.source,
            content_hash: old,
            data: ambre_core::Payload::new(vec![7; 3]),
        },
    );
    let (id, cmd) = bench.asked();
    assert!(
        matches!(&cmd, RestCommand::UploadMedia { document_id, data } if *document_id == copy && data.as_bytes() == [7; 3]),
        "sealed again for the copy: {cmd:?}"
    );
    bench.answer(
        id,
        RestEvent::MediaUploaded {
            document_id: copy,
            content_hash: address('b'),
        },
    );
    assert!(
        drain(&bench.sync).is_empty(),
        "the content is not written yet"
    );
    bench.serve();
    let sent = drain(&bench.sync);
    let deltas = deltas_in(&sent, copy);
    let read = read_by_another(&deltas);
    assert_eq!(read.picture_addresses(), [address('b')]);
    let shown = format!("{:?}", read.crdt().get_deep_value());
    assert!(shown.contains("Hello"), "the text landed: {shown}");
    assert!(
        matches!(sent.last(), Some(SyncCommand::ReleaseDocument { document_id, .. }) if *document_id == copy),
        "the copy leaves memory after its deltas: {sent:?}"
    );
    assert!(bench.outcomes().is_empty(), "the relay holds no name yet");

    bench
        .state
        .handle_logic_event(LogicEvent::Released { document_id: copy });
    let (id, cmd) = bench.asked();
    assert!(
        matches!(&cmd, RestCommand::RenameDocument { document_id, name } if *document_id == copy && name.as_str() == "Copy of Report"),
        "the name goes last: {cmd:?}"
    );
    bench.answer(id, RestEvent::DocumentRenamed { document_id: copy });
    assert_eq!(bench.outcomes(), [Ok(copy)]);
    assert!(
        bench.state.docs.contains_key(&bench.source),
        "a view holds the source"
    );
}

/// `DUP-001`: a source no view shows opens for its copy, and leaves memory
/// once it is read. A view that opens it meanwhile keeps it.
#[test]
fn a_source_no_view_shows_leaves_memory_once_read() {
    for opened_meanwhile in [false, true] {
        let mut bench = Bench::new();
        bench.duplicate();
        let source = bench.source;
        // The local copy was asked for, and there is none.
        bench
            .state
            .handle_logic_command(LogicCommand::RestoreLocalSnapshot {
                document_id: source,
                doc_type: DocType::Prose,
                snapshot: None,
                deltas: Vec::new(),
                sessions: Vec::new(),
                read: ambre_bus::CopyRead::AtBoot,
            });
        bench.state.grant_identity(source);
        bench.forget();
        bench.ready(source);
        if opened_meanwhile {
            let asked = bench.asked();
            bench
                .state
                .handle_logic_command(LogicCommand::OpenDocument {
                    document_id: source,
                    doc_type: DocType::Prose,
                });
            drain(&bench.sync);
            let copy = Id::<Document>::mint();
            bench.answer(
                asked.0,
                RestEvent::DocumentCreated {
                    document_id: copy,
                    doc_type: DocType::Prose,
                },
            );
        } else {
            bench.drafted();
        }
        assert_eq!(bench.state.docs.contains_key(&source), opened_meanwhile);
    }
}

/// `DUP-001`: the view of the source closes before the copy read it. The
/// source stays in memory until then, and goes after.
#[test]
fn a_source_closed_too_soon_is_still_read() {
    let mut bench = Bench::opened(&[]);
    bench.duplicate();
    let source = bench.source;
    bench
        .state
        .handle_logic_command(LogicCommand::CloseDocument {
            document_id: source,
        });
    assert!(bench.state.docs.contains_key(&source));
    bench.drafted();
    assert!(!bench.state.docs.contains_key(&source));
}

/// `DUP-007`: whichever step fails, the relay is asked to erase the draft,
/// this device keeps nothing of it, and the view hears of one failure.
#[test]
fn a_failed_copy_leaves_nothing() {
    let full = RefusalCode::StorageFull;
    // The picture cannot be read.
    let mut bench = Bench::opened(&[address('a')]);
    bench.duplicate();
    let copy = bench.drafted();
    let (id, _) = bench.asked();
    bench.refuse(id, full);
    bench.assert_undone(copy, DuplicateFailure::Relay(refused(full)));

    // The relay has no room for the content.
    let mut bench = Bench::opened(&[]);
    bench.duplicate();
    let copy = bench.drafted();
    bench.serve();
    drain(&bench.sync);
    bench.state.handle_logic_event(LogicEvent::SyncWarning {
        document_id: copy,
        code: SyncWarningCode::StorageFull,
    });
    bench.assert_undone(copy, DuplicateFailure::StorageFull);

    // The name does not land.
    let mut bench = Bench::opened(&[]);
    bench.duplicate();
    let copy = bench.drafted();
    bench.serve();
    drain(&bench.sync);
    bench
        .state
        .handle_logic_event(LogicEvent::Released { document_id: copy });
    let (id, _) = bench.asked();
    bench.refuse(id, full);
    bench.assert_undone(copy, DuplicateFailure::Relay(refused(full)));

    // The copy does not open.
    let mut bench = Bench::opened(&[]);
    bench.duplicate();
    let (id, _) = bench.asked();
    let copy = Id::<Document>::mint();
    bench.answer(
        id,
        RestEvent::DocumentCreated {
            document_id: copy,
            doc_type: DocType::Prose,
        },
    );
    bench.serve();
    drain(&bench.sync);
    bench
        .state
        .handle_logic_event(LogicEvent::DocumentOpenFailed {
            document_id: copy,
            cause: ambre_bus::OpenFailure::Refused { code: None },
        });
    bench.assert_undone(copy, DuplicateFailure::Unreadable);
}

/// `DUP-007`: a draft the relay refused leaves nothing to erase.
#[test]
fn a_refused_draft_deletes_nothing() {
    let mut bench = Bench::opened(&[]);
    bench.duplicate();
    let (id, _) = bench.asked();
    bench.refuse(id, RefusalCode::StorageFull);
    assert!(drain(&bench.sync).is_empty());
    assert_eq!(
        bench.outcomes(),
        [Err(DuplicateFailure::Relay(refused(
            RefusalCode::StorageFull
        )))]
    );
}

/// `DUP-008`: a picture the relay lost is missing in the source already, so
/// the copy is made without it.
#[test]
fn a_lost_picture_does_not_stop_the_copy() {
    let mut bench = Bench::opened(&[address('a')]);
    bench.duplicate();
    let copy = bench.drafted();
    let (id, _) = bench.asked();
    bench.refuse(id, RefusalCode::NotFound);
    bench.serve();
    assert!(!bench.deltas(copy).is_empty());
    assert!(bench.outcomes().is_empty());
}

/// `DUP-007`: the source goes to the trash while the copy reads it.
#[test]
fn a_source_put_in_the_trash_fails_its_copy() {
    let mut bench = Bench::opened(&[address('a')]);
    bench.duplicate();
    let copy = bench.drafted();
    bench.forget();
    bench
        .state
        .document_trash(bench.source, ambre_bus::TrashState::InTrash);
    drain(&bench.sync)
        .into_iter()
        .find(|sent| matches!(sent, SyncCommand::Rest { cmd: RestCommand::DeleteDocument { document_id }, .. } if *document_id == copy))
        .expect("the draft goes");
    assert_eq!(bench.outcomes(), [Err(DuplicateFailure::Unreadable)]);
}

/// `DUP-012`: the source is read once, as the relay makes the draft. An edit
/// made before is in the copy, and one made after is not, even in part. The
/// Logic thread waits for neither the read nor the write.
#[test]
fn an_edit_during_a_copy_is_in_it_whole_or_not_at_all() {
    let mut bench = Bench::opened(&[]);
    bench.duplicate();
    bench.type_in_source("before ");
    let (id, _) = bench.asked();
    let copy = Id::<Document>::mint();
    bench.answer(
        id,
        RestEvent::DocumentCreated {
            document_id: copy,
            doc_type: DocType::Prose,
        },
    );
    bench.type_in_source("during the read ");
    bench.open_copy(copy);
    bench.type_in_source("during the write ");
    assert!(bench.deltas(copy).is_empty(), "the write waits its turn");
    bench.serve();

    let deltas = bench.deltas(copy);
    let shown = format!("{:?}", read_by_another(&deltas).crdt().get_deep_value());
    assert!(shown.contains("before Hello"), "{shown}");
    assert!(!shown.contains("during"), "{shown}");
    let kept = drain(&bench.persist)
        .into_iter()
        .rev()
        .find_map(|(id, write)| match write {
            PersistWrite::Snapshot(snapshot) if id == copy => Some(snapshot),
            _ => None,
        })
        .expect("a local copy");
    let mut local = DocState::new(DocType::Prose).expect("a document");
    local.import_snapshot(&kept).expect("the copy opens");
    assert_eq!(
        local.crdt().get_deep_value(),
        read_by_another(&deltas).crdt().get_deep_value(),
        "the device keeps what the relay holds"
    );
}

/// `RESID-053`: this build cannot read the source, so a copy of it would be a
/// blank page.
#[test]
fn a_source_this_build_cannot_read_makes_no_copy() {
    let mut bench = Bench::opened(&[]);
    bench.ready(bench.source);
    bench.state.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: bench.source,
        payload: ambre_core::Payload::new(b"no engine reads this".to_vec()),
        covered_seq: Seq::<Relay>::new(9),
    });
    bench.forget();
    bench.duplicate();
    let (id, _) = bench.asked();
    let copy = Id::<Document>::mint();
    bench.answer(
        id,
        RestEvent::DocumentCreated {
            document_id: copy,
            doc_type: DocType::Prose,
        },
    );
    assert_eq!(bench.outcomes(), [Err(DuplicateFailure::Unreadable)]);
}

/// `DUP-007`: the converter thread goes away with the read, then
/// with the write. The copy fails as any other step does.
#[test]
fn a_copy_fails_with_its_converter_thread() {
    for written in [false, true] {
        let mut bench = Bench::opened(&[]);
        bench.duplicate();
        let copy = if written {
            bench.drafted()
        } else {
            let (id, _) = bench.asked();
            let copy = Id::<Document>::mint();
            bench.answer(
                id,
                RestEvent::DocumentCreated {
                    document_id: copy,
                    doc_type: DocType::Prose,
                },
            );
            copy
        };
        bench.converter = None;
        bench.serve();
        bench.assert_undone(copy, DuplicateFailure::Unreadable);
    }
}

/// `DUP-007`: a copy that failed while the converter thread worked
/// for it takes nothing of the late answer.
#[test]
fn a_late_answer_revives_no_failed_copy() {
    let mut bench = Bench::opened(&[]);
    bench.duplicate();
    let copy = bench.drafted();
    bench
        .state
        .handle_logic_event(LogicEvent::DocumentOpenFailed {
            document_id: copy,
            cause: ambre_bus::OpenFailure::Refused { code: None },
        });
    bench.assert_undone(copy, DuplicateFailure::Unreadable);
    bench.serve();
    assert!(drain(&bench.sync).is_empty());
    assert!(drain(&bench.persist).is_empty());
    assert!(!bench.state.docs.contains_key(&copy));
}
