//! What an open document does with a state this build cannot read
//! (`SCHEMA-006`, `SCHEMA-008`, `RESID-053`). Each test takes the path of the
//! relay, in Prose, Trame and Toile alike.

use super::*;
use ambre_bus::conduit::Receiver;
use ambre_bus::{Col, Row, SnapshotPurpose, SnapshotVerdict};
use ambre_core::crdt::{CrdtName as _, FoundationRoot};
use ambre_core::id::Snapshot;
use ambre_core::index::Pos;
use ambre_core::schema::{MetaKey, SchemaRefusal};
use ambre_core::{DeltaBytes, Payload, SnapshotBytes};
use ambre_prose::message::ProseEvent;
use ambre_toile::message::{ToileCommand, ToileEvent};
use ambre_trame::message::{CellPos, TrameEvent};
use loro::ExportMode;

/// The version of a build that does not exist yet.
const NEWER: i64 = 999;

const APPS: [DocType; 3] = [DocType::Prose, DocType::Trame, DocType::Toile];

/// One document of `doc_type` open under its session identity, before the
/// relay answered, and the outboxes of the thread.
struct Rig {
    state: LogicState,
    document_id: Id<Document>,
    doc_type: DocType,
    sync: Receiver<SyncCommand>,
    persist: Receiver<(Id<Document>, PersistWrite)>,
    ui: Receiver<UiEvent>,
}

/// What a page does to a document: the first edit of each application.
fn edit_of(state: &DocState) -> AppCommand {
    match state {
        DocState::Prose(prose) => AppCommand::Prose(ambre_prose::ProseCommand::InsertText {
            block_id: prose.root_blocks()[0],
            pos: Pos::ZERO,
            text: "typed".to_owned(),
        }),
        DocState::Trame(_) => {
            AppCommand::Trame(ambre_trame::message::TrameCommand::SetCellsBatch {
                cells: vec![(
                    CellPos {
                        row: Pos::<Row>::new(0),
                        col: Pos::<Col>::new(0),
                    },
                    "typed".to_owned(),
                )],
            })
        }
        DocState::Toile(_) => AppCommand::Toile(ToileCommand::CreateElement {
            kind: ambre_toile::logic::document::values::ElementKind::Shape(
                ambre_toile::logic::document::values::ShapeKind::Rect,
            ),
            at: kurbo::Point::new(10.0, 10.0),
            size: kurbo::Size::new(100.0, 60.0),
            content: ambre_toile::message::InitContent::None,
            fill: None,
            correlate: None,
        }),
    }
}

/// A peer that holds a document of `doc_type` under a session of its own.
fn author(doc_type: DocType) -> DocState {
    let peer = test_peer();
    let mut state = DocState::new(doc_type).expect("an engine");
    assert!(state.adopt_session(peer, test_entry(peer)));
    state
}

/// Move `state` to `version`, as the migration of another build does.
fn migrate(state: &DocState, version: i64) {
    state.crdt().commit();
    let peer = ambre_crdt::version::migration_identity(state.crdt());
    stamp(state, version, peer.get());
}

/// Write `version` into the register of `state`, under the PeerID `peer`.
fn stamp(state: &DocState, version: i64, peer: u64) {
    let doc = state.crdt();
    doc.commit();
    let own = doc.peer_id();
    doc.set_peer_id(peer).expect("a PeerID");
    doc.get_map(FoundationRoot::Meta.as_str())
        .insert(MetaKey::SchemaVersion.as_str(), version)
        .expect("a stamp");
    doc.commit();
    doc.set_peer_id(own).expect("a PeerID");
}

/// A document of `doc_type` a build of `version` holds.
fn written_at(doc_type: DocType, version: i64) -> DocState {
    let state = author(doc_type);
    migrate(&state, version);
    state
}

