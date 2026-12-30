//! The versions of an open document, driven through the dispatch as the page
//! drives them.

use super::*;
use crate::converter_thread::{ConverterThread, Offload, converter_channels};
use ambre_bus::DuplicateFailure;
use ambre_core::index::Pos;
use ambre_core::{ConverterFamily, ConverterRefusal, DocVersionName, Validated};
use ambre_prose::message::{DocChar, ProseCommand};
use ambre_toile::message::ToileCommand;
use ambre_trame::message::TrameCommand;

const HOUR: u64 = 60 * 60 * 1_000;

/// One Logic thread with an open document, and what it sent.
struct Bench {
    state: LogicState,
    document_id: Id<Document>,
    ui: Receiver<UiEvent>,
    sync: Receiver<SyncCommand>,
    persist: Receiver<(Id<Document>, PersistWrite)>,
    converter: ConverterThread,
}

fn drain<T>(rx: &Receiver<T>) -> Vec<T> {
    rx.try_iter().collect()
}

fn name(text: &str) -> Validated<DocVersionName> {
    Validated::parse(text.to_owned()).expect("a version name")
}

impl Bench {
    fn new(doc_type: DocType) -> Self {
        let (to_ui, ui) = test_link();
        let (to_sync, sync) = test_link();
        let (to_persist, persist) = test_link();
        let mut state = LogicState::new(to_ui, to_sync, to_persist);
        state.set_user(Id::<User>::mint());
        let (link, ends) = converter_channels(&Doorbell::new());
        state.offload = Offload::over(link);
        state.wall = WallClock::At(Instant::<Authored>::new(100 * HOUR));
        let document_id = Id::<Document>::mint();
        state.open_with_identity(document_id, doc_type);
        let mut bench = Self {
            state,
            document_id,
            ui,
            sync,
            persist,
            converter: ConverterThread::new(ends).0,
        };
        bench.role(Role::Owner);
        bench.forget();
        bench
    }

    fn role(&mut self, role: Role) {
        self.state.handle_logic_event(LogicEvent::DocumentReady {
            document_id: self.document_id,
            role,
        });
    }

    fn forget(&self) {
        drain(&self.ui);
        drain(&self.sync);
        drain(&self.persist);
    }

    fn at(&mut self, ms: u64) {
        self.state.wall = WallClock::At(Instant::<Authored>::new(100 * HOUR + ms));
    }

    fn run(&mut self, command: VersionRequest) {
        self.state.handle_logic_command(LogicCommand::Versions {
            document_id: self.document_id,
            command,
        });
        self.state.answer_pass();
    }

    fn save(&mut self, text: &str) {
        self.run(VersionRequest::Save { name: name(text) });
    }

    /// Type `text` before what the first paragraph holds.
    fn type_text(&mut self, text: &str) {
        let block_id = self.prose(self.document_id).root_blocks()[0];
        let command = AppCommand::Prose(ProseCommand::InsertText {
            block_id,
            pos: Pos::<DocChar>::ZERO,
            text: text.to_owned(),
        });
        self.state.handle_logic_command(LogicCommand::App {
            document_id: self.document_id,
            command,
        });
        self.state.answer_pass();
    }

    fn prose(&self, document_id: Id<Document>) -> &ProseState {
        match self.state.docs.get(&document_id).map(|doc| &doc.state) {
            Some(DocState::Prose(prose)) => prose,
            _ => panic!("an open Prose document"),
        }
    }

    /// The words of the first paragraph of `document_id`.
    fn text(&self, document_id: Id<Document>) -> String {
        let prose = self.prose(document_id);
        prose.text_of(&prose.root_blocks()[0]).expect("a paragraph")
    }

    fn listed(&self) -> Vec<DocVersion> {
        self.state.docs[&self.document_id].state.versions()
    }

    /// The page asks for `version`, and the converter thread reads it.
    fn open(&mut self, version: Id<id::DocVersion>) -> Id<Document> {
        self.run(VersionRequest::Open { version });
        self.fetch();
        self.serve();
        match self.told().as_slice() {
            [
                VersionAnswer::Opened {
                    version: opened,
                    outcome: Ok(view),
                },
            ] if *opened == version => *view,
            told => panic!("the version opens: {told:?}"),
        }
    }

