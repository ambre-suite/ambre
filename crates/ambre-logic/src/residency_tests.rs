use super::*;
use ambre_bus::conduit::Receiver;
use ambre_core::index::Pos;
use ambre_prose::message::DocChar;

fn drain<T>(rx: &Receiver<T>) -> Vec<T> {
    rx.try_iter().collect()
}

/// The state, its one document, and the Sync, persist and UI outboxes.
///
/// Written out at its uses, the type fails `clippy::type_complexity`.
type Opened = (
    LogicState,
    Id<Document>,
    Receiver<SyncCommand>,
    Receiver<(Id<Document>, PersistWrite)>,
    Receiver<UiEvent>,
);

/// A state with one Prose document open under its session identity, the
/// relay's numbers up to 4 applied.
fn opened() -> Opened {
    let (to_ui, ui) = test_link();
    let (to_sync, sync) = test_link();
    let (to_persist, persist) = test_link();
    let mut state = LogicState::new(to_ui, to_sync, to_persist);
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Prose);
    if let Some(doc) = state.docs.get_mut(&document_id) {
        doc.ledger.reset(
            ambre_core::Seq::<ambre_core::Relay>::new(4),
            doc.state.crdt().oplog_vv(),
        );
    }
    drain(&sync);
    drain(&persist);
    drain(&ui);
    (state, document_id, sync, persist, ui)
}

/// Holds `RESID-001` and `RESID-006`. A document whose view closed
/// reaches the local store whole, then leaves memory. Sync keeps it at
/// the horizon it holds.
#[test]
fn a_closed_document_reaches_the_store_then_leaves_memory() {
    let (mut state, document_id, sync, persist, _ui) = opened();
    state.handle_logic_command(LogicCommand::CloseDocument { document_id });
    assert!(!state.docs.contains_key(&document_id));
    let writes: Vec<PersistWrite> = drain(&persist).into_iter().map(|(_, w)| w).collect();
    assert!(
        matches!(
            writes.as_slice(),
            [PersistWrite::Snapshot(_), PersistWrite::Hidden]
        ),
        "the document left memory unsaved: {writes:?}"
    );
    let commands = drain(&sync);
    assert!(
        matches!(
            commands.as_slice(),
            [SyncCommand::ReleaseDocument {
                applied_seq,
                ..
            }] if applied_seq.get() == 4
        ),
        "got {commands:?}"
    );
}

/// Holds `RESID-003`: a document a view still shows stays in memory
/// while another closes.
#[test]
fn a_shown_document_never_leaves_memory() {
    let (mut state, shown, _sync, _persist, _ui) = opened();
    let other = Id::<Document>::mint();
    state.handle_logic_command(LogicCommand::OpenDocument {
        document_id: other,
        doc_type: DocType::Prose,
    });
    state.handle_logic_command(LogicCommand::CloseDocument { document_id: other });
    assert!(state.docs.contains_key(&shown));
    assert!(!state.docs.contains_key(&other));
}

/// Holds `RESID-010` on the Logic side, and `RESID-011`. A reopen reads
/// the local copy back before Sync opens. It resumes after the horizon
/// and clears the badge.
#[test]
fn a_reopen_starts_from_the_local_copy() {
    let (mut state, document_id, sync, persist, ui) = opened();
    state.handle_logic_command(LogicCommand::CloseDocument { document_id });
    let saved = drain(&persist).into_iter().find_map(|(_, w)| match w {
        PersistWrite::Snapshot(bytes) => Some(bytes),
        _ => None,
    });
    drain(&sync);
    drain(&ui);
    state.handle_logic_command(LogicCommand::OpenDocument {
        document_id,
        doc_type: DocType::Prose,
    });
    assert!(
        matches!(
            drain(&persist).as_slice(),
            [(_, PersistWrite::Shown), (_, PersistWrite::ReadBack { .. })]
        ),
        "the reopen did not read the local copy"
    );
    assert!(
        drain(&sync).is_empty(),
        "Sync opened before the copy landed"
    );
    state.handle_logic_command(LogicCommand::RestoreLocalSnapshot {
        document_id,
        doc_type: DocType::Prose,
        snapshot: saved,
        deltas: Vec::new(),
        sessions: Vec::new(),
        read: ambre_bus::CopyRead::ToReopen,
    });
    assert!(matches!(
        drain(&sync).as_slice(),
        [SyncCommand::OpenDocument { .. }]
    ));
    let doc = state.docs.get(&document_id).expect("reopened");
    assert_eq!(
        doc.ledger.contiguous_end(),
        ambre_core::Seq::<ambre_core::Relay>::new(4)
    );
    assert!(drain(&ui).iter().any(|event| matches!(
        event,
        UiEvent::Activity { counters, .. } if *counters == ActivityCounters::default()
    )));
}