/// What `state` holds past `base`, as its session sends it.
fn delta_past(state: &DocState, base: &loro::VersionVector) -> Payload<DeltaBytes> {
    let own = state.crdt().peer_id();
    let end = state.crdt().oplog_vv().get(&own).copied().unwrap_or(0);
    let start = base.get(&own).copied().unwrap_or(0);
    state
        .crdt()
        .export(ExportMode::updates_in_range(vec![loro::IdSpan::new(
            own, start, end,
        )]))
        .expect("an export")
        .into()
}

/// A delta on a scaffolding no build of today writes.
fn on_foreign_scaffold() -> Payload<DeltaBytes> {
    let doc = loro::LoroDoc::new();
    doc.set_peer_id(0x5CAF).expect("a PeerID");
    let meta = doc.get_map(FoundationRoot::Meta.as_str());
    meta.insert(MetaKey::SchemaVersion.as_str(), NEWER)
        .expect("a stamp");
    doc.commit();
    let base = doc.oplog_vv();
    doc.set_peer_id(test_peer().get()).expect("a PeerID");
    meta.insert(MetaKey::Locale.as_str(), "fr")
        .expect("an edit");
    doc.commit();
    doc.export(ExportMode::updates(&base))
        .expect("an export")
        .into()
}

impl Rig {
    fn open(doc_type: DocType) -> Self {
        let (to_ui, ui) = test_link();
        let (to_sync, sync) = test_link();
        let (to_persist, persist) = test_link();
        let mut state = LogicState::new(to_ui, to_sync, to_persist);
        let document_id = Id::<Document>::mint();
        state.open_with_identity(document_id, doc_type);
        let rig = Self {
            state,
            document_id,
            doc_type,
            sync,
            persist,
            ui,
        };
        rig.forget();
        rig
    }

    /// Drop what every outbox holds.
    fn forget(&self) {
        self.sync.try_iter().for_each(drop);
        self.persist.try_iter().for_each(drop);
        self.ui.try_iter().for_each(drop);
    }

    fn event(&mut self, event: LogicEvent) {
        self.state.handle_logic_event(event);
        self.state.answer_pass();
    }

    fn command(&mut self, command: LogicCommand) {
        self.state.handle_logic_command(command);
        self.state.answer_pass();
    }

    fn serve(&mut self, payload: Payload<SnapshotBytes>, covered: u64) {
        let document_id = self.document_id;
        self.event(LogicEvent::RemoteSnapshot {
            document_id,
            payload,
            covered_seq: Seq::<Relay>::new(covered),
        });
    }

    fn receive(&mut self, payload: Payload<DeltaBytes>, seq: u64) {
        let document_id = self.document_id;
        self.event(LogicEvent::RemoteUpdate {
            document_id,
            delta: remote_delta(seq, payload),
        });
    }

    fn ready(&mut self) {
        let document_id = self.document_id;
        self.event(LogicEvent::DocumentReady {
            document_id,
            role: Role::Owner,
        });
    }

    fn restore(&mut self, snapshot: Payload<SnapshotBytes>) {
        let (document_id, doc_type) = (self.document_id, self.doc_type);
        self.command(LogicCommand::RestoreLocalSnapshot {
            document_id,
            doc_type,
            snapshot: Some(snapshot),
            deltas: Vec::new(),
            sessions: Vec::new(),
            read: ambre_bus::CopyRead::AtBoot,
        });
    }

    fn doc(&self) -> &DocState {
        &self.state.docs[&self.document_id].state
    }

    /// The user edits the page, and every window ends.
    fn edit(&mut self) {
        let command = edit_of(self.doc());
        self.command(LogicCommand::App {
            document_id: self.document_id,
            command,
        });
        self.state.flush_windows();
    }

    /// Whether an edit of the user leaves for the relay.
    fn edit_travels(&mut self) -> bool {
        self.sync.try_iter().for_each(drop);
        self.edit();
        self.sync
            .try_iter()
            .any(|command| matches!(command, SyncCommand::SendUpdate { .. }))
    }