    /// The Sync worker answers the module this thread asked for, if it did.
    fn fetch(&mut self) {
        let asked = drain(&self.sync).into_iter().any(|sent| {
            matches!(sent, SyncCommand::FetchConverter { family } if family == ConverterFamily::Versions)
        });
        if asked {
            self.state.handle_logic_event(LogicEvent::ConverterFetched {
                family: ConverterFamily::Versions,
                module: Payload::new(Vec::new()),
            });
        }
    }

    fn serve(&mut self) {
        self.converter.serve();
        self.state.take_converted();
    }

    /// What the page heard about the versions since the last look.
    fn told(&self) -> Vec<VersionAnswer> {
        drain(&self.ui)
            .into_iter()
            .filter_map(|event| match event {
                UiEvent::Versions { document_id, event } => {
                    assert_eq!(document_id, self.document_id);
                    Some(event)
                }
                _ => None,
            })
            .collect()
    }

    /// How many deltas left for the relay since the last look.
    fn sent(&self) -> usize {
        drain(&self.sync)
            .iter()
            .filter(|sent| matches!(sent, SyncCommand::SendUpdate { .. }))
            .count()
    }
}

/// `VERSION-005`, `VERSION-007`: a version opens as it stood, beside the
/// document. The relay and the store hear nothing of it, and the document
/// goes on.
#[test]
fn a_version_opens_beside_its_document() {
    let mut bench = Bench::new(DocType::Prose);
    bench.type_text("first");
    bench.save("Sent");
    bench.type_text("second ");
    let version = bench.listed()[0].id;
    bench.forget();
    let view = bench.open(version);
    assert_eq!(bench.text(view), "first");
    bench.type_text("third ");
    assert_eq!(bench.text(view), "first");
    assert_eq!(bench.text(bench.document_id), "third second first");
    bench.forget();

    bench.run(VersionRequest::Show);
    assert!(
        drain(&bench.ui).iter().any(
            |event| matches!(event, UiEvent::Viewport { document_id, .. } if *document_id == view)
        ),
        "the canvas takes the version whole"
    );
    bench.run(VersionRequest::Close);
    assert!(!bench.state.docs.contains_key(&view));
    let shown = drain(&bench.ui);
    let layout = shown.iter().any(|event| {
        matches!(
            event,
            UiEvent::Viewport {
                document_id,
                event: AppEvent::Prose(ambre_prose::message::ProseEvent::LayoutShaped { .. })
            } if *document_id == bench.document_id
        )
    });
    assert!(layout, "the canvas takes the document whole again");
    assert!(drain(&bench.sync).is_empty());
    assert!(drain(&bench.persist).is_empty());
}

/// `VERSION-007`: whatever a page sends to an open version, it writes nothing,
/// and nothing of it leaves this thread.
#[test]
fn an_open_version_takes_no_write() {
    let writes = |doc_type| match doc_type {
        DocType::Trame => vec![
            AppCommand::Trame(TrameCommand::DeleteSelectedRows),
            AppCommand::Trame(TrameCommand::Undo),
            AppCommand::Trame(TrameCommand::Redo),
        ],
        DocType::Toile => vec![
            AppCommand::Toile(ToileCommand::DeleteElements { ids: Vec::new() }),
            AppCommand::Toile(ToileCommand::Undo),
            AppCommand::Toile(ToileCommand::Redo),
        ],
        _ => vec![
            AppCommand::Prose(ProseCommand::Undo),
            AppCommand::Prose(ProseCommand::Redo),
        ],
    };
    for doc_type in [DocType::Trame, DocType::Toile, DocType::Prose] {
        let mut bench = Bench::new(doc_type);
        bench.save("Sent");
        let view = bench.open(bench.listed()[0].id);
        let before = bench.state.docs[&view].state.crdt().oplog_frontiers();
        bench.forget();
        let locale = ambre_client_core::DocumentLocale::parse("fr-FR").expect("a tag");
        let mut commands = writes(doc_type);
        commands.push(bench.state.docs[&view].state.locale_command(locale));
        for command in commands {
            assert!(ambre_bus::Mutation::is_mutating(&command));
            bench.state.handle_logic_command(LogicCommand::App {
                document_id: view,
                command,
            });
        }
        bench.state.answer_pass();
        // A close that names the version itself saves nothing either.
        let after = bench.state.docs[&view].state.crdt().oplog_frontiers();
        assert_eq!(after, before);
        bench
            .state
            .handle_logic_command(LogicCommand::CloseDocument { document_id: view });
        assert!(!bench.state.docs.contains_key(&view));
        assert!(drain(&bench.sync).is_empty(), "{doc_type:?}");
        assert!(drain(&bench.persist).is_empty(), "{doc_type:?}");
    }
}