/// Holds `RESID-012`: a reopen whose local copy is missing or refused
/// drops the light subscription, so Sync fetches the whole document.
#[test]
fn a_reopen_with_no_usable_copy_fetches_from_the_relay() {
    for snapshot in [None, Some(b"not a document".to_vec())] {
        let (mut state, document_id, sync, _persist, _ui) = opened();
        state.handle_logic_command(LogicCommand::CloseDocument { document_id });
        state.handle_logic_command(LogicCommand::OpenDocument {
            document_id,
            doc_type: DocType::Prose,
        });
        drain(&sync);
        state.handle_logic_command(LogicCommand::RestoreLocalSnapshot {
            document_id,
            doc_type: DocType::Prose,
            snapshot: snapshot.map(Into::into),
            deltas: Vec::new(),
            sessions: Vec::new(),
            read: ambre_bus::CopyRead::ToReopen,
        });
        let commands = drain(&sync);
        assert!(
            matches!(
                commands.as_slice(),
                [
                    SyncCommand::CloseDocument { .. },
                    SyncCommand::OpenDocument { .. }
                ]
            ),
            "got {commands:?}"
        );
    }
}

/// Holds `AUTHOR-055`: a reopened board whose local copy cannot be read starts
/// afresh under the same view. Its next pictures are newer than those the view
/// took.
#[test]
fn a_reopened_board_with_no_usable_copy_goes_on_from_its_view() {
    let (to_ui, ui) = test_link();
    let (to_sync, _sync) = test_link();
    let (to_persist, _persist) = test_link();
    let mut state = LogicState::new(to_ui, to_sync, to_persist);
    let document_id = Id::<Document>::mint();
    let doc_type = DocType::Toile;
    state.open_with_identity(document_id, doc_type);
    state.handle_logic_command(LogicCommand::CloseDocument { document_id });
    state.handle_logic_command(LogicCommand::OpenDocument {
        document_id,
        doc_type,
    });
    let look = |state: &mut LogicState, x| {
        state.handle_logic_command(LogicCommand::App {
            document_id,
            command: AppCommand::Toile(ambre_toile::ToileCommand::SetViewport(
                ambre_toile::message::Viewport {
                    center: kurbo::Point::new(x, 0.0),
                    ..Default::default()
                },
            )),
        });
        let mut pictures = drain(&ui).into_iter().filter_map(|event| match event {
            UiEvent::Viewport {
                event: AppEvent::Toile(ambre_toile::ToileEvent::ViewportData(shown)),
                ..
            } => Some(shown.version),
            _ => None,
        });
        pictures.next_back().expect("a picture")
    };
    look(&mut state, 0.0);
    look(&mut state, 100.0);
    let held = look(&mut state, 200.0);
    state.handle_logic_command(LogicCommand::RestoreLocalSnapshot {
        document_id,
        doc_type,
        snapshot: Some(b"not a document".to_vec().into()),
        deltas: Vec::new(),
        sessions: Vec::new(),
        read: ambre_bus::CopyRead::ToReopen,
    });
    assert!(look(&mut state, 300.0) > held, "newer than the view holds");
}

/// Holds `RESID-018`. While the store refuses an unsent change, no edit
/// is taken and the user is warned once. Editing resumes once the store
/// takes the change again, or once the relay holds it.
#[test]
fn a_full_store_pauses_editing_until_the_change_is_safe() {
    use ambre_prose::message::ProseCommand;
    let (mut state, document_id, _sync, persist, ui) = opened();
    let DocState::Prose(prose) = &state.docs[&document_id].state else {
        panic!("the rig opened a Prose document");
    };
    let block_id = prose.root_blocks()[0];
    let edit = |state: &mut LogicState| {
        state.handle_logic_command(LogicCommand::App {
            document_id,
            command: AppCommand::Prose(ProseCommand::InsertText {
                block_id,
                pos: Pos::<DocChar>::ZERO,
                text: "a".to_owned(),
            }),
        });
        state.answer_pass();
        drain(&persist).iter().any(|(_, w)| w.is_write())
    };
    for _ in 0..2 {
        state.handle_logic_command(LogicCommand::LocalStoreFull {
            document_id,
            room: ambre_bus::StoreRoom::Full,
        });
    }
    let warnings = drain(&ui)
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                UiEvent::SyncWarning {
                    code: SyncWarningCode::LocalStoreFull,
                    ..
                }
            )
        })
        .count();
    assert_eq!(warnings, 1, "the user was not warned once");
    assert!(
        !edit(&mut state),
        "an edit was taken while the store is full"
    );
    // The view drew the letter, so it hears the text to go back to (`BUS-051`).
    assert!(
        drain(&ui).iter().any(|event| matches!(
            event,
            UiEvent::Viewport {
                event: AppEvent::Prose(_),
                ..
            }
        )),
        "the view keeps a letter nothing holds"
    );
    state.handle_logic_command(LogicCommand::LocalStoreFull {
        document_id,
        room: ambre_bus::StoreRoom::Free,
    });
    assert!(edit(&mut state), "editing did not resume once space freed");
    state.handle_logic_command(LogicCommand::LocalStoreFull {
        document_id,
        room: ambre_bus::StoreRoom::Full,
    });
    state.handle_logic_event(LogicEvent::Released { document_id });
    assert!(
        edit(&mut state),
        "editing did not resume once the relay held the change"
    );
}