    /// Whether anything was saved over the copy of the device.
    fn saved(&self) -> bool {
        self.persist
            .try_iter()
            .any(|(_, write)| matches!(write, PersistWrite::Snapshot(_) | PersistWrite::Delta(_)))
    }

    /// The refusals the page heard of, and the last role it was told.
    fn told(&self) -> (Vec<SchemaRefusal>, Option<Role>) {
        let mut refusals = Vec::new();
        let mut role = None;
        for event in self.ui.try_iter() {
            match event {
                UiEvent::Viewport { event, .. } => refusals.extend(refusal_in(&event)),
                UiEvent::DocumentReady { role: told, .. }
                | UiEvent::DocumentRole { role: told, .. } => role = Some(told),
                _ => {}
            }
        }
        (refusals, role)
    }

    /// Nothing of the document leaves, up to its close. That is no edit, no
    /// snapshot for the relay and no verdict on the one of a peer. Nor does
    /// anything write over the copy of the device.
    fn assert_sealed(&mut self) {
        let (document_id, app) = (self.document_id, self.doc_type);
        let before = self.doc().crdt().oplog_vv();
        assert!(!self.edit_travels(), "{app:?}: an edit left");
        assert_eq!(
            self.doc().crdt().oplog_vv(),
            before,
            "{app:?}: an edit was taken"
        );
        self.event(LogicEvent::SnapshotNeeded { document_id });
        assert!(
            !self
                .sync
                .try_iter()
                .any(|command| matches!(command, SyncCommand::SendSnapshot { .. })),
            "{app:?}: a snapshot of a refused document left"
        );
        self.event(LogicEvent::PendingSnapshot {
            document_id,
            snapshot_id: Id::<Snapshot>::genesis(document_id),
            covered_seq: Seq::<Relay>::new(0),
            payload: Payload::new(b"not a snapshot".to_vec()),
            purpose: SnapshotPurpose::Confirm,
        });
        let verdict = self.sync.try_iter().find_map(|command| match command {
            SyncCommand::SnapshotVerdict { verdict, .. } => Some(verdict),
            _ => None,
        });
        assert_eq!(verdict, Some(SnapshotVerdict::Unchecked), "{app:?}");
        self.command(LogicCommand::CloseDocument { document_id });
        assert!(
            !self.saved(),
            "{app:?}: the copy of the device was replaced"
        );
        let commands: Vec<SyncCommand> = self.sync.try_iter().collect();
        assert!(
            matches!(commands.as_slice(), [SyncCommand::CloseDocument { .. }]),
            "{app:?}: a refused document stays at a horizon it does not hold: {commands:?}"
        );
    }
}

fn refusal_in(event: &AppEvent) -> Option<SchemaRefusal> {
    match event {
        AppEvent::Prose(ProseEvent::DocumentRefused { refusal })
        | AppEvent::Trame(TrameEvent::DocumentRefused { refusal })
        | AppEvent::Toile(ToileEvent::DocumentRefused(refusal)) => Some(*refusal),
        _ => None,
    }
}

/// `SCHEMA-006`, `SCHEMA-008`, `RESID-053`: the relay serves a document a
/// newer build wrote.
#[test]
fn a_newer_document_the_relay_serves_is_refused_in_every_application() {
    for app in APPS {
        let mut rig = Rig::open(app);
        let before = rig.doc().crdt().oplog_vv();
        rig.serve(written_at(app, NEWER).export_snapshot(), 40);
        rig.ready();
        assert_eq!(rig.doc().crdt().oplog_vv(), before, "{app:?}: it was read");
        let (refusals, role) = rig.told();
        assert!(
            matches!(refusals.as_slice(), [SchemaRefusal::DocumentTooNew { .. }]),
            "{app:?}: {refusals:?}"
        );
        assert_eq!(role, Some(Role::Viewer), "{app:?}: the page takes letters");
        rig.assert_sealed();
    }
}