/// `VERSION-003`: the first change after an hour marks what stood before it,
/// and the changes that follow mark nothing.
#[test]
fn an_hour_of_work_marks_one_version() {
    let mut bench = Bench::new(DocType::Prose);
    bench.type_text("first");
    assert_eq!(bench.listed().len(), 1);
    for minute in 1..=60 {
        bench.at(minute * 60_000 - 1);
        bench.type_text("x");
    }
    assert_eq!(bench.listed().len(), 1);
    let before = bench.text(bench.document_id);
    bench.at(HOUR);
    bench.type_text("late ");
    let versions = bench.listed();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].kind, DocVersionKind::Automatic);
    let view = bench.open(versions[0].id);
    assert_eq!(bench.text(view), before);
}

/// `VERSION-008`, `VERSION-011`: a restore shows the version again after a
/// mark over what it replaces, and its undo takes both back.
#[test]
fn a_restore_marks_what_it_replaces() {
    let mut bench = Bench::new(DocType::Prose);
    bench.type_text("first");
    bench.save("Sent");
    bench.type_text("second ");
    bench.open(bench.listed()[0].id);
    bench.run(VersionRequest::Restore);
    assert_eq!(bench.told(), [VersionAnswer::Restored(Ok(()))]);
    assert_eq!(bench.text(bench.document_id), "first");
    assert!(bench.sent() > 0, "a restore travels");
    let versions = bench.listed();
    assert_eq!(versions[0].kind, DocVersionKind::BeforeRestore);
    let replaced = bench.open(versions[0].id);
    assert_eq!(bench.text(replaced), "second first");

    bench.run(VersionRequest::UndoRestore);
    assert_eq!(bench.text(bench.document_id), "second first");
    assert_eq!(bench.listed(), versions[1..]);
}

/// `VERSION-011`: the undo of a restore never takes back an edit made since.
#[test]
fn an_edit_after_a_restore_stays() {
    let mut bench = Bench::new(DocType::Prose);
    bench.type_text("first");
    bench.save("Sent");
    bench.type_text("second ");
    bench.open(bench.listed()[0].id);
    bench.run(VersionRequest::Restore);
    bench.type_text("after ");
    bench.run(VersionRequest::UndoRestore);
    assert_eq!(bench.text(bench.document_id), "after first");
    assert_eq!(bench.listed()[0].kind, DocVersionKind::BeforeRestore);
}

/// `VERSION-004`: a viewer reads each version, and changes neither the list nor
/// the document.
#[test]
fn a_viewer_reads_the_versions_alone() {
    let mut bench = Bench::new(DocType::Prose);
    bench.type_text("first");
    bench.save("Sent");
    bench.type_text("second ");
    let versions = bench.listed();
    bench.role(Role::Viewer);
    bench.forget();
    let version = versions[0].id;
    let view = bench.open(version);
    assert_eq!(bench.text(view), "first");
    bench.save("Mine");
    bench.run(VersionRequest::Rename {
        version,
        name: name("Other"),
    });
    bench.run(VersionRequest::Delete { version });
    bench.run(VersionRequest::Restore);
    assert_eq!(
        bench.told(),
        [VersionAnswer::Restored(Err(VersionFailure::Refused))]
    );
    assert_eq!(bench.listed(), versions);
    assert_eq!(bench.text(bench.document_id), "second first");
    assert_eq!(bench.sent(), 0);
}

/// `VERSION-019`: the page hears of the list while it shows it, and of nothing
/// once it hides it.
#[test]
fn the_page_hears_the_list_it_shows() {
    let mut bench = Bench::new(DocType::Prose);
    bench.run(VersionRequest::Watch(VersionList::Shown));
    assert_eq!(bench.told(), [VersionAnswer::Listed(Vec::new())]);
    bench.save("Sent");
    let listed = bench.listed();
    assert_eq!(bench.told(), [VersionAnswer::Listed(listed.clone())]);
    let version = listed[0].id;
    bench.run(VersionRequest::Rename {
        version,
        name: name("Signed"),
    });
    bench.run(VersionRequest::Delete { version });
    bench.run(VersionRequest::PutBack { version });
    let lists: Vec<Vec<String>> = bench
        .told()
        .into_iter()
        .map(|event| match event {
            VersionAnswer::Listed(versions) => versions
                .iter()
                .filter_map(|version| version.name.as_ref())
                .map(|name| name.as_str().to_owned())
                .collect(),
            other => panic!("a list: {other:?}"),
        })
        .collect();
    assert_eq!(
        lists,
        [vec!["Signed".to_owned()], vec![], vec!["Signed".to_owned()]]
    );
    bench.run(VersionRequest::Watch(VersionList::Hidden));
    bench.save("Unheard");
    assert!(bench.told().is_empty());
}

/// `VERSION-019`: the page hears of a version a colleague marks, and this
/// device keeps it.
#[test]
fn the_page_hears_of_the_version_a_colleague_marks() {
    let mut alice = Bench::new(DocType::Prose);
    let mut bob = Bench::new(DocType::Prose);
    bob.document_id = alice.document_id;
    bob.state
        .open_with_identity(bob.document_id, DocType::Prose);
    bob.role(Role::Owner);
    bob.run(VersionRequest::Watch(VersionList::Shown));
    bob.forget();
    alice.save("Sent");
    let peer = ambre_core::PeerId::new(alice.state.docs[&alice.document_id].state.crdt().peer_id());
    let payload = drain(&alice.sync)
        .into_iter()
        .find_map(|sent| match sent {
            SyncCommand::SendUpdate { payload, .. } => Some(payload),
            _ => None,
        })
        .expect("the version leaves");
    bob.state.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: bob.document_id,
        delta: ambre_bus::SignedDelta {
            seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
            payload,
            nonce: FixedBytes::from_array([0; 16]),
            peer,
            user: alice.state.my_user_id,
            summary: None,
        },
    });
    bob.state.answer_pass();
    let listed = bob.listed();
    assert_eq!(listed.len(), 1);
    assert_eq!(bob.told(), [VersionAnswer::Listed(listed)]);
    assert!(!drain(&bob.persist).is_empty(), "kept on this device");
}

/// `VERSION-013`: an undo takes the edit back, and no version off the list.
#[test]
fn an_undo_leaves_the_versions() {
    let mut bench = Bench::new(DocType::Prose);
    bench.type_text("first");
    bench.save("Sent");
    let listed = bench.listed();
    let command = AppCommand::Prose(ProseCommand::Undo);
    bench.state.handle_logic_command(LogicCommand::App {
        document_id: bench.document_id,
        command,
    });
    assert_eq!(bench.text(bench.document_id), "");
    assert_eq!(bench.listed(), listed);
}

/// `VERSION-006`: a module that does not download fails the open alone, and
/// the next one asks again.
#[test]
fn a_module_that_does_not_come_leaves_the_document_open() {
    let mut bench = Bench::new(DocType::Prose);
    bench.type_text("first");
    bench.save("Sent");
    bench.forget();
    let version = bench.listed()[0].id;
    bench.run(VersionRequest::Open { version });
    bench
        .state
        .handle_logic_event(LogicEvent::ConverterRefused {
            family: ConverterFamily::Versions,
            cause: ConverterRefusal::NotFetched,
        });
    assert_eq!(
        bench.told(),
        [VersionAnswer::Opened {
            version,
            outcome: Err(VersionFailure::NotFetched),
        }]
    );
    assert_eq!(bench.text(bench.document_id), "first");
    bench.forget();
    bench.open(version);
}

/// `VERSION-006`: a version the member left before it was read opens nothing.
#[test]
fn a_version_left_too_soon_opens_nothing() {
    let mut bench = Bench::new(DocType::Prose);
    bench.save("Sent");
    let version = bench.listed()[0].id;
    bench.run(VersionRequest::Open { version });
    bench.fetch();
    bench.run(VersionRequest::Close);
    bench.told();
    bench.serve();
    assert!(bench.told().is_empty());
    assert_eq!(bench.state.docs.len(), 1);
}