/// `SCHEMA-014`, `RESID-053`: bytes the CRDT engine refuses leave no empty
/// page that takes letters.
#[test]
fn bytes_no_engine_reads_from_the_relay_seal_the_document() {
    for app in APPS {
        let mut rig = Rig::open(app);
        rig.serve(Payload::new(b"no engine reads this".to_vec()), 40);
        rig.ready();
        let (refusals, role) = rig.told();
        assert_eq!(refusals, [SchemaRefusal::PayloadRejected], "{app:?}");
        assert_eq!(role, Some(Role::Viewer), "{app:?}");
        rig.assert_sealed();
    }
}

/// `SCHEMA-007` on the path of the relay.
#[test]
fn an_older_document_the_relay_serves_is_migrated() {
    for app in APPS {
        let current = i64::from(
            DocState::new(app)
                .expect("an engine")
                .schema_version()
                .get(),
        );
        let mut rig = Rig::open(app);
        rig.serve(written_at(app, current - 1).export_snapshot(), 40);
        rig.ready();
        assert_eq!(
            i64::from(rig.doc().schema_version().get()),
            current,
            "{app:?}"
        );
        assert_eq!(rig.told(), (Vec::new(), Some(Role::Owner)), "{app:?}");
        assert!(rig.edit_travels(), "{app:?}: a migrated document is closed");
    }
}

/// Two builds on one open document: a peer moves to a newer version while an
/// older one shows it. Its delta waits on the migration the older build never
/// wrote, and the snapshot that folds both is refused. What the older one
/// held stays on its device.
#[test]
fn a_peer_that_moves_to_a_newer_version_seals_the_older_one() {
    for app in APPS {
        let newer = author(app);
        let mut rig = Rig::open(app);
        rig.serve(newer.export_snapshot(), 1);
        rig.ready();
        assert!(rig.edit_travels(), "{app:?}: the two builds agree so far");
        assert!(rig.saved(), "{app:?}");
        rig.forget();

        migrate(&newer, NEWER);
        let base = newer.crdt().oplog_vv();
        newer
            .crdt()
            .get_map(FoundationRoot::Meta.as_str())
            .insert(MetaKey::Locale.as_str(), "fr")
            .expect("an edit");
        newer.crdt().commit();
        let before = rig.doc().crdt().state_vv();
        rig.receive(delta_past(&newer, &base), 2);
        assert_eq!(
            rig.doc().crdt().state_vv(),
            before,
            "{app:?}: an edit of a newer version was read"
        );
        rig.serve(newer.export_snapshot(), 2);
        let (refusals, role) = rig.told();
        assert!(
            matches!(refusals.as_slice(), [SchemaRefusal::DocumentTooNew { .. }]),
            "{app:?}: {refusals:?}"
        );
        assert_eq!(role, Some(Role::Viewer), "{app:?}");
        rig.persist.try_iter().for_each(drop);
        rig.assert_sealed();
    }
}

/// `RESID-053`: every delta of the relay waits on a scaffolding of another
/// version, and nothing of the document can be read.
#[test]
fn a_document_of_foreign_deltas_alone_is_sealed() {
    for app in APPS {
        for replayed in [true, false] {
            let foreign = on_foreign_scaffold();
            let mut rig = Rig::open(app);
            if replayed {
                let document_id = rig.document_id;
                rig.event(LogicEvent::RemoteUpdateBatch {
                    document_id,
                    deltas: vec![remote_delta(1, foreign)],
                });
            } else {
                rig.receive(foreign, 1);
            }
            rig.ready();
            assert_eq!(rig.told().1, Some(Role::Viewer), "{app:?}");
            rig.assert_sealed();
        }
    }
}

/// `RESID-053`: the copy of the device is of a newer build. The relay holds
/// nothing of the document, so the copy stays, and the page takes no letter.
#[test]
fn a_newer_copy_the_relay_knows_nothing_of_is_kept() {
    for app in APPS {
        let mut rig = Rig::open(app);
        rig.restore(written_at(app, NEWER).export_snapshot());
        assert!(!rig.edit_travels(), "{app:?}: an edit before the relay");
        rig.ready();
        let (refusals, role) = rig.told();
        assert!(!refusals.is_empty(), "{app:?}");
        assert_eq!(role, Some(Role::Viewer), "{app:?}");
        rig.assert_sealed();
    }
}

/// `RESID-012`, `RESID-053`: the relay holds a document this build reads, so
/// a refused copy of the device closes nothing.
#[test]
fn a_refused_copy_gives_way_to_what_the_relay_serves() {
    for app in APPS {
        for by_snapshot in [true, false] {
            let mut rig = Rig::open(app);
            rig.restore(Payload::new(b"a damaged row".to_vec()));
            let peer = author(app);
            if by_snapshot {
                rig.serve(peer.export_snapshot(), 1);
            } else {
                rig.receive(delta_past(&peer, &loro::VersionVector::default()), 1);
            }
            rig.ready();
            assert_eq!(rig.told().1, Some(Role::Owner), "{app:?}");
            assert!(rig.edit_travels(), "{app:?}: the document stays closed");
        }
    }
}

/// Audit `W444`: an editor rewrites the version register. No member is locked
/// out, whichever way the rewrite reaches them, and the copy each one stores
/// opens again.
#[test]
fn a_register_an_editor_rewrote_locks_no_one_out() {
    for app in APPS {
        let mallory = author(app);
        let clean = mallory.export_snapshot();
        let base = mallory.crdt().oplog_vv();
        stamp(&mallory, NEWER, mallory.crdt().peer_id());
        for by_snapshot in [true, false] {
            let mut rig = Rig::open(app);
            if by_snapshot {
                rig.serve(mallory.export_snapshot(), 2);
            } else {
                rig.serve(clean.clone(), 1);
                rig.receive(delta_past(&mallory, &base), 2);
            }
            rig.ready();
            assert_eq!(rig.told(), (Vec::new(), Some(Role::Owner)), "{app:?}");
            assert!(rig.edit_travels(), "{app:?}: the document is locked");
            let mut again = DocState::new(app).expect("an engine");
            assert!(
                again.import_snapshot(&rig.doc().export_snapshot()).is_ok(),
                "{app:?}: the stored copy does not open"
            );
        }
    }
}

/// `RESID-053`: a sealed document reopens from the copy of the device and
/// asks the relay for everything. It takes edits again once the relay serves
/// a state this build reads.
#[test]
fn a_sealed_document_reopens_once_it_can_be_read() {
    for app in APPS {
        let peer = author(app);
        let mut rig = Rig::open(app);
        rig.serve(written_at(app, NEWER).export_snapshot(), 40);
        rig.ready();
        let (document_id, doc_type) = (rig.document_id, rig.doc_type);
        rig.command(LogicCommand::CloseDocument { document_id });
        rig.forget();
        rig.command(LogicCommand::OpenDocument {
            document_id,
            doc_type,
        });
        assert!(
            rig.persist
                .try_iter()
                .any(|(_, write)| matches!(write, PersistWrite::ReadBack { .. })),
            "{app:?}: the copy was not read back"
        );
        rig.command(LogicCommand::RestoreLocalSnapshot {
            document_id,
            doc_type,
            snapshot: None,
            deltas: Vec::new(),
            sessions: Vec::new(),
            read: ambre_bus::CopyRead::ToReopen,
        });
        rig.state.grant_identity(document_id);
        rig.serve(peer.export_snapshot(), 41);
        rig.ready();
        assert_eq!(rig.told().1, Some(Role::Owner), "{app:?}");
        assert!(rig.edit_travels(), "{app:?}: it stays sealed");
    }
}