/// `VERSION-007`: the document that closes takes its open version along.
#[test]
fn a_version_goes_with_its_document() {
    let mut bench = Bench::new(DocType::Trame);
    bench.save("Sent");
    bench.open(bench.listed()[0].id);
    bench
        .state
        .handle_logic_command(LogicCommand::CloseDocument {
            document_id: bench.document_id,
        });
    assert!(bench.state.docs.is_empty());
}

/// `VERSION-020`: the pictures of an open version come from its document,
/// whose key seals them.
#[test]
fn the_pictures_of_a_version_come_from_its_document() {
    let mut bench = Bench::new(DocType::Prose);
    let address: Validated<ambre_bus::ContentHash> =
        Validated::parse("a".repeat(64)).expect("an address");
    let document_id = bench.document_id;
    if let Some(DocState::Prose(prose)) = bench
        .state
        .docs
        .get_mut(&document_id)
        .map(|doc| &mut doc.state)
    {
        let after = prose.root_blocks()[0];
        prose.insert_picture(
            None,
            Some(after),
            &address,
            &Validated::new("a square"),
            ambre_core::Size::new(ambre_core::Px::new(9.0), ambre_core::Px::new(9.0)),
        );
    }
    bench.save("Sent");
    bench.open(bench.listed()[0].id);
    bench.forget();
    bench.run(VersionRequest::Show);
    let asked: Vec<Id<Document>> = drain(&bench.sync)
        .into_iter()
        .filter_map(|sent| match sent {
            SyncCommand::Rest {
                cmd: RestCommand::DownloadMedia { document_id, .. },
                ..
            } => Some(document_id),
            _ => None,
        })
        .collect();
    assert_eq!(asked, [document_id]);
}

/// `VERSION-021`: a copy asked from an open version holds what it shows, and
/// goes on once the version closed.
#[test]
fn a_copy_of_a_version_holds_what_it_shows() {
    let mut bench = Bench::new(DocType::Prose);
    bench.type_text("first");
    bench.save("Sent");
    bench.type_text("second ");
    let view = bench.open(bench.listed()[0].id);
    bench.forget();
    let id = ambre_bus::next_request();
    bench.state.handle_logic_command(LogicCommand::Duplicate {
        id,
        document_id: view,
        doc_type: DocType::Prose,
        name: Validated::parse("Copy of Report").expect("a name"),
    });
    bench.run(VersionRequest::Close);
    let draft = drain(&bench.sync)
        .into_iter()
        .find_map(|sent| match sent {
            SyncCommand::Rest {
                id,
                cmd: RestCommand::CreateDocument { .. },
            } => Some(id),
            _ => None,
        })
        .expect("a draft is asked for");
    let copy = Id::<Document>::mint();
    bench.state.handle_logic_event(LogicEvent::Rest {
        id: Some(draft),
        evt: RestEvent::DocumentCreated {
            document_id: copy,
            doc_type: DocType::Prose,
        },
    });
    assert!(!bench.state.docs.contains_key(&view), "it was read");
    bench.serve();
    bench.state.grant_identity(copy);
    bench.state.handle_logic_event(LogicEvent::DocumentReady {
        document_id: copy,
        role: Role::Owner,
    });
    drain(&bench.persist);
    bench.serve();
    let written = drain(&bench.persist)
        .into_iter()
        .rev()
        .find_map(|(document_id, write)| match write {
            PersistWrite::Snapshot(snapshot) if document_id == copy => Some(snapshot),
            _ => None,
        })
        .expect("the copy is kept");
    let failed: Vec<DuplicateFailure> = drain(&bench.ui)
        .into_iter()
        .filter_map(|event| match event {
            UiEvent::Duplicated { outcome, .. } => outcome.err(),
            _ => None,
        })
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
    let Ok(DocState::Prose(copied)) = DocState::over(DocType::Prose, &written) else {
        panic!("the copy reads");
    };
    assert_eq!(
        copied.text_of(&copied.root_blocks()[0]).as_deref(),
        Some("first")
    );
    assert!(
        copied.versions().is_empty(),
        "a copy has a history of its own"
    );
}
