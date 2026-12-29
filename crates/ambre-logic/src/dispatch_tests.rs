use super::*;
use ambre_bus::{Authored, Instant};
use ambre_bus::{Col, Row};
use ambre_bus::{Request, RestCommand, RestEvent};
use ambre_core::Seq;
use ambre_core::index::Pos;
use ambre_prose::message::DocChar;
use ambre_toile::message::ToileCommand;
use ambre_trame::logic::gestures;
use ambre_trame::message::TrameCommand;

/// A `LogicState` wired to two drainable receivers (UI-bound, Sync-bound).
fn harness() -> (LogicState, Receiver<UiEvent>, Receiver<SyncCommand>) {
    let (to_ui, ui_rx) = test_link();
    let (to_sync, sync_rx) = test_link();
    // The persist queue is drained by the Main thread in production; tests
    // keep the receiver alive so sends never fail.
    let (to_persist, persist_rx) = test_link();
    std::mem::forget(persist_rx);
    (LogicState::new(to_ui, to_sync, to_persist), ui_rx, sync_rx)
}

/// The events a resend hands the view of `document_id`, and whether it
/// sent anything to the Sync worker.
fn resent(doc_type: DocType) -> (Vec<AppEvent>, bool) {
    let (mut state, ui, sync) = harness();
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, doc_type);
    ui.try_iter().for_each(drop);
    sync.try_iter().for_each(drop);
    state.handle_logic_command(LogicCommand::ResendState { document_id });
    let events = ui
        .try_iter()
        .map(|ev| match ev {
            UiEvent::Viewport {
                document_id: id,
                event,
            } if id == document_id => event,
            other => panic!("a resend sent {other:?}"),
        })
        .collect();
    (events, sync.try_recv().is_ok())
}

/// The collaborators of a document reach the header as one set, sent
/// once per change (`CHROME-264`). A sample adds its sender, a repeat
/// sends nothing, and a departure sends the set that remains.
#[test]
fn the_collaborators_of_a_document_reach_the_header_on_each_change() {
    let (mut state, ui, _sync) = harness();
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Trame);
    ui.try_iter().for_each(drop);
    let peers_sent = |ui: &Receiver<UiEvent>| {
        ui.try_iter()
            .filter_map(|ev| match ev {
                UiEvent::Peers {
                    document_id: id,
                    peers,
                } if id == document_id => Some(peers),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let bruno = Id::<User>::mint();
    let sample = || LogicEvent::RemoteEphemeral {
        document_id,
        from_user_id: bruno,
        payload: ambre_core::Payload::new(Vec::new()),
    };
    state.handle_logic_event(sample());
    assert_eq!(peers_sent(&ui), [vec![bruno]]);
    state.handle_logic_event(sample());
    assert!(
        peers_sent(&ui).is_empty(),
        "an unchanged set is not sent again"
    );
    state.handle_logic_event(LogicEvent::PeerLeft {
        document_id,
        user_id: bruno,
    });
    assert_eq!(peers_sent(&ui), [Vec::<Id<User>>::new()]);
}

/// `PRESENCE-018`: the local user's own sample, the relay's echo or
/// another device of theirs, reaches the presence of no application and
/// sends the view nothing. The same sample from another user does, so the
/// absence is the filter's and not a malformed sample's.
#[test]
fn the_local_users_own_sample_reaches_no_application() {
    use ambre_core::{Instant, PageLoad};
    use ambre_toile::message::PresencePayload;
    let (mut state, ui, sync) = harness();
    let me = Id::<User>::mint();
    let other = Id::<User>::mint();
    state.set_user(me);
    let toile = Id::<Document>::mint();
    let prose = Id::<Document>::mint();
    state.open_with_identity(toile, DocType::Toile);
    state.open_with_identity(prose, DocType::Prose);
    let toile_sample = match state.docs.get_mut(&toile).map(|d| &mut d.state) {
        Some(DocState::Toile(board)) => board
            .handle_command(ToileCommand::Presence {
                payload: PresencePayload::default(),
                now: Instant::<PageLoad>::new(0.0),
            })
            .ephemeral
            .expect("a presence command broadcasts a sample"),
        other => panic!("the board opened as {other:?}"),
    };
    let prose_sample = match state.docs.get_mut(&prose).map(|d| &mut d.state) {
        Some(DocState::Prose(text)) => {
            let block_id = text.root_blocks()[0];
            text.handle_command(ambre_prose::message::ProseCommand::UpdateCursor {
                pos: ambre_prose::message::CursorPosition {
                    block_id,
                    offset: Pos::<DocChar>::ZERO,
                    anchor: None,
                },
                told: ambre_prose::message::CaretAudience::Peers,
            })
            .ephemeral
            .expect("a placed caret broadcasts a sample")
        }
        other => panic!("the text opened as {other:?}"),
    };
    ui.try_iter().for_each(drop);
    sync.try_iter().for_each(drop);
    let presence_sent = |ui: &Receiver<UiEvent>| {
        ui.try_iter()
            .filter(|ev| matches!(ev, UiEvent::Presence { .. }))
            .count()
    };
    let hold = |state: &LogicState, user: Id<User>| {
        let board = match state.docs.get(&toile).map(|d| &d.state) {
            Some(DocState::Toile(board)) => board.live_peers().contains(&user),
            _ => false,
        };
        let text = match state.docs.get(&prose).map(|d| &d.state) {
            Some(DocState::Prose(text)) => text.presence_of(user).is_some(),
            _ => false,
        };
        (board, text)
    };
    let send = |state: &mut LogicState, from_user_id: Id<User>| {
        for (document_id, payload) in [(toile, &toile_sample), (prose, &prose_sample)] {
            state.handle_logic_event(LogicEvent::RemoteEphemeral {
                document_id,
                from_user_id,
                payload: payload.clone(),
            });
        }
    };

    send(&mut state, me);
    assert_eq!(
        presence_sent(&ui),
        0,
        "the user's own sample reached a view"
    );
    assert_eq!(
        hold(&state, me),
        (false, false),
        "an application holds the user"
    );

    send(&mut state, other);
    assert_eq!(
        presence_sent(&ui),
        2,
        "another user's sample reaches each view"
    );
    assert_eq!(hold(&state, other), (true, true));
}

/// `BUS-042`, `BUS-045`: a resend hands a Trame view what draws it whole.
/// That is the re-fetch of its window, its tabs, its cell toggles and its
/// undo state. Nothing reaches the relay.
#[test]
fn a_resend_hands_a_trame_view_its_whole_state() {
    use ambre_trame::message::TrameEvent;
    let (events, synced) = resent(DocType::Trame);
    assert!(!synced, "a resend reached the Sync worker");
    let has = |want: fn(&TrameEvent) -> bool| {
        events
            .iter()
            .any(|ev| matches!(ev, AppEvent::Trame(e) if want(e)))
    };
    assert!(has(|e| matches!(e, TrameEvent::DataReset)));
    assert!(has(|e| matches!(e, TrameEvent::SheetList { .. })));
    assert!(has(|e| matches!(e, TrameEvent::StyleApplied { .. })));
    assert!(has(|e| matches!(e, TrameEvent::UndoState { .. })));
}

/// `BUS-042`, `BUS-045`: a resend hands a Toile view what draws it whole.
/// That is its viewport, the changes its panels re-read on, and its undo
/// state. Nothing reaches the relay.
#[test]
fn a_resend_hands_a_toile_view_its_whole_state() {
    use ambre_toile::message::ToileEvent;
    let (events, synced) = resent(DocType::Toile);
    assert!(!synced, "a resend reached the Sync worker");
    let has = |want: fn(&ToileEvent) -> bool| {
        events
            .iter()
            .any(|ev| matches!(ev, AppEvent::Toile(e) if want(e)))
    };
    assert!(has(|e| matches!(e, ToileEvent::ViewportData(_))));
    assert!(has(|e| matches!(e, ToileEvent::BoardChanged)));
    assert!(has(|e| matches!(e, ToileEvent::DeckChanged)));
    assert!(has(|e| matches!(e, ToileEvent::UndoState { .. })));
}

/// `BUS-042`, `BUS-045`: a resend of a document this thread does not hold
/// answers nothing.
#[test]
fn a_resend_of_a_document_not_open_answers_nothing() {
    let (mut state, ui, sync) = harness();
    state.handle_logic_command(LogicCommand::ResendState {
        document_id: Id::<Document>::mint(),
    });
    assert!(ui.try_recv().is_err());
    assert!(sync.try_recv().is_err());
}

/// Drive the native export on a live document of `doc_type` and hand back
/// the bytes the UI would download.
///
/// Goes through the real dispatcher rather than calling the engine, because
/// the rule under test is exactly what the dispatcher adds. The header's
/// identity comes from the registry that keyed the document, and an engine
/// has no way to supply it.
fn exported_file(doc_type: DocType, document_id: Id<Document>) -> Vec<u8> {
    let (mut state, ui, _sync) = harness();
    state.open_with_identity(document_id, doc_type);
    let command = match doc_type {
        DocType::Trame => AppCommand::Trame(TrameCommand::export(
            ambre_trame::message::TrameExport::Ambre,
        )),
        DocType::Toile => AppCommand::Toile(ToileCommand::export(
            ambre_toile::message::ToileExport::Ambre,
        )),
        DocType::Prose => AppCommand::Prose(ambre_prose::message::ProseCommand::Interop(
            ambre_bus::interop::InteropRequest::Export(ambre_prose::message::ExportFormat::Ambre),
        )),
        other => panic!("no engine for {other:?}"),
    };
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command,
    });
    // The answer is the one event carrying bytes; every other event the open
    // produced is a viewport refresh.
    std::iter::from_fn(|| ui.try_recv().ok())
        .find_map(|evt| match evt {
            UiEvent::Viewport { event, .. } => event
                .exported_file()
                .map(|file| file.data.as_bytes().to_vec()),
            _ => None,
        })
        .expect("the export answered with bytes")
}

/// The bytes the native export would answer with, for a document already
/// live in `state`. The command path itself is driven by
/// [`exported_file`]; this reads the same answer without a second registry.
fn exported_file_from(state: &LogicState, document_id: Id<Document>) -> Vec<u8> {
    let doc = state.docs.get(&document_id).expect("a live document");
    let event = doc.state.ambre_file_event(document_id);
    match event.exported_file() {
        Some(file) => file.data.as_bytes().to_vec(),
        None => panic!("the export answered with {event:?}"),
    }
}

/// `PROSE-IO-020`, `PROSE-IO-028`: the save command reaches the
/// dispatcher, and the file it writes opens in a fresh Prose document.
#[test]
fn a_prose_document_saves_to_a_native_file_and_reopens() {
    let document_id = Id::<Document>::mint();
    let bytes = exported_file(DocType::Prose, document_id);
    let mut reopened =
        ambre_prose::logic::ProseState::with_peer(ambre_core::PeerId::new(9)).expect("a document");
    let (id, _) = reopened
        .import_ambre_plaintext(&ambre_core::Payload::<ambre_core::PlaintextContainer>::new(
            bytes,
        ))
        .expect("the file opens");
    assert_eq!(id, document_id);
}

/// `PROSE-062`: one outcome, three destinations.
///
/// The display events reach the UI thread. The delta reaches the Sync
/// worker under the document id the registry keyed, and the presence
/// sample reaches it as an ephemeral. An engine answers a value and sends
/// nothing, so this fan-out is the dispatcher's whole job and no
/// engine-side test can reach it.
#[test]
fn a_prose_outcome_reaches_the_ui_thread_and_the_sync_worker() {
    let (mut state, ui, sync) = harness();
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Prose);
    // The opening's own sends leave with its pass.
    state.answer_pass();
    while sync.try_recv().is_ok() {}
    let block = match &state.docs.get(&document_id).expect("a live document").state {
        DocState::Prose(prose) => prose.root_blocks()[0],
        other => panic!("the registry opened {other:?}"),
    };
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Prose(ambre_prose::message::ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: "typed".to_owned(),
        }),
    });
    // The delta leaves at the end of the pass (`SYNC-192`).
    state.answer_pass();

    let confirmed = std::iter::from_fn(|| ui.try_recv().ok())
        .find_map(|evt| match evt {
            UiEvent::Viewport {
                event: AppEvent::Prose(ambre_prose::message::ProseEvent::DocUpdated { payload }),
                document_id: id,
            } if id == document_id => Some(payload),
            _ => None,
        })
        .expect("the confirmed change reached the UI thread");
    let broadcast = std::iter::from_fn(|| sync.try_recv().ok())
        .find_map(|cmd| match cmd {
            SyncCommand::SendUpdate {
                document_id: id,
                payload,
                ..
            } if id == document_id => Some(payload),
            _ => None,
        })
        .expect("the delta reached the Sync worker");
    // One outcome, and the two halves carry the same bytes: the event is
    // not a re-export (`PROSE-023`).
    assert_eq!(ambre_core::LoroPayload::Delta(broadcast), confirmed);
}

/// A letter typed in a paragraph while a peer joins it reaches the peer though
/// the user types nothing more. The import that puts it back sends it, and no
/// operation of the peer leaves again.
#[test]
fn a_letter_put_back_by_an_import_leaves_for_the_relay() {
    use ambre_prose::message::ProseCommand;
    let (mut state, _ui, sync) = harness();
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Prose);
    let me = page(&mut state, document_id).crdt().peer_id();
    let send = |state: &mut LogicState, command| {
        state.handle_logic_command(LogicCommand::App {
            document_id,
            command: AppCommand::Prose(command),
        });
        state.answer_pass();
    };
    fn page(state: &mut LogicState, id: Id<Document>) -> &mut ambre_prose::logic::ProseState {
        match &mut state.docs.get_mut(&id).expect("a live document").state {
            DocState::Prose(prose) => prose,
            other => panic!("the registry opened {other:?}"),
        }
    }
    let first = page(&mut state, document_id).root_blocks()[0];
    let typed = |block_id, at, text: &str| ProseCommand::InsertText {
        block_id,
        pos: Pos::<DocChar>::new(at),
        text: text.to_owned(),
    };
    send(&mut state, typed(first, 0, "Hellotwo"));
    let split = ProseCommand::SplitBlock {
        block_id: first,
        pos: Pos::<DocChar>::new(5),
    };
    send(&mut state, split);
    let second = page(&mut state, document_id).root_blocks()[1];
    let mut peer =
        ambre_prose::logic::ProseState::with_peer(ambre_core::PeerId::new(9)).expect("a document");
    peer.import_snapshot(&page(&mut state, document_id).export_snapshot())
        .expect("the peer opens it");
    let joined = peer
        .handle_command(ProseCommand::DeleteRange {
            anchor: (first, Pos::<DocChar>::new(5)),
            focus: (second, Pos::<DocChar>::ZERO),
        })
        .update
        .expect("the join of the peer");
    send(&mut state, typed(second, 3, "s"));
    while let Ok(command) = sync.try_recv() {
        if let SyncCommand::SendUpdate { payload, .. } = command {
            peer.apply_remote(&payload);
        }
    }
    assert_eq!(peer.text_of(&first).as_deref(), Some("Hellotwo"));

    state.apply_remote(
        document_id,
        ambre_core::Seq::<ambre_core::Relay>::new(9),
        ambre_core::LoroPayloadRef::Delta(&joined),
    );
    state.answer_pass();
    let sent = std::iter::from_fn(|| sync.try_recv().ok())
        .find_map(|command| match command {
            SyncCommand::SendUpdate { payload, .. } => Some(payload),
            _ => None,
        })
        .expect("the letter leaves with the pass");
    assert!(
        sent_by(sent.as_bytes(), ambre_core::PeerId::new(me)),
        "the user's own operations"
    );
    peer.apply_remote(&sent);
    for text in [
        peer.text_of(&first),
        page(&mut state, document_id).text_of(&first),
    ] {
        assert_eq!(text.as_deref(), Some("Hellotwos"));
    }
}

/// A picture of a Prose document leaves for the Sync worker with the
/// document's id. Its answer comes back to the document, which tells the
/// view what the address shows (`features/ambre-spec-prose-images.md
/// section 3`).
/// The spell checker of Prose
/// (`4-Prose/features/ambre-spec-prose-spell-check.md`). A Prose document
/// in French is checked on the converter thread, in the French spelling
/// module the Sync worker fetched for it. Sync is asked for the module by
/// its family alone, and no command it receives carries a word of the
/// text.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_prose_spell_check_runs_on_the_converter_thread_and_sync_sees_no_word() {
    use ambre_prose::message::{DocChar, ProseCommand, ProseEvent};
    let (mut state, ui, sync) = harness();
    let mut thread = converter_thread(&mut state);
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Prose);
    state.answer_pass();
    let block = match &state.docs.get(&document_id).expect("a live document").state {
        DocState::Prose(prose) => prose.root_blocks()[0],
        other => panic!("the registry opened {other:?}"),
    };
    for command in [
        ProseCommand::SetDocumentLocale {
            locale: ambre_client_core::DocumentLocale::parse("fr").expect("a tag"),
        },
        ProseCommand::InsertText {
            block_id: block,
            pos: ambre_core::index::Pos::<DocChar>::ZERO,
            text: "Une maisn bleue".to_owned(),
        },
    ] {
        state.handle_logic_command(LogicCommand::App {
            document_id,
            command: AppCommand::Prose(command),
        });
    }
    state.answer_pass();
    let to_sync: Vec<SyncCommand> = sync.try_iter().collect();
    let fetches: Vec<_> = to_sync
        .iter()
        .filter_map(|cmd| match cmd {
            SyncCommand::FetchConverter { family } => Some(*family),
            _ => None,
        })
        .collect();
    assert_eq!(fetches, vec![ambre_core::ConverterFamily::SpellFr]);
    for cmd in &to_sync {
        assert!(
            !format!("{cmd:?}").contains("maisn"),
            "no command to Sync names a word"
        );
    }
    state.handle_logic_event(LogicEvent::ConverterFetched {
        family: ambre_core::ConverterFamily::SpellFr,
        module: ambre_core::Payload::new(Vec::new()),
    });
    thread.serve();
    state.take_converted();
    state.answer_pass();
    let underlined = ui.try_iter().find_map(|event| match event {
        UiEvent::Viewport {
            event: AppEvent::Prose(ProseEvent::Misspelled { block_id, ranges }),
            ..
        } if block_id == block => Some(ranges),
        _ => None,
    });
    let ranges = underlined.expect("the view was told the misspelled word");
    assert_eq!(
        ranges
            .iter()
            .map(|r| r.to_usize_range())
            .collect::<Vec<_>>(),
        vec![4..9]
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_prose_picture_is_asked_for_with_its_document_and_answered_to_it() {
    use ambre_prose::message::{PictureShown, ProseEvent};
    let (mut state, ui, sync) = harness();
    let mut thread = converter_thread(&mut state);
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Prose);
    state.answer_pass();
    let block = match &state.docs.get(&document_id).expect("a live document").state {
        DocState::Prose(prose) => prose.root_blocks()[0],
        other => panic!("the registry opened {other:?}"),
    };
    let address =
        ambre_core::Validated::<ambre_core::ContentHash>::parse("c".repeat(64)).expect("a hash");
    match &mut state
        .docs
        .get_mut(&document_id)
        .expect("a live document")
        .state
    {
        DocState::Prose(prose) => prose.insert_picture(
            None,
            Some(block),
            &address,
            &ambre_core::Validated::default(),
            ambre_core::Size::new(ambre_core::Px::new(4.0), ambre_core::Px::new(4.0)),
        ),
        other => panic!("the registry opened {other:?}"),
    };
    // The next edit of the page lays the picture out.
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Prose(ambre_prose::message::ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: "typed".to_owned(),
        }),
    });
    state.answer_pass();
    let asked = sync.try_iter().find_map(|cmd| match cmd {
        SyncCommand::Rest {
            id,
            cmd:
                RestCommand::DownloadMedia {
                    document_id: on,
                    content_hash,
                },
        } => Some((id, on, content_hash)),
        _ => None,
    });
    let (id, on, content_hash) = asked.expect("the layout asked for the picture");
    assert_eq!((on, content_hash), (document_id, address.clone()));
    assert_eq!(state.rest_routes.get(&id), Some(&document_id));
    ui.try_iter().for_each(drop);
    state.handle_logic_event(LogicEvent::Rest {
        id: Some(id),
        evt: RestEvent::MediaDownloaded {
            document_id,
            content_hash: address,
            data: ambre_core::Payload::new(solid_png(3, 2)),
        },
    });
    state.answer_pass();
    // The PNG decodes on the converter thread, never here (`ARCH-097`).
    state.handle_logic_event(LogicEvent::ConverterFetched {
        family: ambre_core::ConverterFamily::Images,
        module: ambre_core::Payload::new(Vec::new()),
    });
    thread.serve();
    state.take_converted();
    state.answer_pass();
    let ready = ui.try_iter().any(|event| {
        matches!(
            event,
            UiEvent::Viewport {
                event: AppEvent::Prose(ProseEvent::PictureState {
                    shown: PictureShown::Ready(_),
                    ..
                }),
                ..
            }
        )
    });
    assert!(ready, "the view was told the picture decoded");
    assert!(state.rest_routes.is_empty(), "the route was consumed");
}

/// `PROSE-UI-006`: the layout reaches the view computed and shaped. The
/// view adopts it from the event alone, and holds nothing that could lay
/// text out. A caret move writes nothing, so it sends no layout.
#[test]
fn the_view_draws_a_layout_the_logic_thread_computed() {
    use ambre_prose::message::ProseEvent;
    let (mut state, ui, _sync) = harness();
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Prose);
    state.answer_pass();
    let block = match &state.docs.get(&document_id).expect("a live document").state {
        DocState::Prose(prose) => prose.root_blocks()[0],
        other => panic!("the registry opened {other:?}"),
    };
    let prose = |command| LogicCommand::App {
        document_id,
        command: AppCommand::Prose(command),
    };
    state.handle_logic_command(prose(ambre_prose::message::ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "typed".to_owned(),
    }));
    state.answer_pass();
    let drain = |ui: &Receiver<UiEvent>| -> Vec<ProseEvent> {
        std::iter::from_fn(|| ui.try_recv().ok())
            .filter_map(|event| match event {
                UiEvent::Viewport {
                    event: AppEvent::Prose(event),
                    ..
                } => Some(event),
                _ => None,
            })
            .collect()
    };
    let events = drain(&ui);
    let layouts = events
        .iter()
        .filter(|event| matches!(event, ProseEvent::LayoutShaped { .. }))
        .count();
    // One on opening, one for the edit.
    assert_eq!(layouts, 2);
    let mut view = ambre_prose::ui::state::ProseUiState::default();
    for event in &events {
        view.apply_event(event);
    }
    assert_eq!(
        view.layout_version,
        ambre_core::Seq::nth(2),
        "the later layout is the one in force"
    );
    assert_eq!(view.shaped.layout.page_count.get(), 1);
    assert!(
        !view.shaped.blocks.is_empty(),
        "the runs arrive shaped with the layout"
    );

    state.handle_logic_command(prose(ambre_prose::message::ProseCommand::UpdateCursor {
        pos: ambre_prose::message::CursorPosition {
            block_id: block,
            offset: Pos::<DocChar>::new(1),
            anchor: None,
        },
        told: ambre_prose::message::CaretAudience::Peers,
    }));
    assert!(
        !drain(&ui)
            .iter()
            .any(|event| matches!(event, ProseEvent::LayoutShaped { .. })),
        "a caret move lays nothing out"
    );
}

/// The other half of `PROSE-062`: the presence sample leaves as an
/// ephemeral, and a caret produces no CRDT delta.
#[test]
fn a_prose_caret_leaves_as_an_ephemeral_and_not_as_a_delta() {
    let (mut state, _ui, sync) = harness();
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Prose);
    let block = match &state.docs.get(&document_id).expect("a live document").state {
        DocState::Prose(prose) => prose.root_blocks()[0],
        other => panic!("the registry opened {other:?}"),
    };
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Prose(ambre_prose::message::ProseCommand::UpdateCursor {
            pos: ambre_prose::message::CursorPosition {
                block_id: block,
                offset: Pos::<DocChar>::ZERO,
                anchor: None,
            },
            told: ambre_prose::message::CaretAudience::Peers,
        }),
    });
    let sent: Vec<SyncCommand> = std::iter::from_fn(|| sync.try_recv().ok()).collect();
    assert!(
        sent.iter()
            .any(|cmd| matches!(cmd, SyncCommand::SendEphemeral { document_id: id, .. } if *id == document_id)),
        "the presence sample reached the Sync worker"
    );
    assert!(
        !sent
            .iter()
            .any(|cmd| matches!(cmd, SyncCommand::SendUpdate { .. })),
        "a caret is never written to the document"
    );
}

/// `DOCFILE-007`, and the reason this command is served by the dispatcher:
/// the container's header carries the document's identity, which only the
/// registry knows. An engine-side implementation could not write this byte
/// range at all.
#[test]
fn a_saved_file_carries_the_document_id_the_registry_keyed_it_under() {
    for doc_type in [DocType::Trame, DocType::Toile, DocType::Prose] {
        let document_id = Id::<Document>::mint();
        let bytes = exported_file(doc_type, document_id);
        let header =
            ambre_client_core::docfile::read_ambre_plaintext(&ambre_core::Payload::<
                ambre_core::PlaintextContainer,
            >::new(bytes.to_vec()))
            .expect("the command wrote a valid container");
        assert_eq!(header.doc_type, doc_type, "the header names the wrong app");
        assert_eq!(
            header.document_id, document_id,
            "the file would open as a different document than the one saved"
        );
    }
}

/// `DOCFILE-001` over the whole gesture: what the user saves is what opens,
/// down the path the launcher actually takes. The file's payload is fed
/// through `RestoreLocalSnapshot`, the same leg the open gesture reaches by
/// way of the local snapshot store. This covers the hand-off the picker
/// cannot test in a browser-free tier.
///
/// The document is edited before saving. A round trip that silently
/// returned an empty document fails here rather than passing on two
/// identical fresh states.
#[test]
fn a_saved_file_opens_back_as_the_document_that_was_saved() {
    let document_id = Id::<Document>::mint();
    let (mut state, _ui, _sync) = harness();
    state.open_with_identity(document_id, DocType::Trame);
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Trame(gestures::write(
            Pos::<Row>::new(3),
            Pos::<Col>::new(1),
            "kept",
        )),
    });
    let saved = exported_file_from(&state, document_id);
    let header = ambre_client_core::docfile::read_ambre_plaintext(&ambre_core::Payload::<
        ambre_core::PlaintextContainer,
    >::new(saved.to_vec()))
    .expect("valid container");

    // A second session, as a page load after the open gesture. Nothing is
    // live, and the file's payload arrives the way the store hands it over.
    let (mut reopened, ui, _sync) = harness();
    reopened.handle_logic_command(LogicCommand::RestoreLocalSnapshot {
        document_id: header.document_id,
        doc_type: header.doc_type,
        snapshot: Some(header.payload),
        deltas: Vec::new(),
        sessions: Vec::new(),
        read: ambre_bus::CopyRead::AtBoot,
    });
    reopened.grant_identity(document_id);
    reopened.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Trame(TrameCommand::ScrollViewport {
            row_start: Pos::<Row>::new(0),
            col_start: Pos::<Col>::new(0),
            row_end: Pos::<Row>::new(16),
            col_end: Pos::<Col>::new(8),
            version: ambre_core::Seq::nth(1),
        }),
    });
    let kept = std::iter::from_fn(|| ui.try_recv().ok()).any(|evt| match evt {
        UiEvent::Viewport {
            event: AppEvent::Trame(ambre_trame::message::TrameEvent::ViewportData { cells, .. }),
            ..
        } => cells.iter().any(|c| {
            c.row == Pos::<Row>::new(3) && c.col == Pos::<Col>::new(1) && c.text == "kept"
        }),
        _ => false,
    });
    assert!(kept, "the saved file reopened without the edit it carried");
}

// -- The sealed file (`DOCFILE-014`) ---------------------------------------

/// Open a document and ask for a sealed `.ambre`, returning the state, the
/// UI queue, and the service request the seal produced.
fn sealing(doc_type: DocType) -> (LogicState, Receiver<UiEvent>, Seq<Request>, Vec<u8>) {
    let document_id = Id::<Document>::mint();
    let (mut state, ui, sync_rx) = harness();
    state.open_with_identity(document_id, doc_type);
    let passphrase =
        ambre_core::Confidential::<ambre_core::Passphrase>::new("a passphrase".to_owned());
    let command = match doc_type {
        DocType::Trame => AppCommand::Trame(TrameCommand::export(
            ambre_trame::message::TrameExport::AmbreSealed { passphrase },
        )),
        DocType::Toile => AppCommand::Toile(ToileCommand::export(
            ambre_toile::message::ToileExport::AmbreSealed { passphrase },
        )),
        other => panic!("no engine for {other:?}"),
    };
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command,
    });
    let (id, plaintext) = std::iter::from_fn(|| sync_rx.try_recv().ok())
        .find_map(|cmd| match cmd {
            SyncCommand::Rest {
                id,
                cmd: RestCommand::SealDocFile { plaintext, .. },
            } => Some((id, plaintext.into_plaintext())),
            _ => None,
        })
        .expect("the sealed export asked Sync to seal");
    (state, ui, id, plaintext)
}

/// The file bytes of the one export event on `ui`, if there is one.
fn export_bytes(ui: &Receiver<UiEvent>) -> Option<Vec<u8>> {
    std::iter::from_fn(|| ui.try_recv().ok()).find_map(|evt| match evt {
        UiEvent::Viewport { event, .. } => event
            .exported_file()
            .map(|file| file.data.as_bytes().to_vec()),
        _ => None,
    })
}

/// `ARCH-004`: the sealed export sends a plaintext container to the Sync
/// worker and hands the UI nothing until the answer lands. No file reaches
/// a surface unsealed, and this thread derives no key.
#[test]
fn a_sealed_export_hands_the_plaintext_to_sync_and_nothing_to_the_ui() {
    for doc_type in [DocType::Trame, DocType::Toile] {
        let (_state, ui, _id, plaintext) = sealing(doc_type);
        let header = ambre_client_core::docfile::read_ambre_plaintext(&ambre_core::Payload::<
            ambre_core::PlaintextContainer,
        >::new(
            plaintext.to_vec()
        ))
        .expect("Sync was handed a valid plaintext container");
        assert_eq!(header.doc_type, doc_type);
        assert_eq!(
            export_bytes(&ui),
            None,
            "{doc_type:?}: a file reached the surface before it was sealed",
        );
    }
}

/// The sealed bytes come back as the application's ordinary export event,
/// so the surface downloads them exactly as it downloads a plaintext file.
#[test]
fn the_sealed_bytes_come_back_as_the_application_s_own_export_event() {
    for doc_type in [DocType::Trame, DocType::Toile] {
        let (mut state, ui, id, _plaintext) = sealing(doc_type);
        state.handle_logic_event(LogicEvent::Rest {
            id: Some(id),
            evt: RestEvent::DocFileSealed {
                data: ambre_core::Payload::<ambre_core::SealedContainer>::new(
                    b"sealed bytes".to_vec(),
                ),
            },
        });
        assert_eq!(export_bytes(&ui).as_deref(), Some(&b"sealed bytes"[..]));
    }
}

/// A seal that failed leaves no file: the application says so through its
/// own failure event rather than downloading something half-made.
#[test]
fn a_failed_seal_answers_a_failure_and_no_file() {
    for doc_type in [DocType::Trame, DocType::Toile] {
        let (mut state, ui, id, _plaintext) = sealing(doc_type);
        state.handle_logic_event(LogicEvent::Rest {
            id: Some(id),
            evt: RestEvent::DocFileSealFailed,
        });
        let events: Vec<UiEvent> = std::iter::from_fn(|| ui.try_recv().ok()).collect();
        assert!(
            events.iter().any(|e| matches!(
                e,
                UiEvent::Viewport { event, .. } if event.interop_failure().is_some()
            )),
            "{doc_type:?}: the failure did not reach the surface",
        );
        assert!(
            !events.iter().any(|e| matches!(
                e,
                UiEvent::Viewport { event, .. } if event.exported_file().is_some()
            )),
            "{doc_type:?}: a failed seal produced a file",
        );
    }
}

/// `DOCFILE-022`: a seal the Sync worker refused for a weak passphrase
/// reaches the UI as that refusal, so the prompt asks again. The
/// application raises no failure and no file, and the seal waits no more.
#[test]
fn a_weak_seal_passphrase_reaches_the_prompt_and_no_file() {
    for doc_type in [DocType::Trame, DocType::Toile] {
        let (mut state, ui, id, _plaintext) = sealing(doc_type);
        let weakness = ambre_core::PassphraseWeakness::TooShort;
        state.handle_logic_event(LogicEvent::Rest {
            id: Some(id),
            evt: RestEvent::DocFileSealRefused { weakness },
        });
        let events: Vec<UiEvent> = std::iter::from_fn(|| ui.try_recv().ok()).collect();
        assert!(
            events.iter().any(|e| matches!(
                e,
                UiEvent::Rest {
                    evt: RestEvent::DocFileSealRefused { weakness: named },
                    ..
                } if *named == weakness
            )),
            "{doc_type:?}: the refusal did not reach the UI",
        );
        assert!(
            !events.iter().any(|e| matches!(
                e,
                UiEvent::Viewport { event, .. }
                    if event.interop_failure().is_some() || event.exported_file().is_some()
            )),
            "{doc_type:?}: a refused seal raised a failure or a file",
        );
        assert!(
            state.pending_seals.is_empty(),
            "{doc_type:?}: the seal still waits"
        );
    }
}

/// The passphrase never reaches the engine: the dispatcher intercepts the
/// command by value and moves the secret straight to Sync. A document
/// closed mid-seal has nothing left to answer.
#[test]
fn a_document_closed_mid_seal_drops_the_answer() {
    let (mut state, ui, id, _plaintext) = sealing(DocType::Trame);
    let document_id = *state.docs.keys().next().expect("a live document");
    state.handle_logic_command(LogicCommand::CloseDocument { document_id });
    state.handle_logic_event(LogicEvent::Rest {
        id: Some(id),
        evt: RestEvent::DocFileSealed {
            data: ambre_core::Payload::<ambre_core::SealedContainer>::new(b"sealed bytes".to_vec()),
        },
    });
    assert_eq!(
        export_bytes(&ui),
        None,
        "a seal answered into a closed document",
    );
}

/// Wrap a `RestCommand` in a `LogicCommand::Rest` with a fresh id.
fn rest(cmd: RestCommand) -> LogicCommand {
    LogicCommand::Rest {
        id: ambre_bus::next_request(),
        cmd,
    }
}

fn scroll(version: u64) -> AppCommand {
    AppCommand::Trame(TrameCommand::ScrollViewport {
        version: ambre_core::Seq::nth(version),
        row_start: Pos::<Row>::new(0),
        row_end: Pos::<Row>::new(4),
        col_start: Pos::<Col>::new(0),
        col_end: Pos::<Col>::new(4),
    })
}

#[test]
fn rest_command_forwards_to_sync_with_id() {
    let (mut state, _ui, sync_rx) = harness();
    let id = ambre_bus::next_request();
    state.handle_logic_command(LogicCommand::Rest {
        id,
        cmd: RestCommand::ListDocuments,
    });
    match sync_rx.try_recv() {
        // The envelope forwards verbatim, echoing the same id.
        Ok(SyncCommand::Rest {
            id: got,
            cmd: RestCommand::ListDocuments,
        }) => {
            assert_eq!(got, id);
        }
        other => panic!("unexpected SyncCommand: {other:?}"),
    }
}

#[test]
fn create_document_preserves_fields() {
    let (mut state, _ui, sync_rx) = harness();
    state.handle_logic_command(rest(RestCommand::CreateDocument {
        doc_type: DocType::Trame,
        name: ambre_core::Validated::<ambre_core::Name>::parse("Budget").unwrap(),
        draft: ambre_core::Draft::Whole,
    }));
    match sync_rx.try_recv() {
        Ok(SyncCommand::Rest {
            cmd:
                RestCommand::CreateDocument {
                    doc_type,
                    name,
                    draft: ambre_core::Draft::Whole,
                },
            ..
        }) => {
            assert_eq!(doc_type, DocType::Trame);
            assert_eq!(name.as_str(), "Budget");
        }
        other => panic!("unexpected SyncCommand: {other:?}"),
    }
}

/// Holds `SYNC-236` on the Logic side: the pin of a Murmure link reaches
/// the Sync worker before the opens the Murmure page asks after it.
#[test]
fn a_murmure_inviter_reaches_sync_before_the_spaces_it_roots() {
    let (mut state, _ui, sync_rx) = harness();
    let pin = ambre_core::FixedBytes::<ambre_core::InviterPin>::from_array([8; 32]);
    let space_id = Id::<ambre_core::id::Space>::mint();
    state.handle_logic_command(LogicCommand::PinMurmureInviter { inviter: pin });
    state.handle_logic_command(LogicCommand::OpenSpace { space_id });
    let sent: Vec<SyncCommand> = std::iter::from_fn(|| sync_rx.try_recv().ok()).collect();
    let pinned = sent.iter().position(
        |cmd| matches!(cmd, SyncCommand::PinMurmureInviter { inviter } if *inviter == pin),
    );
    let opened = sent.iter().position(|cmd| {
        matches!(cmd, SyncCommand::OpenDocument { document_id, .. } if *document_id == space_id.document_id())
    });
    assert!(
        pinned.is_some_and(|p| opened.is_some_and(|o| p < o)),
        "{sent:?}"
    );
}

/// Holds `SYNC-238` on the Logic side: a pin an open proved goes to the
/// local store as a row of its document.
#[test]
fn a_proven_inviter_goes_to_the_local_store() {
    let (to_ui, _ui) = test_link();
    let (to_sync, _sync) = test_link();
    let (to_persist, persist_rx) = test_link();
    let mut state = LogicState::new(to_ui, to_sync, to_persist);
    let document_id = Id::<Document>::mint();
    let pin = ambre_core::FixedBytes::<ambre_core::InviterPin>::from_array([7; 32]);
    state.handle_logic_event(LogicEvent::InviterProven {
        document_id,
        rooted: ambre_bus::ProofReach::Followed,
        inviter: pin,
    });
    assert_eq!(
        persist_rx.try_iter().collect::<Vec<_>>(),
        [(document_id, PersistWrite::KeepInviter(pin))]
    );
}

/// Holds `SYNC-290` on the Logic side. A kept log goes to the local store
/// as a row of its document. One the store hands back reaches the Sync
/// worker unchanged.
#[test]
fn a_kept_log_goes_to_the_store_and_back_to_sync() {
    let (to_ui, _ui) = test_link();
    let (to_sync, sync_rx) = test_link();
    let (to_persist, persist_rx) = test_link();
    let mut state = LogicState::new(to_ui, to_sync, to_persist);
    let document_id = Id::<Document>::mint();
    let kept = ambre_bus::KeptLog {
        anchor: ambre_core::FixedBytes::from_array([1; 32]),
        head: ambre_bus::LogHead {
            position: ambre_core::Seq::new(4),
            previous: Some(ambre_core::FixedBytes::from_array([2; 32])),
        },
        key: ambre_core::FixedBytes::from_array([3; 16]),
        links: Vec::new(),
        writers: Vec::new(),
    };
    state.handle_logic_event(LogicEvent::LogKept {
        document_id,
        kept: kept.clone(),
    });
    assert_eq!(
        persist_rx.try_iter().collect::<Vec<_>>(),
        [(document_id, PersistWrite::KeepLog(kept.clone()))]
    );
    state.handle_logic_command(LogicCommand::KeepLog {
        document_id,
        kept: kept.clone(),
    });
    let sent: Vec<SyncCommand> = std::iter::from_fn(|| sync_rx.try_recv().ok()).collect();
    assert!(
        sent.iter().any(|cmd| matches!(
            cmd,
            SyncCommand::KeepLog { document_id: d, kept: k } if *d == document_id && *k == kept
        )),
        "{sent:?}"
    );
}

/// Holds `SYNC-300` on the Logic side. A document read again loses its
/// state and its local copy, then closes and opens again in Sync. The
/// relay replays it under the cap. One this thread does not hold
/// reads nothing.
#[test]
fn a_document_read_again_drops_its_copy_and_opens_anew() {
    let (to_ui, _ui) = test_link();
    let (to_sync, sync_rx) = test_link();
    let (to_persist, persist_rx) = test_link();
    let mut state = LogicState::new(to_ui, to_sync, to_persist);
    let document_id = Id::<Document>::mint();
    state.handle_logic_command(LogicCommand::OpenDocument {
        document_id,
        doc_type: DocType::Prose,
    });
    let _ = std::iter::from_fn(|| sync_rx.try_recv().ok()).count();
    let _ = persist_rx.try_iter().count();

    state.handle_logic_event(LogicEvent::DocumentReread { document_id });
    let written: Vec<_> = persist_rx.try_iter().collect();
    assert!(
        written.contains(&(document_id, PersistWrite::Erase)),
        "{written:?}"
    );
    let sent: Vec<SyncCommand> = std::iter::from_fn(|| sync_rx.try_recv().ok()).collect();
    let closed = sent.iter().position(
        |cmd| matches!(cmd, SyncCommand::CloseDocument { document_id: d } if *d == document_id),
    );
    let opened = sent.iter().position(
        |cmd| matches!(cmd, SyncCommand::OpenDocument { document_id: d, .. } if *d == document_id),
    );
    assert!(
        closed.is_some_and(|c| opened.is_some_and(|o| c < o)),
        "{sent:?}"
    );

    let stranger = Id::<Document>::mint();
    state.handle_logic_event(LogicEvent::DocumentReread {
        document_id: stranger,
    });
    assert!(persist_rx.try_iter().next().is_none());
    assert!(sync_rx.try_recv().is_err());
}

/// Holds `SYNC-209` on the Logic side: a pin reaches the Sync worker
/// before the open sent after it, unchanged.
#[test]
fn a_pinned_inviter_reaches_sync_before_its_open() {
    let (mut state, _ui, sync_rx) = harness();
    let document_id = Id::<Document>::mint();
    let pin = ambre_core::FixedBytes::<ambre_core::InviterPin>::from_array([7; 32]);
    state.handle_logic_command(LogicCommand::PinInviter {
        document_id,
        inviter: pin,
    });
    state.handle_logic_command(LogicCommand::OpenDocument {
        document_id,
        doc_type: DocType::Prose,
    });
    let sent: Vec<SyncCommand> = std::iter::from_fn(|| sync_rx.try_recv().ok()).collect();
    let pinned = sent.iter().position(|cmd| {
        matches!(cmd, SyncCommand::PinInviter { document_id: d, inviter } if *d == document_id && *inviter == pin)
    });
    let opened = sent
        .iter()
        .position(|cmd| matches!(cmd, SyncCommand::OpenDocument { .. }));
    assert!(
        pinned.is_some_and(|p| opened.is_some_and(|o| p < o)),
        "{sent:?}"
    );
}

#[test]
fn close_document_drops_state_and_forwards() {
    let (mut state, _ui, sync_rx) = harness();
    let doc_id = Id::<Document>::mint();
    state.docs.insert(
        doc_id,
        LiveDoc::new(DocState::Trame(Box::new(TrameState::new()))),
    );
    state.handle_logic_command(LogicCommand::CloseDocument {
        document_id: doc_id,
    });
    assert!(!state.docs.contains_key(&doc_id));
    assert!(matches!(
        sync_rx.try_recv(),
        Ok(SyncCommand::CloseDocument { .. })
    ));
}

/// The history lives in the document's state, so closing drops it with the
/// rest in each application (`UNDO-004`).
#[test]
fn closing_a_document_of_each_kind_drops_its_state() {
    for doc_type in [DocType::Trame, DocType::Toile, DocType::Prose] {
        let (mut state, _ui, sync_rx) = harness();
        let doc_id = Id::<Document>::mint();
        let doc = DocState::new(doc_type).expect("a state for each application");
        state.docs.insert(doc_id, LiveDoc::new(doc));
        state.handle_logic_command(LogicCommand::CloseDocument {
            document_id: doc_id,
        });
        assert!(!state.docs.contains_key(&doc_id), "{doc_type:?} kept");
        assert!(matches!(
            sync_rx.try_recv(),
            Ok(SyncCommand::CloseDocument { .. })
        ));
    }
}

#[test]
fn session_ready_seeds_user_id_into_open_and_future_toile_docs() {
    // #1: SessionReady seeds `my_user_id` into every already-open
    // document and into any opened afterwards.
    let (mut state, _ui, _sync) = harness();
    let already_open = Id::<Document>::mint();
    state.docs.insert(
        already_open,
        LiveDoc::new(DocState::Toile(Box::new(ToileState::new()))),
    );

    let me = Id::<User>::mint();
    state.handle_logic_event(LogicEvent::Rest {
        id: Some(ambre_bus::next_request()),
        evt: RestEvent::SessionReady {
            user_id: me,
            display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").unwrap(),
            email: "ada@example.com".into(),
        },
    });

    let toile_user_id = |state: &LogicState, id: &Id<Document>| match state.docs.get(id) {
        Some(LiveDoc {
            state: DocState::Toile(s),
            ..
        }) => s.user_id(),
        other => panic!("expected an open Toile doc, got {}", other.is_some()),
    };
    assert_eq!(toile_user_id(&state, &already_open), Some(me));

    // A document opened after authentication is seeded immediately.
    let opened_later = Id::<Document>::mint();
    state.handle_logic_command(LogicCommand::OpenDocument {
        document_id: opened_later,
        doc_type: DocType::Toile,
    });
    assert_eq!(toile_user_id(&state, &opened_later), Some(me));
}

#[test]
fn restore_local_snapshot_materialises_doc_when_open_lost_the_race() {
    // The boot-time local restore can arrive before the route poll's
    // OpenDocument. The handler must materialise the live document itself so
    // the snapshot is applied instead of dropped.
    let (mut state, _ui, _sync) = harness();
    let doc_id = Id::<Document>::mint();
    // An empty Trame snapshot is a valid Loro export; import must not panic
    // and the doc must exist afterwards.
    let snapshot = TrameState::new().export_snapshot();
    assert!(!state.docs.contains_key(&doc_id));
    state.handle_logic_command(LogicCommand::RestoreLocalSnapshot {
        document_id: doc_id,
        doc_type: DocType::Trame,
        snapshot: Some(snapshot),
        deltas: Vec::new(),
        sessions: Vec::new(),
        read: ambre_bus::CopyRead::AtBoot,
    });
    assert!(state.docs.contains_key(&doc_id));
}

#[test]
fn rest_event_forwards_to_ui_with_id() {
    let (mut state, ui_rx, _sync) = harness();
    let id = ambre_bus::next_request();
    state.handle_logic_event(LogicEvent::Rest {
        id: Some(id),
        evt: RestEvent::DocumentList {
            documents: vec![],
            limits: ambre_bus::InstanceLimits::default(),
        },
    });
    match ui_rx.try_recv() {
        Ok(UiEvent::Rest {
            id: got,
            evt: RestEvent::DocumentList { .. },
        }) => {
            assert_eq!(got, Some(id));
        }
        other => panic!("unexpected UiEvent: {other:?}"),
    }
}

#[test]
fn app_command_on_live_doc_yields_viewport() {
    let (mut state, ui_rx, _sync) = harness();
    let doc_id = Id::<Document>::mint();
    state.docs.insert(
        doc_id,
        LiveDoc::new(DocState::Trame(Box::new(TrameState::new()))),
    );
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: scroll(1),
    });
    match ui_rx.try_recv() {
        Ok(UiEvent::Viewport {
            document_id,
            event: AppEvent::Trame(_),
        }) => {
            assert_eq!(document_id, doc_id);
        }
        other => panic!("expected Viewport, got {other:?}"),
    }
}

#[test]
fn app_command_on_unknown_doc_is_dropped() {
    let (mut state, ui_rx, _sync) = harness();
    let unknown = Id::<Document>::from_bytes([9; 16]);
    state.handle_logic_command(LogicCommand::App {
        document_id: unknown,
        command: scroll(1),
    });
    assert!(
        ui_rx.try_recv().is_err(),
        "no event should be emitted for an unknown doc"
    );
    assert!(state.docs.is_empty(), "the unknown doc was synthesised");
}

#[test]
fn open_document_materialises_state_before_any_payload() {
    let (mut state, ui_rx, sync_rx) = harness();
    let id = Id::<Document>::from_bytes([7; 16]);

    // No live state, and no app command can route yet.
    state.handle_logic_command(LogicCommand::App {
        document_id: id,
        command: scroll(1),
    });
    assert!(ui_rx.try_recv().is_err());

    // OpenDocument pre-seeds the live state (carrying its doc_type) and
    // forwards the control command to Sync.
    state.handle_logic_command(LogicCommand::OpenDocument {
        document_id: id,
        doc_type: DocType::Trame,
    });
    assert!(matches!(
        sync_rx.try_recv(),
        Ok(SyncCommand::OpenDocument { .. })
    ));

    // An app command now routes to the freshly-seeded document.
    state.handle_logic_command(LogicCommand::App {
        document_id: id,
        command: scroll(2),
    });
    assert!(matches!(ui_rx.try_recv(), Ok(UiEvent::Viewport { .. })));
}

/// A mutating Trame command (writes a cell, hence a CRDT delta).
fn set_cell(text: &str) -> AppCommand {
    AppCommand::Trame(gestures::write(
        Pos::<Row>::new(0),
        Pos::<Col>::new(0),
        text,
    ))
}

/// Seed a live document already carrying `role`, skipping the open handshake.
fn live_trame(state: &mut LogicState, role: Role) -> Id<Document> {
    let doc_id = Id::<Document>::mint();
    let mut doc = LiveDoc::new(DocState::Trame(Box::new(TrameState::new())));
    doc.role = role;
    state.docs.insert(doc_id, doc);
    state.grant_identity(doc_id);
    doc_id
}

/// The Trame state of an open document.
fn trame_of(state: &LogicState, id: Id<Document>) -> &TrameState {
    match state.docs.get(&id).map(|doc| &doc.state) {
        Some(DocState::Trame(trame)) => trame,
        other => panic!("expected an open Trame doc, got {other:?}"),
    }
}

fn reader(own: &str) -> ambre_client_core::ReaderLocale {
    ambre_client_core::ReaderLocale {
        own: ambre_client_core::DocumentLocale::parse(own).unwrap(),
        convention: ambre_client_core::NumberConvention::default(),
    }
}

/// A compaction starts the sweep of the lines an ended session hid. It
/// starts it on an editor's workbook, and never on a viewer's: a viewer
/// writes nothing.
#[test]
fn only_an_editor_sweeps_the_lines_an_ended_session_hid() {
    // Another session hid two rows, and no user of it is live here.
    let mut other = TrameState::with_peer(ambre_core::PeerId::new(7));
    for row in 0..4u32 {
        other.enter_text(
            ambre_core::index::Pos::new(row),
            ambre_core::index::Pos::new(0),
            row.to_string(),
        );
    }
    other.handle_command(TrameCommand::SetActiveCell {
        row: ambre_core::index::Pos::new(2),
        col: ambre_core::index::Pos::new(0),
        corner_row: ambre_core::index::Pos::new(1),
        corner_col: ambre_core::index::Pos::new(0),
        extra: Vec::new(),
        kind: ambre_trame::SelectionKind::Cells,
    });
    other.handle_command(TrameCommand::DeleteSelectedRows);
    let snapshot = other.export_snapshot();
    for (role, sweeps) in [(Role::Viewer, false), (Role::Editor, true)] {
        let (mut state, _ui, _sync) = harness();
        let doc_id = live_trame(&mut state, role);
        if let Some(DocState::Trame(trame)) = state.docs.get_mut(&doc_id).map(|d| &mut d.state) {
            trame
                .import_snapshot(&snapshot)
                .expect("a snapshot this build wrote");
        }
        state.handle_logic_event(LogicEvent::SnapshotNeeded {
            document_id: doc_id,
        });
        assert_eq!(state.has_pending_work(), sweeps, "{role:?}");
    }
}

/// `LOCALE-007`: a viewer's locale set is an edit, and it is dropped
/// before the engine.
#[test]
fn a_viewers_locale_set_is_dropped() {
    let (mut state, _ui, sync_rx) = harness();
    let doc_id = live_trame(&mut state, Role::Viewer);
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Trame(TrameCommand::SetDocumentLocale {
            locale: ambre_client_core::DocumentLocale::parse("fr").unwrap(),
        }),
    });
    assert!(sync_rx.try_recv().is_err(), "no delta leaves");
    assert_eq!(
        trame_of(&state, doc_id).document_locale(),
        ambre_client_core::DocumentLocale::NONE
    );
}

/// `LOCALE-006`: a locale set reaches Sync as one CRDT delta, which the
/// worker seals like every other, and as no field of its own.
#[test]
fn a_locale_set_leaves_as_one_delta_and_nothing_else() {
    let (mut state, _ui, sync_rx) = harness();
    let doc_id = live_trame(&mut state, Role::Editor);
    while sync_rx.try_recv().is_ok() {}
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Trame(TrameCommand::SetDocumentLocale {
            locale: ambre_client_core::DocumentLocale::parse("fr").unwrap(),
        }),
    });
    state.answer_pass();
    let sent: Vec<SyncCommand> = std::iter::from_fn(|| sync_rx.try_recv().ok()).collect();
    assert_eq!(sent.len(), 1, "one command reaches Sync");
    assert!(matches!(sent[0], SyncCommand::SendUpdate { .. }));
}

/// `LOCALE-019`: a document this reader creates takes their locale once,
/// as its first edit, and a document they open is not written.
#[test]
fn a_created_document_is_seeded_with_its_creators_locale() {
    let (mut state, _ui, _sync) = harness();
    state.handle_logic_command(LogicCommand::SetReaderLocale {
        reader: reader("fr-CA"),
    });
    let created = Id::<Document>::mint();
    state.handle_logic_event(LogicEvent::Rest {
        id: Some(ambre_bus::next_request()),
        evt: RestEvent::DocumentCreated {
            document_id: created,
            doc_type: DocType::Trame,
        },
    });
    let opened = Id::<Document>::mint();
    for document_id in [created, opened] {
        state.handle_logic_command(LogicCommand::OpenDocument {
            document_id,
            doc_type: DocType::Trame,
        });
        state.grant_identity(document_id);
    }
    assert_eq!(
        trame_of(&state, created).document_locale(),
        ambre_client_core::DocumentLocale::parse("fr-CA").unwrap()
    );
    assert_eq!(
        trame_of(&state, opened).document_locale(),
        ambre_client_core::DocumentLocale::NONE
    );
    // A second open of the created document seeds nothing again.
    assert!(state.locale_seeds.is_empty());
}

/// The body font of the open Prose document `id`.
fn body_font(state: &LogicState, id: Id<Document>) -> ambre_core::FontFamily {
    match state.docs.get(&id).map(|doc| &doc.state) {
        Some(DocState::Prose(prose)) => prose.defaults().font_family,
        other => panic!("expected an open Prose doc, got {other:?}"),
    }
}

/// A client that opens a Prose document it did not create writes no
/// defaults in it (the Prose page rendering spec). The document looks empty, as one whose author
/// wrote offline does, and it is ready for a writer.
#[test]
fn a_prose_document_this_client_did_not_create_takes_no_seed() {
    let (mut state, _ui, _sync) = harness();
    let opened = Id::<Document>::mint();
    state.handle_logic_command(LogicCommand::OpenDocument {
        document_id: opened,
        doc_type: DocType::Prose,
    });
    state.grant_identity(opened);
    state.handle_logic_event(LogicEvent::DocumentReady {
        document_id: opened,
        role: Role::Owner,
    });
    assert_eq!(
        body_font(&state, opened),
        ambre_prose::logic::document::DocDefaults::default().font_family
    );
}

/// A board the launcher creates takes the grid unit of the mockup. A board
/// this client did not create keeps the unit of the scaffold (the Toile
/// viewport spec).
#[test]
fn a_created_board_takes_the_grid_unit_and_an_opened_one_does_not() {
    let unit =
        |state: &LogicState, id: Id<Document>| match state.docs.get(&id).map(|doc| &doc.state) {
            Some(DocState::Toile(toile)) => toile.debug_viewport().grid_unit.get(),
            other => panic!("expected an open Toile doc, got {other:?}"),
        };
    // The created board leaves memory once its first state is stored
    // (the message bus spec): the unit is read from that state, reopened.
    let (mut state, _ui, sync, store) = harness_with_store();
    let created = create(&mut state, &sync, DocType::Toile);
    state.grant_identity(created);
    let mut snapshot = None;
    let mut deltas = Vec::new();
    for (document_id, write) in store.try_iter() {
        if document_id != created {
            continue;
        }
        match write {
            PersistWrite::Snapshot(bytes) => {
                snapshot = Some(bytes);
                deltas.clear();
            }
            PersistWrite::Delta(bytes) => deltas.push(bytes),
            _ => {}
        }
    }
    let (mut reopened, _ui, _sync) = harness();
    reopened.handle_logic_command(LogicCommand::RestoreLocalSnapshot {
        document_id: created,
        doc_type: DocType::Toile,
        snapshot,
        deltas,
        sessions: Vec::new(),
        read: ambre_bus::CopyRead::AtBoot,
    });
    reopened.grant_identity(created);
    assert_eq!(unit(&reopened, created), 20.0);
    let opened = Id::<Document>::mint();
    state.handle_logic_command(LogicCommand::OpenDocument {
        document_id: opened,
        doc_type: DocType::Toile,
    });
    state.grant_identity(opened);
    state.handle_logic_event(LogicEvent::DocumentReady {
        document_id: opened,
        role: Role::Owner,
    });
    assert_eq!(unit(&state, opened), 32.0);
}

/// What Logic hands the local store.
///
/// Written out at its uses, the type fails `clippy::type_complexity`.
type StoreRx = Receiver<(Id<Document>, PersistWrite)>;

/// The harness, with the writes Logic hands the local store.
fn harness_with_store() -> (
    LogicState,
    Receiver<UiEvent>,
    Receiver<SyncCommand>,
    StoreRx,
) {
    let (to_ui, ui_rx) = test_link();
    let (to_sync, sync_rx) = test_link();
    let (to_persist, persist_rx) = test_link();
    (
        LogicState::new(to_ui, to_sync, to_persist),
        ui_rx,
        sync_rx,
        persist_rx,
    )
}

/// Asks Logic for a document of `doc_type`, as the launcher does. Answers
/// the id it minted, read off the open it sends the Sync worker.
fn create(state: &mut LogicState, sync: &Receiver<SyncCommand>, doc_type: DocType) -> Id<Document> {
    state.handle_logic_command(LogicCommand::CreateDocument { doc_type });
    sync.try_iter()
        .find_map(|cmd| match cmd {
            SyncCommand::OpenDocument { document_id, .. } => Some(document_id),
            _ => None,
        })
        .expect("the create opens the document on the Sync worker")
}

/// The Prose document the launcher created holds the defaults of a new
/// document in its first stored state (the Prose page rendering spec).
/// The request for an answer follows that state (`BUS-047`).
#[test]
fn a_created_prose_document_holds_the_defaults_in_its_first_stored_state() {
    let (mut state, _ui, sync, store) = harness_with_store();
    let created = create(&mut state, &sync, DocType::Prose);
    state.grant_identity(created);
    let writes: Vec<PersistWrite> = store
        .try_iter()
        .filter(|(document_id, _)| *document_id == created)
        .map(|(_, write)| write)
        .collect();
    let ack = writes
        .iter()
        .position(|write| matches!(write, PersistWrite::Ack))
        .expect("the create asks the store for an answer");
    let copy = writes
        .iter()
        .position(|write| matches!(write, PersistWrite::Snapshot(_)))
        .expect("the first state goes to the store");
    assert!(copy < ack, "the answer follows the copy: {writes:?}");
    let mut snapshot = None;
    let mut deltas = Vec::new();
    for write in writes {
        match write {
            PersistWrite::Snapshot(bytes) => {
                snapshot = Some(bytes);
                deltas.clear();
            }
            PersistWrite::Delta(bytes) => deltas.push(bytes),
            _ => {}
        }
    }
    let (mut reopened, _ui, _sync) = harness();
    reopened.handle_logic_command(LogicCommand::RestoreLocalSnapshot {
        document_id: created,
        doc_type: DocType::Prose,
        snapshot,
        deltas,
        sessions: Vec::new(),
        read: ambre_bus::CopyRead::AtBoot,
    });
    reopened.grant_identity(created);
    assert_eq!(
        body_font(&reopened, created),
        ambre_core::FontFamily::Other("Noto Serif".to_owned())
    );
}

/// `LOCALE-019`: a document the launcher creates holds its creator's
/// locale in the first state the local store takes.
#[test]
fn a_document_the_launcher_creates_takes_its_creators_locale() {
    let (mut state, _ui, sync, store) = harness_with_store();
    state.handle_logic_command(LogicCommand::SetReaderLocale {
        reader: reader("fr-CA"),
    });
    let created = create(&mut state, &sync, DocType::Trame);
    state.grant_identity(created);
    let snapshot = store
        .try_iter()
        .find_map(|(document_id, write)| match write {
            PersistWrite::Snapshot(bytes) if document_id == created => Some(bytes),
            _ => None,
        });
    assert!(snapshot.is_some(), "the first state goes to the store");
    let (mut reopened, _ui, _sync) = harness();
    reopened.handle_logic_command(LogicCommand::RestoreLocalSnapshot {
        document_id: created,
        doc_type: DocType::Trame,
        snapshot,
        deltas: Vec::new(),
        sessions: Vec::new(),
        read: ambre_bus::CopyRead::AtBoot,
    });
    reopened.grant_identity(created);
    assert_eq!(
        trame_of(&reopened, created).document_locale(),
        ambre_client_core::DocumentLocale::parse("fr-CA").unwrap()
    );
}

/// The undo step a view was last told of for `id`: whether one stands.
fn last_undo(ui: &Receiver<UiEvent>, id: Id<Document>) -> Option<ambre_core::Availability> {
    use ambre_prose::message::ProseEvent;
    use ambre_toile::message::ToileEvent;
    use ambre_trame::message::TrameEvent;
    ui.try_iter()
        .filter_map(|event| match event {
            UiEvent::Viewport {
                document_id,
                event:
                    AppEvent::Trame(TrameEvent::UndoState { undo, .. })
                    | AppEvent::Toile(ToileEvent::UndoState { undo, .. })
                    | AppEvent::Prose(ProseEvent::UndoState { undo, .. }),
            } if document_id == id => Some(undo),
            _ => None,
        })
        .last()
}

/// `UNDO-032`: a new document has nothing to undo, though its first writes
/// are its creator's locale and its defaults.
#[test]
fn a_new_document_has_nothing_to_undo() {
    let mut told = Vec::new();
    for doc_type in [DocType::Trame, DocType::Toile, DocType::Prose] {
        let (mut state, ui, _sync) = harness();
        state.handle_logic_command(LogicCommand::SetReaderLocale {
            reader: reader("fr-CA"),
        });
        let created = Id::<Document>::mint();
        state.handle_logic_event(LogicEvent::Rest {
            id: Some(ambre_bus::next_request()),
            evt: RestEvent::DocumentCreated {
                document_id: created,
                doc_type,
            },
        });
        state.handle_logic_command(LogicCommand::OpenDocument {
            document_id: created,
            doc_type,
        });
        state.grant_identity(created);
        state.handle_logic_command(LogicCommand::ResendState {
            document_id: created,
        });
        told.push((doc_type, last_undo(&ui, created)));
    }
    let nothing = Some(ambre_core::Availability::Disabled);
    assert!(told.iter().all(|(_, undo)| *undo == nothing), "{told:?}");
}

/// The launcher opens a created document only once the local store holds
/// its first state. A lost write shows the failure and opens nothing
/// (`BUS-047`, `BUS-048`).
#[test]
fn the_launcher_opens_a_created_document_only_once_the_store_answers() {
    let (mut state, ui, sync, _store) = harness_with_store();
    let created = create(&mut state, &sync, DocType::Prose);
    let opens = |ui: &Receiver<UiEvent>| {
        ui.try_iter()
            .filter(|event| {
                matches!(
                    event,
                    UiEvent::Created { .. } | UiEvent::CreateFailed { .. }
                )
            })
            .collect::<Vec<_>>()
    };
    // An answer before the first state is written is no answer for it.
    state.handle_logic_command(LogicCommand::Stored {
        document_id: created,
        outcome: ambre_bus::StoreOutcome::Landed,
    });
    assert!(opens(&ui).is_empty(), "no state was stored yet");
    state.grant_identity(created);
    assert!(opens(&ui).is_empty(), "the launcher waits for the store");
    state.handle_logic_command(LogicCommand::Stored {
        document_id: created,
        outcome: ambre_bus::StoreOutcome::Landed,
    });
    assert!(matches!(
        opens(&ui)[..],
        [UiEvent::Created { document_id, doc_type: DocType::Prose }] if document_id == created
    ));

    let lost = create(&mut state, &sync, DocType::Prose);
    state.grant_identity(lost);
    state.handle_logic_command(LogicCommand::Stored {
        document_id: lost,
        outcome: ambre_bus::StoreOutcome::Lost,
    });
    assert!(matches!(
        opens(&ui)[..],
        [UiEvent::CreateFailed {
            doc_type: DocType::Prose
        }]
    ));
}

/// `DOCFILE-024`: the launcher hands over a Prose file that landed. Its
/// review is claimed under the session identity and stored before the page
/// opens. Nothing leaves for the relay, and no session is kept as owing a
/// send.
#[test]
fn a_landed_prose_file_is_stored_with_its_review_claimed_before_it_opens() {
    let mut writer = ambre_prose::ProseState::with_peer(ambre_core::PeerId::new(1)).unwrap();
    writer.set_user_id(Id::<User>::from_bytes([1; 16]));
    let block_id = writer.root_blocks()[0];
    writer.handle_command(ambre_prose::ProseCommand::InsertText {
        block_id,
        pos: Pos::ZERO,
        text: "Hello".to_owned(),
    });
    writer.handle_command(ambre_prose::ProseCommand::AddComment {
        block_id,
        range: ambre_core::index::Span::new(Pos::ZERO, Pos::new(5)),
        text: "Net or gross?".to_owned(),
        now: ambre_core::Instant::<ambre_core::Authored>::new(10),
    });

    let (mut state, ui, sync, store) = harness_with_store();
    let opener = Id::<User>::from_bytes([2; 16]);
    state.set_user(opener);
    let landed = Id::<Document>::mint();
    state.handle_logic_command(LogicCommand::LandFile {
        document_id: landed,
        doc_type: DocType::Prose,
        payload: writer.export_snapshot(),
    });
    let peer = state.grant_identity(landed);
    let writes: Vec<PersistWrite> = store.try_iter().map(|(_, write)| write).collect();
    assert!(
        !writes
            .iter()
            .any(|write| matches!(write, PersistWrite::Session { .. })),
        "the session owes the relay nothing"
    );
    let stored = writes
        .into_iter()
        .find_map(|write| match write {
            PersistWrite::Snapshot(bytes) => Some(bytes),
            _ => None,
        })
        .expect("the claimed state goes to the store");
    assert!(
        !sync
            .try_iter()
            .any(|cmd| matches!(cmd, SyncCommand::SendUpdate { .. })),
        "opening a file sends nothing"
    );
    let mut reader = ambre_prose::ProseState::with_peer(ambre_core::PeerId::new(9)).unwrap();
    reader.import_snapshot(&stored).unwrap();
    reader.admit_signer(peer, Some(opener), FixedBytes::from_array([0; 16]));
    let threads = reader.comments();
    assert_eq!(threads[0].replies.len(), 1);
    assert_eq!(threads[0].replies[0].user_id, opener);

    let opened = |ui: &Receiver<UiEvent>| {
        ui.try_iter().any(
            |event| matches!(event, UiEvent::Created { document_id, .. } if document_id == landed),
        )
    };
    assert!(!opened(&ui), "the page waits for the store");
    state.handle_logic_command(LogicCommand::Stored {
        document_id: landed,
        outcome: ambre_bus::StoreOutcome::Landed,
    });
    assert!(opened(&ui));
}

/// `DOCFILE-024`: a file with no review to claim, and one this build cannot
/// read, open on the payload the store holds. Nothing is written over it.
#[test]
fn a_landed_file_with_nothing_to_claim_opens_as_the_store_holds_it() {
    for (doc_type, payload) in [
        (DocType::Toile, vec![1, 2, 3]),
        (DocType::Trame, vec![1, 2, 3]),
        (DocType::Prose, vec![1, 2, 3]),
    ] {
        let (mut state, ui, _sync, store) = harness_with_store();
        let landed = Id::<Document>::mint();
        state.handle_logic_command(LogicCommand::LandFile {
            document_id: landed,
            doc_type,
            payload: payload.into(),
        });
        if doc_type == DocType::Prose {
            state.grant_identity(landed);
        }
        assert!(
            ui.try_iter().any(
                |event| matches!(event, UiEvent::Created { document_id, .. } if document_id == landed)
            ),
            "{doc_type:?} did not open"
        );
        assert!(
            !store
                .try_iter()
                .any(|(_, write)| matches!(write, PersistWrite::Snapshot(_))),
            "{doc_type:?} was written over"
        );
    }
}

/// `LOCALE-017`: the reader's half reaches every open document and one
/// opened later, and no delta leaves for it.
#[test]
fn the_readers_locale_reaches_each_document_and_writes_nothing() {
    let (mut state, _ui, sync_rx) = harness();
    let before = live_trame(&mut state, Role::Editor);
    while sync_rx.try_recv().is_ok() {}
    state.handle_logic_command(LogicCommand::SetReaderLocale {
        reader: reader("de"),
    });
    assert!(sync_rx.try_recv().is_err(), "nothing is sent to Sync");
    let after = Id::<Document>::mint();
    state.handle_logic_command(LogicCommand::OpenDocument {
        document_id: after,
        doc_type: DocType::Trame,
    });
    for id in [before, after] {
        assert_eq!(*trame_of(&state, id).reader_locale(), reader("de"));
    }
}

#[test]
fn viewer_edit_is_dropped_and_emits_no_update() {
    use ambre_trame::message::TrameEvent;
    let (mut state, ui_rx, sync_rx) = harness();
    let doc_id = live_trame(&mut state, Role::Viewer);

    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: set_cell("nope"),
    });

    // The engine is never reached: above all, no CRDT delta is on its way to
    // the server (architecture). The view hears the cells as they are, so it
    // takes the text back (`BUS-051`).
    let shown = ui_rx.try_iter().any(|event| {
        matches!(
            event,
            UiEvent::Viewport {
                event: AppEvent::Trame(TrameEvent::SheetList { .. }),
                ..
            }
        )
    });
    assert!(shown, "the view keeps what it drew");
    assert!(
        sync_rx.try_recv().is_err(),
        "viewer edit produced an outbound update"
    );
}

/// `BUS-051`: the view hears of a role that changed while it shows the
/// document, before any command it sends next.
#[test]
fn a_role_changed_during_the_session_reaches_the_view() {
    let (mut state, ui_rx, _sync) = harness();
    let doc_id = live_trame(&mut state, Role::Editor);
    ui_rx.try_iter().for_each(drop);
    for role in [Role::Viewer, Role::Editor] {
        state.handle_logic_event(LogicEvent::DocumentRole {
            document_id: doc_id,
            role,
        });
        assert!(ui_rx.try_iter().any(|event| matches!(
            event,
            UiEvent::DocumentRole { document_id, role: told }
                if document_id == doc_id && told == role
        )));
    }
}

/// An owner of the document writes in a range another user
/// protected, from the moment Sync resolves the role. An editor does not. The
/// members the relay lists reach the panel.
#[test]
fn a_protection_reads_the_role_and_the_members() {
    use ambre_trame::message::{ProtectionTerms, ProtectionWrite};
    use ambre_trame::{CellPos, CellRect, TrameCommand, TrameEvent};
    let ana = Id::<User>::from_bytes([9; 16]);
    for (role, writes) in [(Role::Owner, true), (Role::Editor, false)] {
        let (mut state, ui_rx, _sync) = harness();
        let mut author = TrameState::with_peer(ambre_core::PeerId::new(9));
        author.set_user_id(ana);
        author.handle_command(TrameCommand::Protection(ProtectionWrite::Add {
            sheet_id: Id::from_text("s0".to_owned()),
            range: CellRect::cell(CellPos::ORIGIN),
            terms: ProtectionTerms {
                allowed: Vec::new(),
                description: String::new(),
            },
        }));
        let mut trame = TrameState::new();
        trame.set_user_id(Id::mint());
        trame
            .import_snapshot(&author.export_snapshot())
            .expect("the workbook reads");
        let document_id = Id::<Document>::mint();
        let doc = LiveDoc::new(DocState::Trame(Box::new(trame)));
        state.docs.insert(document_id, doc);
        state.grant_identity(document_id);
        state.handle_logic_event(LogicEvent::DocumentReady { document_id, role });
        state.handle_logic_event(LogicEvent::MembersChanged {
            document_id,
            members: vec![ambre_bus::MemberInfo {
                user_id: ana,
                display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Ana")
                    .expect("a name"),
                email: "ana@example.org".into(),
                role: Role::Editor,
                standing: ambre_bus::MemberStanding::Verified,
                consent: ambre_bus::Consent::Accepted,
                avatar: None,
            }],
        });
        assert!(ui_rx.try_iter().any(|event| matches!(
            event,
            UiEvent::Viewport {
                event: AppEvent::Trame(TrameEvent::DataRules { protections, .. }),
                ..
            } if protections.members.iter().any(|m| m.user_id == ana)
        )));
        state.handle_logic_command(LogicCommand::App {
            document_id,
            command: AppCommand::Trame(ambre_trame::logic::gestures::write(
                CellPos::ORIGIN.row,
                CellPos::ORIGIN.col,
                "x",
            )),
        });
        let refused = ui_rx.try_iter().any(|event| {
            matches!(
                event,
                UiEvent::Viewport {
                    event: AppEvent::Trame(TrameEvent::ProtectionDenied { .. }),
                    ..
                }
            )
        });
        assert_eq!(refused, !writes, "{role:?}");
    }
}

/// A viewer sets no alignment of a picture and removes none. Each command is
/// dropped before the engine, and an editor's goes out.
#[test]
fn a_viewer_neither_aligns_nor_removes_a_picture() {
    use ambre_prose::message::{ImageAlign, ProseCommand};
    for (role, writes, removes) in [
        (Role::Viewer, false, false),
        (Role::Editor, true, false),
        (Role::Viewer, false, true),
        (Role::Editor, true, true),
    ] {
        let (mut state, _ui, sync) = harness();
        let mut prose =
            ambre_prose::ProseState::with_peer(ambre_core::PeerId::new(7)).expect("a document");
        let block = prose.root_blocks()[0];
        prose.insert_picture(
            None,
            Some(block),
            &ambre_core::Validated::<ambre_core::ContentHash>::parse("c".repeat(64))
                .expect("a hash"),
            &ambre_core::Validated::default(),
            ambre_core::Size::new(ambre_core::Px::new(4.0), ambre_core::Px::new(4.0)),
        );
        let block_id = prose.root_blocks()[1];
        let document_id = Id::<Document>::mint();
        let mut doc = LiveDoc::new(DocState::Prose(Box::new(prose)));
        doc.role = role;
        state.docs.insert(document_id, doc);
        state.grant_identity(document_id);
        let command = if removes {
            ProseCommand::DeleteBlock { block_id }
        } else {
            ProseCommand::SetImageAlign {
                block_id,
                align: ImageAlign::Right,
            }
        };
        state.handle_logic_command(LogicCommand::App {
            document_id,
            command: AppCommand::Prose(command),
        });
        state.answer_pass();
        let sent = sync
            .try_iter()
            .any(|command| matches!(command, SyncCommand::SendUpdate { .. }));
        assert_eq!(sent, writes, "{role:?}, removes {removes}");
    }
}

/// The box a viewer presses sends the command of an editor,
/// which is dropped before the engine.
#[test]
fn a_viewer_ticks_no_box() {
    use ambre_prose::message::{BlockInit, ListStyle, ProseCommand, TodoMark};
    for (role, writes) in [(Role::Viewer, false), (Role::Editor, true)] {
        let (mut state, _ui, sync) = harness();
        let mut prose =
            ambre_prose::ProseState::with_peer(ambre_core::PeerId::new(7)).expect("a document");
        prose.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(prose.root_blocks()[0]),
            init: BlockInit::ListItem {
                style: ListStyle::Todo(TodoMark::Open),
            },
            style_id: None,
        });
        let block_id = prose.root_blocks()[1];
        let document_id = Id::<Document>::mint();
        let mut doc = LiveDoc::new(DocState::Prose(Box::new(prose)));
        doc.role = role;
        state.docs.insert(document_id, doc);
        state.grant_identity(document_id);
        state.handle_logic_command(LogicCommand::App {
            document_id,
            command: AppCommand::Prose(ProseCommand::SetListStyle {
                block_id,
                style: ListStyle::Todo(TodoMark::Done),
            }),
        });
        state.answer_pass();
        let sent = sync
            .try_iter()
            .any(|command| matches!(command, SyncCommand::SendUpdate { .. }));
        assert_eq!(sent, writes, "{role:?}");
    }
}

/// A viewer copies the text and a picture: the clipboard answers each, and
/// nothing leaves for the server.
#[test]
fn a_viewer_copies_text_and_a_picture() {
    use ambre_prose::message::{DocChar, ProseCommand, ProseEvent};
    let (mut state, ui, sync) = harness();
    let mut prose =
        ambre_prose::ProseState::with_peer(ambre_core::PeerId::new(7)).expect("a document");
    let text = prose.root_blocks()[0];
    prose.insert_picture(
        None,
        Some(text),
        &ambre_core::Validated::<ambre_core::ContentHash>::parse("c".repeat(64)).expect("a hash"),
        &ambre_core::Validated::default(),
        ambre_core::Size::new(ambre_core::Px::new(4.0), ambre_core::Px::new(4.0)),
    );
    let picture = prose.root_blocks()[1];
    let document_id = Id::<Document>::mint();
    let mut doc = LiveDoc::new(DocState::Prose(Box::new(prose)));
    doc.role = Role::Viewer;
    state.docs.insert(document_id, doc);
    state.grant_identity(document_id);
    let ticket = ambre_bus::CopyTicket::FIRST;
    let end = (text, ambre_core::index::Pos::<DocChar>::ZERO);
    for command in [
        ProseCommand::CopyRange {
            ticket,
            anchor: end,
            focus: end,
        },
        ProseCommand::CopyPicture(ticket, picture),
    ] {
        let name = format!("{command:?}");
        state.handle_logic_command(LogicCommand::App {
            document_id,
            command: AppCommand::Prose(command),
        });
        state.answer_pass();
        assert!(
            ui.try_iter().any(|event| matches!(
                event,
                UiEvent::Viewport {
                    event: AppEvent::Prose(ProseEvent::Clipboard { .. }),
                    ..
                }
            )),
            "{name}"
        );
        assert!(
            !sync
                .try_iter()
                .any(|command| matches!(command, SyncCommand::SendUpdate { .. }))
        );
    }
}

/// The copy of a picture is answered at once, then again with its file, even
/// once its document closed. A file that does not come answers nothing more.
#[test]
fn a_copied_picture_takes_its_file_after_its_document_closed() {
    use ambre_prose::message::{ProseCommand, ProseEvent};
    let (mut state, ui, sync) = harness();
    let mut prose =
        ambre_prose::ProseState::with_peer(ambre_core::PeerId::new(7)).expect("a document");
    let address =
        ambre_core::Validated::<ambre_core::ContentHash>::parse("c".repeat(64)).expect("a hash");
    prose.insert_picture(
        None,
        Some(prose.root_blocks()[0]),
        &address,
        &ambre_core::Validated::default(),
        ambre_core::Size::new(ambre_core::Px::new(4.0), ambre_core::Px::new(4.0)),
    );
    let picture = prose.root_blocks()[1];
    let document_id = Id::<Document>::mint();
    state
        .docs
        .insert(document_id, LiveDoc::new(DocState::Prose(Box::new(prose))));
    state.grant_identity(document_id);
    let copies = |ui: &Receiver<UiEvent>| -> Vec<usize> {
        ui.try_iter()
            .filter_map(|event| match event {
                UiEvent::Viewport {
                    event: AppEvent::Prose(ProseEvent::Clipboard { payload, .. }),
                    ..
                } => Some(payload.as_bytes().len()),
                _ => None,
            })
            .collect()
    };
    let mut asked = Vec::new();
    let mut first = Vec::new();
    for _ in 0..2 {
        state.handle_logic_command(LogicCommand::App {
            document_id,
            command: AppCommand::Prose(ProseCommand::CopyPicture(
                ambre_bus::CopyTicket::FIRST,
                picture,
            )),
        });
        state.answer_pass();
        first.extend(copies(&ui));
        asked.extend(sync.try_iter().filter_map(|command| match command {
            SyncCommand::Rest {
                id,
                cmd: RestCommand::DownloadMedia { content_hash, .. },
                // The page fetches the picture it shows as well.
            } if content_hash == address && !state.rest_routes.contains_key(&id) => Some(id),
            _ => None,
        }));
    }
    assert_eq!((first.len(), asked.len()), (2, 2));
    state.handle_logic_command(LogicCommand::CloseDocument { document_id });
    ui.try_iter().for_each(drop);
    state.handle_logic_event(LogicEvent::ApiError {
        id: Some(asked[0]),
        request: ambre_bus::ApiRequest::DownloadMedia,
        failure: ambre_bus::ApiFailure::Local(ambre_core::LocalFailure::DocumentNotOpen),
    });
    assert_eq!(ui.try_iter().count(), 0, "the first answer stands");
    state.handle_logic_event(LogicEvent::Rest {
        id: Some(asked[1]),
        evt: RestEvent::MediaDownloaded {
            document_id,
            content_hash: address,
            data: ambre_core::Payload::new(vec![7; 500]),
        },
    });
    let [whole] = copies(&ui)[..] else {
        panic!("one more answer");
    };
    assert!(whole >= first[0] + 500, "{whole} holds no file");
}

/// `toile-clipboard`: a board answers the copy of a picture at once, then again
/// with its file, even once the board closed. A file that does not come
/// answers nothing more.
#[test]
fn a_picture_copied_on_a_board_takes_its_file_after_the_board_closed() {
    use ambre_toile::message::{ToileCommand, ToileEvent};
    let (mut state, ui, sync) = harness();
    let address =
        ambre_core::Validated::<ambre_core::ContentHash>::parse("c".repeat(64)).expect("a hash");
    let mut png = Vec::new();
    image::RgbaImage::new(4, 3)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a png");
    let mut board = ambre_toile::ToileState::new();
    let import = board.handle_command(ToileCommand::import(
        ambre_toile::message::ToileImportFormat::Image("image/png".into()),
        ambre_core::Payload::new(png.clone()),
        kurbo::Point::ZERO,
    ));
    let [ambre_toile::ToileRequest::DecodePicture { id, .. }] = import.requests[..] else {
        panic!("the import asks for its thumbnail");
    };
    let thumb = ambre_convert::images::Pixels {
        size: ambre_core::Size::new(ambre_core::Px::new(4), ambre_core::Px::new(3)),
        rgba: ambre_core::Payload::new(vec![0; 48]),
    };
    let import = board.handle_decoded(id, Ok(thumb));
    let [ambre_toile::ToileRequest::UploadMedia { id, .. }] = import.requests[..] else {
        panic!("the import stores its picture first");
    };
    let document_id = Id::<Document>::mint();
    board.handle_service_event(
        id,
        RestEvent::MediaUploaded {
            document_id,
            content_hash: address.clone(),
        },
    );
    let ids: Vec<_> = board
        .layer_order()
        .iter()
        .filter_map(|node| match node {
            ambre_toile::message::NodeId::Element(id) => Some(id.clone()),
            ambre_toile::message::NodeId::Connector(_) => None,
        })
        .collect();
    state
        .docs
        .insert(document_id, LiveDoc::new(DocState::Toile(Box::new(board))));
    state.grant_identity(document_id);
    let copies = |ui: &Receiver<UiEvent>| -> Vec<Option<Vec<u8>>> {
        ui.try_iter()
            .filter_map(|event| match event {
                UiEvent::Viewport {
                    event: AppEvent::Toile(ToileEvent::Clipboard(_, payload)),
                    ..
                } => Some(match &payload.pictures[0].file {
                    ambre_toile::message::ClipFile::Whole(file) => Some(file.as_bytes().to_vec()),
                    _ => None,
                }),
                _ => None,
            })
            .collect()
    };
    let mut asked = Vec::new();
    for _ in 0..2 {
        state.handle_logic_command(LogicCommand::App {
            document_id,
            command: AppCommand::Toile(ToileCommand::CopyElements {
                ids: ids.clone(),
                ticket: Some(ambre_bus::CopyTicket::FIRST),
            }),
        });
        asked.extend(sync.try_iter().filter_map(|command| match command {
            SyncCommand::Rest {
                id,
                cmd: RestCommand::DownloadMedia { content_hash, .. },
            } if content_hash == address => Some(id),
            _ => None,
        }));
    }
    assert_eq!(copies(&ui), [None, None], "the first answers");
    assert_eq!(asked.len(), 2);
    state.handle_logic_command(LogicCommand::CloseDocument { document_id });
    state.handle_logic_event(LogicEvent::ApiError {
        id: Some(asked[0]),
        request: ambre_bus::ApiRequest::DownloadMedia,
        failure: ambre_bus::ApiFailure::Local(ambre_core::LocalFailure::DocumentNotOpen),
    });
    assert!(copies(&ui).is_empty(), "the first answer stands");
    state.handle_logic_event(LogicEvent::Rest {
        id: Some(asked[1]),
        evt: RestEvent::MediaDownloaded {
            document_id,
            content_hash: address,
            data: ambre_core::Payload::new(png.clone()),
        },
    });
    assert_eq!(copies(&ui), [Some(png)]);
}

/// A copied passage asks for one file at a time. One that does
/// not come holds nothing back, and the clipboard then takes the others.
#[test]
fn a_copied_passage_fetches_its_files_one_by_one() {
    use ambre_prose::message::{DocChar, ProseCommand, ProseEvent};
    let (mut state, ui, sync) = harness();
    let mut prose =
        ambre_prose::ProseState::with_peer(ambre_core::PeerId::new(7)).expect("a document");
    let first = prose.root_blocks()[0];
    let address = |digit: &str| {
        ambre_core::Validated::<ambre_core::ContentHash>::parse(digit.repeat(64)).expect("a hash")
    };
    for digit in ["c", "d"] {
        prose.insert_picture(
            None,
            Some(first),
            &address(digit),
            &ambre_core::Validated::default(),
            ambre_core::Size::new(ambre_core::Px::new(4.0), ambre_core::Px::new(4.0)),
        );
    }
    let after_id = prose.root_blocks().last().copied();
    prose.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id,
        init: ambre_prose::message::BlockInit::Paragraph,
        style_id: None,
    });
    let last = *prose.root_blocks().last().expect("a block");
    let document_id = Id::<Document>::mint();
    state
        .docs
        .insert(document_id, LiveDoc::new(DocState::Prose(Box::new(prose))));
    state.grant_identity(document_id);
    let start = ambre_core::index::Pos::<DocChar>::ZERO;
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Prose(ProseCommand::CopyRange {
            ticket: ambre_bus::CopyTicket::FIRST,
            anchor: (first, start),
            focus: (last, start),
        }),
    });
    state.answer_pass();
    let next = |state: &LogicState| {
        let mut asked = sync.try_iter().filter_map(|command| match command {
            SyncCommand::Rest {
                id,
                cmd: RestCommand::DownloadMedia { content_hash, .. },
            } if !state.rest_routes.contains_key(&id) => Some((id, content_hash)),
            _ => None,
        });
        let next = asked.next();
        assert!(asked.next().is_none(), "one file at a time");
        next
    };
    let (failed, _) = next(&state).expect("the first file");
    ui.try_iter().for_each(drop);
    state.handle_logic_event(LogicEvent::ApiError {
        id: Some(failed),
        request: ambre_bus::ApiRequest::DownloadMedia,
        failure: ambre_bus::ApiFailure::Local(ambre_core::LocalFailure::DocumentNotOpen),
    });
    let (came, content_hash) = next(&state).expect("the second file");
    assert_eq!(ui.try_iter().count(), 0, "the copy still waits");
    state.handle_logic_event(LogicEvent::Rest {
        id: Some(came),
        evt: RestEvent::MediaDownloaded {
            document_id,
            content_hash,
            data: ambre_core::Payload::new(vec![7; 500]),
        },
    });
    assert!(next(&state).is_none());
    let answers = ui.try_iter().filter(|event| {
        matches!(event, UiEvent::Viewport {
            event: AppEvent::Prose(ProseEvent::Clipboard { payload, .. }),
            ..
        } if payload.as_bytes().len() > 500)
    });
    assert_eq!(answers.count(), 1);
}

#[test]
fn viewer_read_only_command_still_passes() {
    let (mut state, ui_rx, _sync) = harness();
    let doc_id = live_trame(&mut state, Role::Viewer);

    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: scroll(1),
    });

    // Scrolling is local view state: the gate must not touch it, or a viewer
    // could not read the document it is allowed to read.
    assert!(matches!(ui_rx.try_recv(), Ok(UiEvent::Viewport { .. })));
}

#[test]
fn editor_edit_passes_through() {
    let (mut state, _ui, sync_rx) = harness();
    let doc_id = live_trame(&mut state, Role::Editor);

    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: set_cell("42"),
    });
    state.answer_pass();

    assert!(matches!(
        sync_rx.try_recv(),
        Ok(SyncCommand::SendUpdate { .. })
    ));
}

/// An import hands the Sync worker a CRDT delta, never the bytes of the
/// file the user opened. The worker seals that delta before it leaves.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_import_hands_sync_a_delta_and_never_the_file() {
    let (mut state, _ui, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    let doc_id = live_trame(&mut state, Role::Editor);
    load_converter(&mut state, ambre_core::ConverterFamily::Tables);
    let file = b"Quarterly report,Owner\nNorth region,Alice Marchand\n".to_vec();
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Trame(TrameCommand::import_csv(ambre_trame::message::CsvImport {
            data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(file.clone()),
            delimiter: None,
            header: ambre_trame::message::HeaderRow::Absent,
            target_sheet_id: None,
            start_row: Pos::<Row>::new(0),
            start_col: Pos::<Col>::new(0),
        })),
    });
    state.answer_pass();
    // The read runs on the converter thread, and its answer writes the
    // workbook on the next pass (`ARCH-123`).
    thread.serve();
    state.take_converted();
    state.answer_pass();
    let sent: Vec<SyncCommand> = std::iter::from_fn(|| sync_rx.try_recv().ok()).collect();
    assert!(
        sent.iter()
            .any(|c| matches!(c, SyncCommand::SendUpdate { .. })),
        "the import reached no peer",
    );
    // A payload prints its length alone, so the search reads the bytes
    // each command carries: the file's run must appear in none of them.
    let carried = |cmd: &SyncCommand| -> Vec<u8> {
        match cmd {
            SyncCommand::SendUpdate { payload, .. } | SyncCommand::SendUnsent { payload, .. } => {
                payload.as_bytes().to_vec()
            }
            SyncCommand::SendSnapshot { payload, .. } => payload.as_bytes().to_vec(),
            _ => Vec::new(),
        }
    };
    let holds_file = |bytes: &[u8]| bytes.windows(file.len()).any(|w| w == file.as_slice());
    let forwarded = SyncCommand::SendUpdate {
        document_id: doc_id,
        payload: file.clone().into(),
        summary: None,
    };
    assert!(
        holds_file(&carried(&forwarded)),
        "the search sees a forwarded file"
    );
    for cmd in &sent {
        assert!(!holds_file(&carried(cmd)), "the file left as it was opened");
    }
}

#[test]
fn document_ready_supersedes_the_optimistic_owner_role() {
    let (mut state, ui_rx, sync_rx) = harness();
    let doc_id = Id::<Document>::from_bytes([3; 16]);

    // A freshly opened slot is optimistically writable, before Sync has
    // resolved our real role.
    state.open_with_identity(doc_id, DocType::Trame);
    assert_eq!(state.docs[&doc_id].role, Role::Owner);

    // The members response says otherwise: the gate closes.
    state.handle_logic_event(LogicEvent::DocumentReady {
        document_id: doc_id,
        role: Role::Viewer,
    });
    assert_eq!(state.docs[&doc_id].role, Role::Viewer);

    sync_rx.try_iter().for_each(drop);
    ui_rx.try_iter().for_each(drop);
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: set_cell("nope"),
    });
    assert!(
        sync_rx.try_recv().is_err(),
        "edit passed after the role was downgraded to viewer"
    );
}

// -- Composition: the registry is flat ------------------------------
//
// A `doc_embed` child is an ordinary entry in `docs`, keyed by its own id. A
// command for it is addressed straight to it and never travels through the
// parent board. What that buys is the property below: role is resolved per
// document. These tests seed a parent and a child side by side. They pin that
// the parent's role has no say over the child's, in both directions.

/// Seed a live Toile already carrying `role`, skipping the open handshake.
fn live_toile(state: &mut LogicState, role: Role) -> Id<Document> {
    let doc_id = Id::<Document>::mint();
    let mut toile = ToileState::new();
    toile.set_user_id(Id::<User>::mint());
    let mut doc = LiveDoc::new(DocState::Toile(Box::new(toile)));
    doc.role = role;
    state.docs.insert(doc_id, doc);
    state.grant_identity(doc_id);
    doc_id
}

/// Drain every `SendUpdate` and report which documents produced one -- which
/// document a delta belongs to is exactly what these tests are about.
fn updated_docs(sync_rx: &Receiver<SyncCommand>) -> Vec<Id<Document>> {
    sync_rx
        .try_iter()
        .filter_map(|cmd| match cmd {
            SyncCommand::SendUpdate { document_id, .. } => Some(document_id),
            _ => None,
        })
        .collect()
}

#[test]
fn an_embedded_child_is_gated_by_its_own_role_not_the_boards() {
    let (mut state, _ui, sync_rx) = harness();
    // We may only read the board, but we own the document sitting on it.
    let _board = live_toile(&mut state, Role::Viewer);
    let child = live_trame(&mut state, Role::Owner);

    state.handle_logic_command(LogicCommand::App {
        document_id: child,
        command: set_cell("42"),
    });
    state.answer_pass();

    // Exactly one delta, keyed on the child. Gating this on the board's role
    // would refuse a viewer an edit to a document they own inside it.
    assert_eq!(updated_docs(&sync_rx), vec![child]);
}

#[test]
fn owning_the_board_grants_nothing_on_a_document_embedded_in_it() {
    let (mut state, _ui, sync_rx) = harness();
    let _board = live_toile(&mut state, Role::Owner);
    let child = live_trame(&mut state, Role::Viewer);

    state.handle_logic_command(LogicCommand::App {
        document_id: child,
        command: set_cell("nope"),
    });

    // The converse of the test above.
    assert!(updated_docs(&sync_rx).is_empty());
}

#[test]
fn a_command_for_an_unopened_document_is_dropped() {
    let (mut state, ui_rx, sync_rx) = harness();

    state.handle_logic_command(LogicCommand::App {
        document_id: Id::<Document>::mint(),
        command: set_cell("42"),
    });

    // Never synthesise the document. An embed may point at one this client
    // cannot open at all, and an empty state would paint as if it were the
    // real one.
    assert!(updated_docs(&sync_rx).is_empty());
    assert!(ui_rx.try_recv().is_err());
    assert!(state.docs.is_empty(), "the unopened doc was synthesised");
}

#[test]
fn snapshot_required_triggers_send_snapshot() {
    let (mut state, _ui, sync_rx) = harness();
    let doc_id = Id::<Document>::mint();
    state.docs.insert(
        doc_id,
        LiveDoc::new(DocState::Trame(Box::new(TrameState::new()))),
    );
    state.handle_logic_event(LogicEvent::SnapshotNeeded {
        document_id: doc_id,
    });
    assert!(matches!(
        sync_rx.try_recv(),
        Ok(SyncCommand::SendSnapshot { .. })
    ));
}

/// The `.ambre` container is a file format, never a wire format
/// (`DOCFILE-011`). This is the one place a snapshot enters the wire, so it
/// is the one place the header could be added. The payload is the engine's
/// own export, and a container would announce itself in the first four
/// bytes.
#[test]
fn a_snapshot_on_the_wire_carries_no_container_header() {
    let (mut state, _ui, sync_rx) = harness();
    let doc_id = Id::<Document>::mint();
    state.docs.insert(
        doc_id,
        LiveDoc::new(DocState::Trame(Box::new(TrameState::new()))),
    );
    state.handle_logic_event(LogicEvent::SnapshotNeeded {
        document_id: doc_id,
    });

    let Ok(SyncCommand::SendSnapshot { payload, .. }) = sync_rx.try_recv() else {
        panic!("a snapshot is sent");
    };
    assert!(
        !payload
            .as_bytes()
            .starts_with(&ambre_client_core::AMBRE_MAGIC),
        "the wire payload must be a bare snapshot, not a container"
    );
}

/// A Sync request for a board's snapshot answers with the whole board: a
/// fresh engine that imports the payload holds what the board held.
#[test]
fn a_snapshot_request_answers_with_the_board() {
    let (mut state, _ui, sync_rx) = harness();
    let doc_id = board_with_content(&mut state);
    while sync_rx.try_recv().is_ok() {}

    state.handle_logic_event(LogicEvent::SnapshotNeeded {
        document_id: doc_id,
    });

    let Ok(SyncCommand::SendSnapshot {
        document_id,
        payload,
        ..
    }) = sync_rx.try_recv()
    else {
        panic!("a snapshot is sent");
    };
    assert_eq!(document_id, doc_id);
    let mut reopened = ToileState::new();
    let _ = reopened.import_snapshot(&payload);
    assert_eq!(
        reopened.element_count(),
        ambre_core::Count::<ambre_core::Elements>::new(1)
    );
}

// -- Service-plane routing: interop media uploads (`toile-media`) ------
//
// A Toile media import issues `UploadMedia` requests, which the dispatcher
// lowers to `RestCommand`s. The answering `RestEvent`s are fed back into the
// owning engine instead of forwarded to the UI. These pin that round trip.

/// A minimal solid-color PNG, which an import turns into one media blob
/// (hence one `UploadMedia` request).
#[cfg(not(target_arch = "wasm32"))]
fn solid_png(w: u32, h: u32) -> Vec<u8> {
    let buf = image::RgbaImage::from_pixel(w, h, image::Rgba([10, 20, 30, 255]));
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(buf)
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .expect("encode png");
    bytes
}

/// Import a solid PNG into `doc_id` and return the single `Seq<Request>` the
/// lowered `UploadMedia` was correlated with. The images engine that decodes
/// the thumbnail is linked on the host alone.
#[cfg(not(target_arch = "wasm32"))]
fn import_one_image(state: &mut LogicState, doc_id: Id<Document>) -> Seq<Request> {
    let mut thread = converter_thread(state);
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Toile(ToileCommand::import(
            ambre_toile::message::ToileImportFormat::Image("image/png".into()),
            ambre_core::Payload::<ambre_client_core::FileBytes>::new(solid_png(8, 8)),
            kurbo::Point::ZERO,
        )),
    });
    // The images module decodes the thumbnail first (`ARCH-116`).
    load_converter(state, ambre_core::ConverterFamily::Images);
    thread.serve();
    state.take_converted();
    assert_eq!(
        state.rest_routes.len(),
        1,
        "the import should record exactly one service route"
    );
    *state.rest_routes.keys().next().unwrap()
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn toile_upload_request_lowers_with_doc_id_and_records_route() {
    let (mut state, _ui, sync_rx) = harness();
    let doc_id = live_toile(&mut state, Role::Owner);
    let id = import_one_image(&mut state, doc_id);

    // The route points the correlated response back at the owning document.
    assert_eq!(state.rest_routes.get(&id), Some(&doc_id));

    // The request was lowered to a `RestCommand::UploadMedia` carrying the
    // document id the engine never holds, echoing Toile's own id.
    let uploaded = sync_rx.try_iter().find_map(|cmd| match cmd {
        SyncCommand::Rest {
            id: got,
            cmd: RestCommand::UploadMedia { document_id, .. },
        } => Some((got, document_id)),
        _ => None,
    });
    let (got_id, got_doc) = uploaded.expect("an UploadMedia was forwarded to Sync");
    assert_eq!(got_id, id);
    assert_eq!(got_doc, doc_id);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn routed_media_uploaded_lands_in_engine_not_the_ui() {
    let (mut state, ui_rx, _sync) = harness();
    let doc_id = live_toile(&mut state, Role::Owner);
    let id = import_one_image(&mut state, doc_id);
    ui_rx.try_iter().for_each(drop);

    // The confirmation is routed into the engine, which applies the import.
    state.handle_logic_event(LogicEvent::Rest {
        id: Some(id),
        evt: RestEvent::MediaUploaded {
            document_id: doc_id,
            content_hash: ambre_core::Validated::<ambre_core::ContentHash>::parse("b2".repeat(32))
                .expect("a hash"),
        },
    });

    // The route is consumed and the outcome surfaces as a viewport repaint,
    // never as a raw `Rest` event to the UI.
    assert!(state.rest_routes.is_empty());
    let events: Vec<UiEvent> = ui_rx.try_iter().collect();
    assert!(
        events.iter().any(|e| matches!(e, UiEvent::Viewport { .. })),
        "the applied import should repaint the board"
    );
    assert!(
        !events.iter().any(|e| matches!(e, UiEvent::Rest { .. })),
        "a routed response must not reach the UI as a Rest event"
    );
}

/// `RESID-049`: the trash ends a picture upload in flight and says so. The
/// answer that lands after it writes nothing into the document.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_trash_ends_a_picture_upload_in_flight() {
    use ambre_client_core::interop::InteropAnswer;
    use ambre_toile::message::ToileEvent;
    let (mut state, ui_rx, _sync) = harness();
    let doc_id = live_toile(&mut state, Role::Owner);
    let id = import_one_image(&mut state, doc_id);
    ui_rx.try_iter().for_each(drop);
    let before = state.docs[&doc_id].state.export_snapshot();

    state.handle_logic_event(LogicEvent::DocumentTrash {
        document_id: doc_id,
        state: ambre_bus::TrashState::InTrash,
    });
    assert!(
        ui_rx.try_iter().any(|e| matches!(
            e,
            UiEvent::Viewport {
                event: AppEvent::Toile(ToileEvent::Interop(InteropAnswer::Failed(_))),
                ..
            }
        )),
        "the import ended without a word"
    );

    state.handle_logic_event(LogicEvent::Rest {
        id: Some(id),
        evt: RestEvent::MediaUploaded {
            document_id: doc_id,
            content_hash: ambre_core::Validated::<ambre_core::ContentHash>::parse("b2".repeat(32))
                .expect("a hash"),
        },
    });
    assert_eq!(
        state.docs[&doc_id].state.export_snapshot().as_bytes(),
        before.as_bytes(),
        "a late upload wrote into a document in the trash"
    );
}

#[test]
fn an_unrouted_rest_event_still_forwards_to_the_ui() {
    // Regression guard: a UI-issued request's response is absent from
    // `rest_routes` and must forward verbatim exactly as before.
    let (mut state, ui_rx, _sync) = harness();
    state.handle_logic_event(LogicEvent::Rest {
        id: Some(ambre_bus::next_request()),
        evt: RestEvent::DocumentList {
            documents: vec![],
            limits: ambre_bus::InstanceLimits::default(),
        },
    });
    assert!(matches!(ui_rx.try_recv(), Ok(UiEvent::Rest { .. })));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_correlated_upload_failure_aborts_the_import_without_a_raw_api_error() {
    let (mut state, ui_rx, _sync) = harness();
    let doc_id = live_toile(&mut state, Role::Owner);
    let id = import_one_image(&mut state, doc_id);
    ui_rx.try_iter().for_each(drop);

    state.handle_logic_event(LogicEvent::ApiError {
        id: Some(id),
        request: ambre_bus::ApiRequest::UploadMedia,
        failure: ambre_bus::ApiFailure::Relay {
            status: ambre_bus::HttpStatus::new(500),
            code: None,
        },
    });

    // The route is dropped and the failure surfaces as an import failure on
    // the board, not as a stray `ApiError` to the UI.
    assert!(state.rest_routes.is_empty());
    let events: Vec<UiEvent> = ui_rx.try_iter().collect();
    assert!(
        !events.iter().any(|e| matches!(e, UiEvent::ApiError { .. })),
        "a correlated failure must not reach the UI as a raw ApiError"
    );
    assert!(
        events.iter().any(|e| matches!(e, UiEvent::Viewport { .. })),
        "the abort should emit an import failure viewport event"
    );
}

#[test]
fn an_uncorrelated_api_error_still_forwards_to_the_ui() {
    let (mut state, ui_rx, _sync) = harness();
    state.handle_logic_event(LogicEvent::ApiError {
        id: None,
        request: ambre_bus::ApiRequest::ListDocuments,
        failure: ambre_bus::ApiFailure::Relay {
            status: ambre_bus::HttpStatus::new(500),
            code: None,
        },
    });
    assert!(matches!(ui_rx.try_recv(), Ok(UiEvent::ApiError { .. })));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_late_response_after_close_is_dropped_without_panic() {
    let (mut state, ui_rx, _sync) = harness();
    let doc_id = live_toile(&mut state, Role::Owner);
    let id = import_one_image(&mut state, doc_id);
    ui_rx.try_iter().for_each(drop);

    // Closing the document drops its in-flight route so the response can no
    // longer reach a (now absent) engine, and cannot repaint the board.
    state.handle_logic_command(LogicCommand::CloseDocument {
        document_id: doc_id,
    });
    assert!(state.rest_routes.is_empty());
    assert!(!state.docs.contains_key(&doc_id));

    state.handle_logic_event(LogicEvent::Rest {
        id: Some(id),
        evt: RestEvent::MediaUploaded {
            document_id: doc_id,
            content_hash: ambre_core::Validated::<ambre_core::ContentHash>::parse("b2".repeat(32))
                .expect("a hash"),
        },
    });
    // No panic, and above all no viewport for a document that no longer exists.
    assert!(
        !ui_rx
            .try_iter()
            .any(|e| matches!(e, UiEvent::Viewport { .. })),
        "a closed document must not repaint"
    );
}

#[test]
fn logout_clears_docs_and_forwards() {
    let (mut state, _ui, sync_rx) = harness();
    state.handle_logic_command(rest(RestCommand::Logout));
    assert!(state.docs.is_empty());
    assert!(matches!(
        sync_rx.try_recv(),
        Ok(SyncCommand::Rest {
            cmd: RestCommand::Logout,
            ..
        })
    ));
}

/// Every service request but the two that remove a document, each naming
/// `doc` where it names one. The `match` has no wildcard, so a new variant
/// fails the build here until it is listed.
fn relayed_requests(doc: Id<Document>) -> Vec<RestCommand> {
    use ambre_bus::Role;
    use ambre_bus::rest::{Confidential, Plaintext, RecoveryWords};
    let secret = || Confidential::<Plaintext>::new(b"pass".to_vec());
    let typed = || ambre_core::Confidential::<ambre_core::Passphrase>::new("pass".to_owned());
    let user = Id::<User>::mint();
    let all = vec![
        RestCommand::Unlock {
            passphrase: typed(),
        },
        RestCommand::SetUpKeys {
            passphrase: typed(),
        },
        RestCommand::DevLogin {
            username: ambre_core::Validated::<ambre_core::DisplayName>::parse("a").unwrap(),
        },
        RestCommand::ChangePassphrase {
            current_passphrase: typed(),
            new_passphrase: typed(),
        },
        RestCommand::RecoverAccount {
            recovery_words: Confidential::<RecoveryWords>::new("words".to_owned()),
            new_passphrase: typed(),
        },
        RestCommand::ListDocuments,
        RestCommand::CreateDocument {
            doc_type: DocType::Trame,
            name: ambre_core::Validated::<ambre_core::Name>::parse("n").unwrap(),
            draft: ambre_core::Draft::Whole,
        },
        RestCommand::RenameDocument {
            document_id: doc,
            name: ambre_core::Validated::<ambre_core::Name>::parse("n").unwrap(),
        },
        RestCommand::FetchInviteeKey {
            document_id: doc,
            invitee_email: ambre_core::Email::from("a@b.c"),
        },
        RestCommand::FetchMemberKey { user_id: user },
        RestCommand::InviteToDocument {
            document_id: doc,
            invitee_email: Some(ambre_core::Email::from("a@b.c")),
            invitee: user,
            role: Role::Editor,
            expect_exchange_pub_key: FixedBytes::from_array([0; 32]),
            now: Instant::<Authored>::new(0),
        },
        RestCommand::RevokeFromDocument {
            document_id: doc,
            user_id: user,
        },
        RestCommand::LeaveDocument { document_id: doc },
        RestCommand::ListDocumentMembers { document_id: doc },
        RestCommand::UpdateDocumentMemberRole {
            document_id: doc,
            user_id: user,
            role: Role::Viewer,
        },
        RestCommand::UploadMedia {
            document_id: doc,
            data: vec![1].into(),
        },
        RestCommand::DownloadMedia {
            document_id: doc,
            content_hash: ambre_core::Validated::<ambre_core::ContentHash>::parse("a".repeat(64))
                .expect("a hash"),
        },
        RestCommand::EraseMedia {
            document_id: doc,
            content_hash: ambre_core::Validated::<ambre_core::ContentHash>::parse("a".repeat(64))
                .expect("a hash"),
        },
        RestCommand::SealDocFile {
            plaintext: secret(),
            passphrase: typed(),
        },
        RestCommand::OpenDocFile {
            sealed: ambre_core::Payload::<ambre_core::SealedContainer>::new(vec![1]),
            passphrase: typed(),
        },
        RestCommand::SealLocalRow {
            place: ambre_bus::RowPlace::Document(doc, ambre_bus::DocumentRow::Snapshot),
            plaintext: secret(),
        },
        RestCommand::OpenLocalRows {
            rows: vec![ambre_bus::SealedRow {
                place: ambre_bus::RowPlace::Document(doc, ambre_bus::DocumentRow::Snapshot),
                sealed: ambre_core::Payload::<ambre_core::SealedRowBytes>::new(vec![1]),
            }],
        },
        RestCommand::TagLocalRows {
            labels: vec![ambre_bus::RowLabel::User],
        },
        RestCommand::ProviderSignIn {
            provider: ambre_core::OidcProvider::Google,
        },
        RestCommand::ProviderReturn {
            provider: ambre_core::OidcProvider::Google,
            code: ambre_core::Credential::new("c".to_owned()),
            state: ambre_core::Credential::new("s".to_owned()),
        },
        RestCommand::ResumeSession,
        RestCommand::OfferPassphrase,
        RestCommand::SetAvatar {
            file: ambre_core::Payload::new(vec![1]),
        },
        RestCommand::RemoveAvatar,
        RestCommand::FetchAvatar {
            user_id: Id::<User>::mint(),
        },
        RestCommand::PushKey,
        RestCommand::SubscribePush {
            endpoint: ambre_core::Opaque::new("https://fcm.googleapis.com/fcm/send/x"),
        },
        RestCommand::SetPushLevel {
            channel_id: Id::<ambre_core::id::Channel>::mint(),
            level: ambre_core::NotifyLevel::Mentions,
        },
        RestCommand::Sessions {
            ask: ambre_bus::SessionAsk::EndOthers,
        },
        RestCommand::Deletion {
            ask: ambre_bus::DeletionAsk::Plan,
        },
        RestCommand::Trash(ambre_bus::TrashAct::List),
    ];
    for cmd in &all {
        let removes = match cmd {
            RestCommand::Logout | RestCommand::DeleteDocument { .. } => true,
            RestCommand::Unlock { .. }
            | RestCommand::SetUpKeys { .. }
            | RestCommand::DevLogin { .. }
            | RestCommand::ChangePassphrase { .. }
            | RestCommand::RecoverAccount { .. }
            | RestCommand::ListDocuments
            | RestCommand::CreateDocument { .. }
            | RestCommand::RenameDocument { .. }
            | RestCommand::FetchInviteeKey { .. }
            | RestCommand::FetchMemberKey { .. }
            | RestCommand::InviteToDocument { .. }
            | RestCommand::RevokeFromDocument { .. }
            | RestCommand::LeaveDocument { .. }
            | RestCommand::ListDocumentMembers { .. }
            | RestCommand::UpdateDocumentMemberRole { .. }
            | RestCommand::SetAvatar { .. }
            | RestCommand::RemoveAvatar
            | RestCommand::FetchAvatar { .. }
            | RestCommand::UploadMedia { .. }
            | RestCommand::DownloadMedia { .. }
            | RestCommand::EraseMedia { .. }
            | RestCommand::SealDocFile { .. }
            | RestCommand::ListDirectRequests
            | RestCommand::AnswerDirectRequest { .. }
            | RestCommand::OpenDocFile { .. }
            | RestCommand::SealLocalRow { .. }
            | RestCommand::OpenLocalRows { .. }
            | RestCommand::TagLocalRows { .. }
            | RestCommand::ProviderSignIn { .. }
            | RestCommand::ProviderReturn { .. }
            | RestCommand::ResumeSession
            | RestCommand::OfferPassphrase
            | RestCommand::PushKey
            | RestCommand::SubscribePush { .. }
            | RestCommand::SetPushLevel { .. }
            | RestCommand::Sessions { .. }
            | RestCommand::Deletion { .. }
            | RestCommand::Trash(_) => false,
        };
        assert!(
            !removes,
            "the two removing commands are pinned on their own"
        );
    }
    all
}

/// `BUS-019`: relaying a service request leaves the registry alone. Each
/// request reaches Sync, and the open document stays open, even when the
/// request names it.
#[test]
fn a_relayed_request_leaves_the_registry_alone() {
    let (mut state, _ui, sync_rx) = harness();
    let doc = Id::<Document>::mint();
    state.open_with_identity(doc, DocType::Trame);
    let requests = relayed_requests(doc);
    let count = requests.len();
    for cmd in requests {
        let name = format!("{cmd:?}");
        state.handle_logic_command(rest(cmd));
        assert!(state.docs.contains_key(&doc), "{name} closed the document");
        assert_eq!(state.docs.len(), 1, "{name} touched the registry");
    }
    let relayed = sync_rx
        .try_iter()
        .filter(|c| matches!(c, SyncCommand::Rest { .. }))
        .count();
    assert_eq!(relayed, count, "every request reaches Sync");
}

/// `LoadFonts` seeds the export `FontContext` once and is local-only. It
/// touches neither the UI nor the Sync plane, and a second seeding is a
/// no-op (`toile-media`).
#[test]
fn load_fonts_seeds_export_context_once() {
    let (mut state, ui_rx, sync_rx) = harness();
    assert!(state.export_cx.is_none());

    // Empty faces still build a context: the seed happens even when the
    // fetch delivered nothing (a missing face degrades text, not boot).
    state.handle_logic_command(LogicCommand::LoadFonts { faces: Vec::new() });
    assert!(state.export_cx.is_some(), "export context is seeded");
    assert!(ui_rx.try_iter().next().is_none(), "no UI event");
    assert!(sync_rx.try_recv().is_err(), "nothing forwarded to Sync");

    // A second delivery extends the same context rather than replacing it:
    // a script face fetched after boot must export too (`CANVAS-073`).
    state.handle_logic_command(LogicCommand::LoadFonts { faces: Vec::new() });
    assert!(state.export_cx.is_some());
}

/// The faces the workspace ships, read off the tree. A running peer gets
/// the same bytes over the bus; here the test plays the Main thread.
fn shipped_faces() -> Vec<ambre_core::Payload<ambre_core::FontBytes>> {
    faces_of_files(&["NotoSans-Regular.ttf", "DejaVuSerif.ttf"])
}

/// The faces of the files named, read off the tree.
fn faces_of_files(files: &[&str]) -> Vec<ambre_core::Payload<ambre_core::FontBytes>> {
    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    files
        .iter()
        .filter_map(|file| std::fs::read(format!("{DIR}{file}")).ok())
        .map(ambre_core::Payload::<ambre_core::FontBytes>::new)
        .collect()
}

/// The export context holds what was delivered and nothing of the machine
/// (`PDF-007`).
///
/// The families below ship with common desktop distributions and none is
/// one of Ambre's own faces. A context that discovered the device would
/// find them, and shape a missing codepoint on one of them.
#[test]
fn the_export_context_holds_only_the_faces_delivered_to_it() {
    let (mut state, _ui, _sync) = harness();
    let faces = shipped_faces();
    assert!(!faces.is_empty(), "the workspace ships its faces");
    state.handle_logic_command(LogicCommand::LoadFonts { faces });
    let Some(export_cx) = state.export_cx.as_mut() else {
        panic!("a delivery seeds the export context");
    };
    assert!(
        export_cx.collection.family_id("Noto Sans").is_some(),
        "a delivered face is there"
    );
    for family in ["DejaVu Sans", "Liberation Sans", "FreeSans", "Arial"] {
        assert!(
            export_cx.collection.family_id(family).is_none(),
            "the export context found `{family}` on the machine"
        );
    }
}

/// Every handle on a face this thread holds is the registry's copy
/// (`CANVAS-097`). The holders are the export context and each Prose
/// document, opened before or after a delivery: its list and its measuring
/// context. A face delivered twice stays one copy.
///
/// The check is pointer identity. A holder that cloned the bytes reads an
/// equal copy at another address, which the registry does not hold.
#[test]
fn the_logic_thread_holds_one_copy_of_each_face() {
    let (mut state, _ui, _sync) = harness();
    let early = Id::<Document>::mint();
    state.open_with_identity(early, DocType::Prose);
    state.handle_logic_command(LogicCommand::LoadFonts {
        faces: shipped_faces(),
    });
    let late = Id::<Document>::mint();
    state.open_with_identity(late, DocType::Prose);
    // Each document builds its measuring context on its first layout.
    for id in [early, late] {
        if let DocState::Prose(prose) = &mut state.docs.get_mut(&id).expect("open").state {
            prose.paginate(&[]);
        }
    }
    // A late face, then the base faces again.
    state.handle_logic_command(LogicCommand::LoadFonts {
        faces: faces_of_files(&["DejaVuSansMono.ttf"]),
    });
    state.handle_logic_command(LogicCommand::LoadFonts {
        faces: shipped_faces(),
    });

    let delivered = shipped_faces().len() + 1;
    assert_eq!(delivered, 3, "the workspace ships the faces");
    assert_eq!(state.faces.faces().len(), delivered, "one entry per face");

    let export_cx = state.export_cx.as_mut().expect("a delivery seeds it");
    let export = ambre_draw::faces_of(export_cx);
    assert_eq!(export.len(), delivered, "the export reads each face once");
    assert!(export.iter().all(|face| state.faces.holds(face)));

    for id in [early, late] {
        let DocState::Prose(prose) = &mut state.docs.get_mut(&id).expect("open").state else {
            panic!("a Prose document");
        };
        let copies = prose.face_copies();
        // The list, then the measuring context: two handles per face.
        assert_eq!(
            copies.len(),
            2 * delivered,
            "each face, listed and measured"
        );
        assert!(
            copies.iter().all(|face| state.faces.holds(face)),
            "a document reads a copy of its own"
        );
    }
}

/// A delivery reaches the documents already open, and a document opened
/// afterwards takes the same set (`CANVAS-067`, `PROSE-115`).
///
/// A Prose measuring context is sealed, so a document that misses the
/// delivery shapes every run into tofu and paginates on nothing.
#[test]
fn every_prose_document_takes_the_faces_whenever_it_was_opened() {
    let (mut state, _ui, _sync) = harness();
    let faces = shipped_faces();
    assert!(!faces.is_empty(), "the workspace ships its faces");

    let before = Id::<Document>::mint();
    state.open_with_identity(before, DocType::Prose);
    assert_eq!(
        state.docs[&before].state.face_count(),
        ambre_core::Count::<ambre_prose::logic::Faces>::ZERO,
        "nothing has been delivered yet"
    );

    state.handle_logic_command(LogicCommand::LoadFonts {
        faces: faces.clone(),
    });
    assert_eq!(
        state.docs[&before].state.face_count(),
        ambre_core::Count::<ambre_prose::logic::Faces>::of(faces.len()),
        "a document open at delivery takes the faces"
    );

    let after = Id::<Document>::mint();
    state.open_with_identity(after, DocType::Prose);
    assert_eq!(
        state.docs[&after].state.face_count(),
        ambre_core::Count::<ambre_prose::logic::Faces>::of(faces.len()),
        "a document opened afterwards takes the same set"
    );

    // A later delivery (a script face) reaches both (`CANVAS-073`).
    state.handle_logic_command(LogicCommand::LoadFonts {
        faces: faces_of_files(&["DejaVuSansMono.ttf"]),
    });
    for id in [before, after] {
        assert_eq!(
            state.docs[&id].state.face_count(),
            ambre_core::Count::<ambre_prose::logic::Faces>::of(faces.len() + 1),
            "a face fetched later reaches an open document too"
        );
    }
}

// -- The deck's PDF export (`toile-pdf-export`, `TOILE-IO-029`) ------------
//
// This is the one app command the Logic thread serves itself rather than
// handing to the document, because the base font faces live here. These
// tests hold that routing: the command reaches the handler, and the handler
// answers -- with the file or with the reason there is none.

/// The converter module of `family` as the Sync worker hands it over.
/// The host links every engine, so the bytes are not read.
fn load_converter(state: &mut LogicState, family: ambre_core::ConverterFamily) {
    state.handle_logic_event(LogicEvent::ConverterFetched {
        family,
        module: ambre_core::Payload::new(Vec::new()),
    });
}

/// The Toile events the UI received, in order, draining the queue.
fn toile_answers(ui_rx: &Receiver<UiEvent>) -> Vec<ambre_toile::message::ToileEvent> {
    ui_rx
        .try_iter()
        .filter_map(|e| match e {
            UiEvent::Viewport {
                event: AppEvent::Toile(te),
                ..
            } => Some(te),
            _ => None,
        })
        .collect()
}

/// Ask a live board for its deck, and report the Toile event that came
/// back. The converter thread serves the write of the file, then the
/// next pass lands its answer (`ARCH-124`).
fn export_pdf_answer(
    state: &mut LogicState,
    ui_rx: &Receiver<UiEvent>,
    doc_id: Id<Document>,
) -> ambre_toile::message::ToileEvent {
    load_converter(state, ambre_core::ConverterFamily::Pdf);
    #[cfg(not(target_arch = "wasm32"))]
    let mut thread = converter_thread(state);
    // Whatever seeded the board has already spoken; the export's own answer
    // is the only event this reads.
    ui_rx.try_iter().for_each(drop);
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Toile(ToileCommand::export(ambre_toile::message::ToileExport::Pdf)),
    });
    #[cfg(not(target_arch = "wasm32"))]
    {
        thread.serve();
        state.take_converted();
    }
    ui_rx
        .try_iter()
        .find_map(|e| match e {
            UiEvent::Viewport {
                event: AppEvent::Toile(te),
                ..
            } => Some(te),
            _ => None,
        })
        .expect("the export answers")
}

/// A board with a rect on it, so the deck has a page to draw.
fn board_with_content(state: &mut LogicState) -> Id<Document> {
    let doc_id = live_toile(state, Role::Owner);
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Toile(ToileCommand::CreateElement {
            kind: ambre_toile::logic::document::values::ElementKind::Shape(
                ambre_toile::logic::document::values::ShapeKind::Rect,
            ),
            at: kurbo::Point::new(0.0, 0.0),
            size: kurbo::Size::new(100.0, 60.0),
            content: ambre_toile::message::InitContent::None,
            fill: None,
            correlate: None,
        }),
    });
    doc_id
}

/// Nothing is ever silent. A build without the export compiled in
/// answers by name, as does a session whose fonts have not landed.
/// Neither leaves the user waiting on a file.
#[test]
fn a_deck_export_without_fonts_answers_with_a_reason() {
    let (mut state, ui_rx, _sync) = harness();
    let doc_id = board_with_content(&mut state);
    let answer = export_pdf_answer(&mut state, &ui_rx, doc_id);
    assert!(
        matches!(
            answer,
            ambre_toile::message::ToileEvent::Interop(ambre_bus::interop::InteropAnswer::Failed(_))
        ),
        "an export with no font context must say why"
    );
}

/// The whole seam, once: the command routes past the document, the render
/// walk runs against the seeded faces, and the bytes come back named.
#[cfg(feature = "toile-pdf")]
#[test]
fn a_deck_export_answers_with_the_file() {
    let (mut state, ui_rx, _sync) = harness();
    state.handle_logic_command(LogicCommand::LoadFonts { faces: Vec::new() });
    let doc_id = board_with_content(&mut state);
    match export_pdf_answer(&mut state, &ui_rx, doc_id) {
        ambre_toile::message::ToileEvent::Interop(
            ambre_bus::interop::InteropAnswer::ExportReady { file, .. },
        ) => {
            assert_eq!(file.filename.as_str(), "deck.pdf");
            assert!(file.data.as_bytes().starts_with(b"%PDF-"), "a PDF header");
        }
        other => panic!("expected the file, got {other:?}"),
    }
}

/// A deck export sends nothing to Sync: no delta leaves for a peer
/// (`PDF-016`).
#[cfg(feature = "toile-pdf")]
#[test]
fn a_deck_export_sends_no_delta() {
    let (mut state, ui_rx, sync_rx) = harness();
    state.handle_logic_command(LogicCommand::LoadFonts { faces: Vec::new() });
    let doc_id = board_with_content(&mut state);
    sync_rx.try_iter().for_each(drop);
    let answer = export_pdf_answer(&mut state, &ui_rx, doc_id);
    assert!(matches!(
        answer,
        ambre_toile::message::ToileEvent::Interop(
            ambre_bus::interop::InteropAnswer::ExportReady { .. }
        )
    ));
    assert!(sync_rx.try_recv().is_err(), "the export sent a delta");
}

/// A text that no held face covers still answers with the file, at each
/// export (`PDF-020`). The export waits on no face: the thread has no
/// window to fetch one.
#[cfg(feature = "toile-pdf")]
#[test]
fn a_deck_export_over_a_face_the_thread_lacks_answers_with_the_file() {
    let (mut state, ui_rx, _sync) = harness();
    state.handle_logic_command(LogicCommand::LoadFonts {
        faces: shipped_faces(),
    });
    let doc_id = live_toile(&mut state, Role::Owner);
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Toile(ToileCommand::CreateElement {
            kind: ambre_toile::logic::document::values::ElementKind::Text,
            at: kurbo::Point::new(0.0, 0.0),
            size: kurbo::Size::new(300.0, 80.0),
            content: ambre_toile::message::InitContent::Text("\u{4e2d}\u{6587}".into()),
            fill: None,
            correlate: None,
        }),
    });
    for _ in 0..2 {
        assert!(
            matches!(
                export_pdf_answer(&mut state, &ui_rx, doc_id),
                ambre_toile::message::ToileEvent::Interop(
                    ambre_bus::interop::InteropAnswer::ExportReady { .. }
                )
            ),
            "the export waited on a face"
        );
    }
}

/// The Prose PDF export, routed. The command waits on the PDF module, and
/// the pages are walked one slice a pass. The last page leaves the write
/// to the converter thread, and the Logic thread never waits for it
/// (`ARCH-124`). The file comes back to the UI thread, and nothing
/// reaches Sync but the module fetch (`PDF-017`).
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_prose_pdf_export_answers_with_the_file_and_sends_no_delta() {
    use ambre_bus::interop::{InteropAnswer, InteropRequest};
    use ambre_prose::message::{ExportFormat, PdfExport, ProseCommand, ProseEvent};
    let (mut state, ui, sync) = harness();
    let mut thread = converter_thread(&mut state);
    state.handle_logic_command(LogicCommand::LoadFonts {
        faces: shipped_faces(),
    });
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Prose);
    let block = match &state.docs.get(&document_id).expect("a live document").state {
        DocState::Prose(prose) => prose.root_blocks()[0],
        other => panic!("the registry opened {other:?}"),
    };
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Prose(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: "printed".to_owned(),
        }),
    });
    // The edit's delta leaves on its own pass, before the export.
    state.answer_pass();
    sync.try_iter().for_each(drop);
    ui.try_iter().for_each(drop);
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Prose(ProseCommand::Interop(InteropRequest::Export(
            ExportFormat::Pdf(PdfExport::default()),
        ))),
    });
    assert!(matches!(
        sync.try_recv(),
        Ok(SyncCommand::FetchConverter {
            family: ambre_core::ConverterFamily::Pdf
        })
    ));
    load_converter(&mut state, ambre_core::ConverterFamily::Pdf);
    while state.has_pending_work() {
        state.resume_import(document_id);
    }
    // The pass answers the document: its requests leave then.
    state.answer_pass();
    assert!(
        !prose_answers(&ui)
            .iter()
            .any(|e| matches!(e, ProseEvent::Interop(InteropAnswer::ExportReady { .. }))),
        "the write is in flight"
    );
    assert!(!state.offload.is_idle(), "the pages left for the thread");
    thread.serve();
    state.take_converted();
    let file = ui.try_iter().find_map(|e| match e {
        UiEvent::Viewport {
            event:
                AppEvent::Prose(ProseEvent::Interop(ambre_bus::interop::InteropAnswer::ExportReady {
                    file,
                    ..
                })),
            ..
        } => Some(file),
        _ => None,
    });
    let file = file.expect("the export answers with its file");
    assert_eq!(file.filename.as_str(), "document.pdf");
    assert!(file.data.as_bytes().starts_with(b"%PDF-"), "a PDF header");
    assert!(sync.try_recv().is_err(), "the export sent a delta");
}

/// An export reads the board and writes nothing, so a read-only viewer keeps
/// the right to take a copy out (`ARCH-ROLE-GATE`).
#[test]
fn a_viewer_may_export_the_deck() {
    let (mut state, ui_rx, _sync) = harness();
    let doc_id = live_toile(&mut state, Role::Viewer);
    // The gate drops a refused command before the handler, so an answer at
    // all is the property under test.
    let _ = export_pdf_answer(&mut state, &ui_rx, doc_id);
}

// -- The deck's PowerPoint export (`toile-pptx-export`) --------------------

/// The whole seam: the File menu's command asks the Sync worker for the
/// Office module and waits for it. It comes back to the UI thread as a
/// named PowerPoint file with the map's report. The report names the
/// sticky note as approximated, never lost in silence.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_pptx_export_reaches_the_ui_as_a_file_and_its_report() {
    let (mut state, ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    let doc_id = board_with_content(&mut state);
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Toile(ToileCommand::CreateElement {
            kind: ambre_toile::logic::document::values::ElementKind::Sticky,
            at: kurbo::Point::new(200.0, 0.0),
            size: kurbo::Size::new(100.0, 100.0),
            content: ambre_toile::message::InitContent::None,
            fill: None,
            correlate: None,
        }),
    });
    sync_rx.try_iter().for_each(drop);
    ui_rx.try_iter().for_each(drop);
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Toile(ToileCommand::export(
            ambre_toile::message::ToileExport::Pptx,
        )),
    });
    assert!(matches!(
        sync_rx.try_recv(),
        Ok(SyncCommand::FetchConverter {
            family: ambre_core::ConverterFamily::Office
        })
    ));
    assert!(toile_answers(&ui_rx).is_empty(), "the export waits");
    load_converter(&mut state, ambre_core::ConverterFamily::Office);
    // The write runs on the converter thread (`ARCH-129`).
    thread.serve();
    state.take_converted();
    let answer = toile_answers(&ui_rx).into_iter().next();
    let Some(ambre_toile::message::ToileEvent::Interop(
        ambre_bus::interop::InteropAnswer::ExportReady { file, report },
    )) = answer
    else {
        panic!("expected the file, got {answer:?}");
    };
    assert_eq!(file.filename.as_str(), "deck.pptx");
    assert_eq!(
        file.media_type.as_str(),
        "application/vnd.openxmlformats-officedocument.presentationml.presentation"
    );
    assert!(file.data.as_bytes().starts_with(b"PK"), "a zip package");
    assert_eq!(report.format(), ambre_bus::interop::FileFormat::Pptx);
    assert_eq!(
        report.count(
            ambre_toile::message::ToileConstruct::StickyNote,
            ambre_bus::interop::Outcome::Approximated
        ),
        ambre_core::Count::of(1_usize)
    );
    assert!(sync_rx.try_recv().is_err(), "the export sent a delta");
}

/// Through the seam, a board with no element answers a failure that
/// names the reason, and no file.
#[test]
fn a_pptx_export_of_an_empty_board_answers_a_reason() {
    let (mut state, ui_rx, _sync) = harness();
    let doc_id = live_toile(&mut state, Role::Viewer);
    load_converter(&mut state, ambre_core::ConverterFamily::Office);
    ui_rx.try_iter().for_each(drop);
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Toile(ToileCommand::export(
            ambre_toile::message::ToileExport::Pptx,
        )),
    });
    assert!(matches!(
        toile_answers(&ui_rx).as_slice(),
        [ambre_toile::message::ToileEvent::Interop(
            ambre_bus::interop::InteropAnswer::Failed(_)
        )]
    ));
}

// -- The converter module (`ARCH-081`) -------------------------------------

/// The first command that needs the converter asks the Sync worker once,
/// and every such command waits. When the module lands, each runs in
/// order, and its write answers once the converter thread served it.
#[cfg(all(feature = "toile-pdf", not(target_arch = "wasm32")))]
#[test]
fn the_first_conversion_asks_for_the_converter_once_and_the_rest_wait() {
    let (mut state, ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    state.handle_logic_command(LogicCommand::LoadFonts { faces: Vec::new() });
    let doc_id = board_with_content(&mut state);
    sync_rx.try_iter().for_each(drop);
    ui_rx.try_iter().for_each(drop);
    for _ in 0..2 {
        state.handle_logic_command(LogicCommand::App {
            document_id: doc_id,
            command: AppCommand::Toile(ToileCommand::export(
                ambre_toile::message::ToileExport::Pdf,
            )),
        });
    }
    let asked: Vec<SyncCommand> = sync_rx.try_iter().collect();
    assert!(
        matches!(
            asked.as_slice(),
            [SyncCommand::FetchConverter {
                family: ambre_core::ConverterFamily::Pdf
            }]
        ),
        "one fetch for two exports: {asked:?}"
    );
    assert!(
        toile_answers(&ui_rx).is_empty(),
        "the exports wait for the module"
    );
    load_converter(&mut state, ambre_core::ConverterFamily::Pdf);
    thread.serve();
    state.take_converted();
    let answers = toile_answers(&ui_rx);
    assert_eq!(answers.len(), 2);
    assert!(answers.iter().all(|a| matches!(
        a,
        ambre_toile::message::ToileEvent::Interop(
            ambre_bus::interop::InteropAnswer::ExportReady { .. }
        )
    )));
    // Loaded once, the converter serves the next export at once.
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Toile(ToileCommand::export(ambre_toile::message::ToileExport::Pdf)),
    });
    assert!(sync_rx.try_recv().is_err(), "no second fetch");
    thread.serve();
    state.take_converted();
    assert_eq!(toile_answers(&ui_rx).len(), 1);
}

/// A refused fetch answers every waiting command with the reason, and the
/// next command asks again.
#[test]
fn a_refused_converter_answers_each_waiting_command_and_the_next_asks_again() {
    let (mut state, ui_rx, sync_rx) = harness();
    let doc_id = board_with_content(&mut state);
    sync_rx.try_iter().for_each(drop);
    ui_rx.try_iter().for_each(drop);
    let export = || LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Toile(ToileCommand::export(ambre_toile::message::ToileExport::Pdf)),
    };
    state.handle_logic_command(export());
    state.handle_logic_event(LogicEvent::ConverterRefused {
        family: ambre_core::ConverterFamily::Pdf,
        cause: ambre_core::ConverterRefusal::NotFetched,
    });
    match toile_answers(&ui_rx).as_slice() {
        [
            ambre_toile::message::ToileEvent::Interop(
                failed @ ambre_bus::interop::InteropAnswer::Failed(_),
            ),
        ] => {
            assert!(
                matches!(
                    failed,
                    ambre_bus::interop::InteropAnswer::Failed(ambre_bus::interop::InteropFailure {
                        error: ambre_bus::interop::InteropError::Stopped(
                            ambre_core::StopCause::ConverterRefused(
                                ambre_core::ConverterRefusal::NotFetched
                            )
                        ),
                        ..
                    })
                ),
                "the cause reaches the user: {failed:?}"
            );
        }
        other => panic!("expected one refusal, got {other:?}"),
    }
    sync_rx.try_iter().for_each(drop);
    state.handle_logic_command(export());
    assert!(matches!(
        sync_rx.try_recv(),
        Ok(SyncCommand::FetchConverter {
            family: ambre_core::ConverterFamily::Pdf
        })
    ));
}

/// A page pasted on a board, with `text` beside it.
fn pasted_page(document_id: Id<Document>, text: &str, html: &str) -> LogicCommand {
    LogicCommand::App {
        document_id,
        command: AppCommand::Toile(ToileCommand::PasteForeign {
            content: ambre_toile::message::ForeignPaste::Page {
                text: text.to_owned(),
                html: html.to_owned(),
            },
            at: kurbo::Point::ZERO,
            correlate: None,
        }),
    }
}

/// A page pasted on a board lands its plain text when its module
/// does not come, and the board says nothing went wrong.
#[test]
fn a_page_pasted_on_a_board_lands_its_text_when_its_module_does_not_come() {
    use ambre_toile::message::ToileEvent;
    let (mut state, ui_rx, _sync) = harness();
    let doc_id = live_toile(&mut state, Role::Editor);
    ui_rx.try_iter().for_each(drop);
    state.handle_logic_command(pasted_page(doc_id, "plain", "<p>page</p>"));
    assert!(toile_answers(&ui_rx).is_empty(), "the page waits");
    state.handle_logic_event(LogicEvent::ConverterRefused {
        family: ambre_core::ConverterFamily::Markup,
        cause: ambre_core::ConverterRefusal::NotFetched,
    });
    let answers = toile_answers(&ui_rx);
    assert!(
        answers
            .iter()
            .any(|a| matches!(a, ToileEvent::ElementCreated { .. })),
        "{answers:?}"
    );
    assert!(!answers.iter().any(|a| matches!(a, ToileEvent::Interop(_))));
}

/// A page with no plain text is read twice, for a picture and
/// then for its letters. The second read leaves with the first answer.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_page_with_no_text_beside_it_is_read_for_a_picture_then_for_its_letters() {
    use ambre_toile::message::ToileEvent;
    let (mut state, ui_rx, _sync) = harness();
    let mut thread = converter_thread(&mut state);
    let doc_id = live_toile(&mut state, Role::Editor);
    load_converter(&mut state, ambre_core::ConverterFamily::Markup);
    ui_rx.try_iter().for_each(drop);
    state.handle_logic_command(pasted_page(doc_id, "", "<p>only here</p>"));
    for landed in [false, true] {
        thread.serve();
        state.take_converted();
        let created = toile_answers(&ui_rx)
            .iter()
            .any(|a| matches!(a, ToileEvent::ElementCreated { .. }));
        assert_eq!(created, landed);
    }
}

/// Past the waiting limit, a command is told to try again rather than
/// held without bound.
#[test]
fn a_command_past_the_waiting_limit_is_told_to_try_again() {
    let (mut state, ui_rx, _sync) = harness();
    let doc_id = board_with_content(&mut state);
    ui_rx.try_iter().for_each(drop);
    for _ in 0..=crate::converting::WAITING_LIMIT.get() {
        state.handle_logic_command(LogicCommand::App {
            document_id: doc_id,
            command: AppCommand::Toile(ToileCommand::export(
                ambre_toile::message::ToileExport::Pdf,
            )),
        });
    }
    assert!(matches!(
        toile_answers(&ui_rx).as_slice(),
        [ambre_toile::message::ToileEvent::Interop(
            ambre_bus::interop::InteropAnswer::Failed(_)
        )]
    ));
}

/// A Trame CSV export waits for the converter like a deck export, and the
/// workbook writes its file through it.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_csv_export_converts_once_the_module_lands() {
    let (mut state, ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    let doc_id = live_trame(&mut state, Role::Editor);
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: set_cell("42"),
    });
    sync_rx.try_iter().for_each(drop);
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Trame(TrameCommand::export(
            ambre_trame::message::TrameExport::Csv {
                sheet_id: None,
                delimiter: None,
                range: None,
            },
        )),
    });
    assert!(matches!(
        sync_rx.try_recv(),
        Ok(SyncCommand::FetchConverter {
            family: ambre_core::ConverterFamily::Tables
        })
    ));
    ui_rx.try_iter().for_each(drop);
    load_converter(&mut state, ambre_core::ConverterFamily::Tables);
    // The write runs on the converter thread (`ARCH-123`).
    thread.serve();
    state.take_converted();
    let file = ui_rx.try_iter().find_map(|e| match e {
        UiEvent::Viewport {
            event:
                AppEvent::Trame(ambre_trame::message::TrameEvent::Interop(
                    ambre_bus::interop::InteropAnswer::ExportReady { file, .. },
                )),
            ..
        } => Some(file.data),
        _ => None,
    });
    assert_eq!(file.map(|d| d.as_bytes().to_vec()), Some(b"42\n".to_vec()));
}

/// A workbook of 100 labels down column A, with the shipped faces
/// delivered. A PDF export of it walks three pages of 39 rows at most.
#[cfg(not(target_arch = "wasm32"))]
fn printable_trame(state: &mut LogicState) -> Id<Document> {
    state.handle_logic_command(LogicCommand::LoadFonts {
        faces: shipped_faces(),
    });
    let doc_id = live_trame(state, Role::Editor);
    let cells = (0..100)
        .map(|r| {
            (
                ambre_trame::CellPos::new(Pos::<Row>::new(r), Pos::<Col>::new(0)),
                format!("r{r}"),
            )
        })
        .collect();
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Trame(TrameCommand::SetCellsBatch { cells }),
    });
    doc_id
}

/// The sheet export the File menu asks for.
#[cfg(not(target_arch = "wasm32"))]
fn sheet_pdf() -> AppCommand {
    AppCommand::Trame(TrameCommand::export(
        ambre_trame::message::TrameExport::Pdf(ambre_trame::message::PdfExport::default()),
    ))
}

/// The file of each `ExportReady` the UI received, draining the queue.
#[cfg(not(target_arch = "wasm32"))]
fn trame_files(ui_rx: &Receiver<UiEvent>) -> Vec<ambre_bus::interop::ExportedFile> {
    ui_rx
        .try_iter()
        .filter_map(|e| match e {
            UiEvent::Viewport {
                event:
                    AppEvent::Trame(ambre_trame::message::TrameEvent::Interop(
                        ambre_bus::interop::InteropAnswer::ExportReady { file, .. },
                    )),
                ..
            } => Some(file),
            _ => None,
        })
        .collect()
}

/// `PDF-002`, `ARCH-124`: the sheet export, routed. The command waits
/// on the PDF module, then each pass of the loop draws one page. The last
/// page leaves the write to the converter thread, and the Logic thread
/// never waits for it. The file comes back to the UI thread, and nothing
/// reaches Sync but the module fetch.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_sheet_pdf_export_answers_with_the_file_and_sends_no_delta() {
    let (mut state, ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    let doc_id = printable_trame(&mut state);
    sync_rx.try_iter().for_each(drop);
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: sheet_pdf(),
    });
    assert!(matches!(
        sync_rx.try_recv(),
        Ok(SyncCommand::FetchConverter {
            family: ambre_core::ConverterFamily::Pdf
        })
    ));
    ui_rx.try_iter().for_each(drop);
    load_converter(&mut state, ambre_core::ConverterFamily::Pdf);
    let mut passes = 0;
    while state.has_pending_work() {
        assert!(trame_files(&ui_rx).is_empty(), "a page is still owed");
        state.resume_import(doc_id);
        passes += 1;
    }
    assert_eq!(passes, 3, "one pass per page");
    assert!(trame_files(&ui_rx).is_empty(), "the write is in flight");
    assert!(!state.offload.is_idle(), "the pages left for the thread");
    thread.serve();
    state.take_converted();
    let files = trame_files(&ui_rx);
    let [file] = files.as_slice() else {
        panic!("one file, got {}", files.len());
    };
    assert_eq!(file.filename.as_str(), "Sheet1.pdf");
    assert!(file.data.as_bytes().starts_with(b"%PDF-"), "a PDF header");
    assert!(sync_rx.try_recv().is_err(), "the export sent a delta");
}

/// A scroll is served between two pages and leaves the export
/// running. An edit lands the export whole first, so the write of the
/// file leaves for the converter thread as the edit is applied.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_edit_lands_a_running_sheet_export_first() {
    let (mut state, ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    let doc_id = printable_trame(&mut state);
    load_converter(&mut state, ambre_core::ConverterFamily::Pdf);
    sync_rx.try_iter().for_each(drop);
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: sheet_pdf(),
    });
    state.resume_import(doc_id);
    ui_rx.try_iter().for_each(drop);
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Trame(TrameCommand::ScrollViewport {
            version: ambre_core::Seq::ZERO,
            row_start: Pos::<Row>::new(0),
            row_end: Pos::<Row>::new(30),
            col_start: Pos::<Col>::new(0),
            col_end: Pos::<Col>::new(5),
        }),
    });
    assert!(state.has_pending_work(), "a scroll lets the export run");
    assert!(trame_files(&ui_rx).is_empty());
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: set_cell("edited"),
    });
    let printing = match &state.docs.get(&doc_id).expect("a live document").state {
        DocState::Trame(trame) => trame.is_printing(),
        other => panic!("the registry holds {other:?}"),
    };
    assert!(!printing, "the edit landed the export");
    assert!(!state.offload.is_idle(), "the write left first");
    thread.serve();
    state.take_converted();
    assert_eq!(trame_files(&ui_rx).len(), 1);
}

/// Each family loads its own module and holds its own queue. A CSV export
/// runs once the tables module lands. A deck export of the same session
/// still waits on the PDF module.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn each_family_waits_on_its_own_module() {
    let (mut state, ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    let deck = board_with_content(&mut state);
    let book = live_trame(&mut state, Role::Editor);
    state.handle_logic_command(LogicCommand::App {
        document_id: book,
        command: set_cell("42"),
    });
    sync_rx.try_iter().for_each(drop);
    ui_rx.try_iter().for_each(drop);
    state.handle_logic_command(LogicCommand::App {
        document_id: deck,
        command: AppCommand::Toile(ToileCommand::export(ambre_toile::message::ToileExport::Pdf)),
    });
    state.handle_logic_command(LogicCommand::App {
        document_id: book,
        command: AppCommand::Trame(TrameCommand::export(
            ambre_trame::message::TrameExport::Csv {
                sheet_id: None,
                delimiter: None,
                range: None,
            },
        )),
    });
    let asked: Vec<SyncCommand> = sync_rx.try_iter().collect();
    assert!(
        matches!(
            asked.as_slice(),
            [
                SyncCommand::FetchConverter {
                    family: ambre_core::ConverterFamily::Pdf
                },
                SyncCommand::FetchConverter {
                    family: ambre_core::ConverterFamily::Tables
                }
            ]
        ),
        "one fetch per family: {asked:?}"
    );
    load_converter(&mut state, ambre_core::ConverterFamily::Tables);
    thread.serve();
    state.take_converted();
    let answered: Vec<UiEvent> = ui_rx.try_iter().collect();
    assert!(answered.iter().any(|e| matches!(
        e,
        UiEvent::Viewport {
            event: AppEvent::Trame(ambre_trame::message::TrameEvent::Interop(
                ambre_bus::interop::InteropAnswer::ExportReady { .. }
            )),
            ..
        }
    )));
    assert!(
        !answered.iter().any(|e| matches!(
            e,
            UiEvent::Viewport {
                event: AppEvent::Toile(_),
                ..
            }
        )),
        "the deck still waits on its own module"
    );
    // A refusal of one family answers that family alone.
    state.handle_logic_event(LogicEvent::ConverterRefused {
        family: ambre_core::ConverterFamily::Pdf,
        cause: ambre_core::ConverterRefusal::NotFetched,
    });
    assert_eq!(toile_answers(&ui_rx).len(), 1);
    assert!(
        sync_rx.try_recv().is_err(),
        "the tables module stays loaded"
    );
}

/// A paste of HTML another application wrote waits on the markup module,
/// then lands formatted. A paste of Ambre's own bytes waits on nothing.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_html_paste_waits_on_the_markup_module_and_lands_formatted() {
    use ambre_prose::message::{ProseCommand, ProseEvent};
    let (mut state, ui, sync) = harness();
    let mut thread = converter_thread(&mut state);
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Prose);
    let block = match &state.docs.get(&document_id).expect("a live document").state {
        DocState::Prose(prose) => prose.root_blocks()[0],
        other => panic!("the registry opened {other:?}"),
    };
    sync.try_iter().for_each(drop);
    ui.try_iter().for_each(drop);
    let paste = || LogicCommand::App {
        document_id,
        command: AppCommand::Prose(ProseCommand::Paste {
            at: (block, Pos::<DocChar>::ZERO),
            over: None,
            text: "plain".to_owned(),
            html: Some("<h1>Title</h1>".to_owned()),
            payload: None,
            held: ambre_prose::message::HeldMarks::default(),
        }),
    };
    state.handle_logic_command(paste());
    assert!(matches!(
        sync.try_recv(),
        Ok(SyncCommand::FetchConverter {
            family: ambre_core::ConverterFamily::Markup
        })
    ));
    let text_of = |state: &LogicState| match &state.docs.get(&document_id).map(|d| &d.state) {
        Some(DocState::Prose(prose)) => prose.text_of(&block),
        _ => None,
    };
    assert_eq!(text_of(&state).as_deref(), Some(""), "the paste waits");
    load_converter(&mut state, ambre_core::ConverterFamily::Markup);
    thread.serve();
    state.take_converted();
    assert_eq!(text_of(&state).as_deref(), Some("Title"));
    assert!(ui.try_iter().any(|e| matches!(
        e,
        UiEvent::Viewport {
            event: AppEvent::Prose(ProseEvent::DocUpdated { .. }),
            ..
        }
    )));
}

/// `ARCH-130`: the HTML half of a paste reads on the converter thread.
/// The command returns with the read in flight and the document
/// untouched, and the paste lands formatted once the thread served it.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_html_paste_calls_its_module_on_the_converter_thread() {
    use ambre_prose::message::ProseCommand;
    let (mut state, _ui, sync) = harness();
    let mut thread = converter_thread(&mut state);
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Prose);
    let block = match &state.docs.get(&document_id).expect("a live document").state {
        DocState::Prose(prose) => prose.root_blocks()[0],
        other => panic!("the registry opened {other:?}"),
    };
    load_converter(&mut state, ambre_core::ConverterFamily::Markup);
    sync.try_iter().for_each(drop);
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Prose(ProseCommand::Paste {
            at: (block, Pos::<DocChar>::ZERO),
            over: None,
            text: "plain".to_owned(),
            html: Some("<h1>Title</h1>".to_owned()),
            payload: None,
            held: ambre_prose::message::HeldMarks::default(),
        }),
    });
    let text_of = |state: &LogicState| match &state.docs.get(&document_id).map(|d| &d.state) {
        Some(DocState::Prose(prose)) => prose.text_of(&block),
        _ => None,
    };
    assert!(!state.offload.is_idle(), "the read left for the thread");
    assert_eq!(
        text_of(&state).as_deref(),
        Some(""),
        "the document is untouched while the read is in flight"
    );
    assert!(
        !sync
            .try_iter()
            .any(|c| matches!(c, SyncCommand::SendUpdate { .. })),
        "no delta leaves before the answer"
    );
    thread.serve();
    state.take_converted();
    assert_eq!(
        text_of(&state).as_deref(),
        Some("Title"),
        "the answer lands"
    );
}

/// A paste whose markup module could not load lands its plain text: the
/// user loses the formatting and keeps the words.
#[test]
fn a_paste_whose_markup_module_fails_lands_its_plain_text() {
    use ambre_prose::message::ProseCommand;
    let (mut state, _ui, sync) = harness();
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Prose);
    let block = match &state.docs.get(&document_id).expect("a live document").state {
        DocState::Prose(prose) => prose.root_blocks()[0],
        other => panic!("the registry opened {other:?}"),
    };
    sync.try_iter().for_each(drop);
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Prose(ProseCommand::Paste {
            at: (block, Pos::<DocChar>::ZERO),
            over: None,
            text: "plain".to_owned(),
            html: Some("<h1>Title</h1>".to_owned()),
            payload: None,
            held: ambre_prose::message::HeldMarks::default(),
        }),
    });
    state.handle_logic_event(LogicEvent::ConverterRefused {
        family: ambre_core::ConverterFamily::Markup,
        cause: ambre_core::ConverterRefusal::NotFetched,
    });
    let text = match &state.docs.get(&document_id).map(|d| &d.state) {
        Some(DocState::Prose(prose)) => prose.text_of(&block),
        _ => None,
    };
    assert_eq!(text.as_deref(), Some("plain"));
}

/// A WebP drop waits on the images module, which decodes the picture; a
/// PNG drop is read in place and fetches nothing.
// The lossless encoder that writes the fixture is a host dev-dependency.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_webp_picture_waits_on_the_images_module() {
    let (mut state, _ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    let doc_id = board_with_content(&mut state);
    sync_rx.try_iter().for_each(drop);
    let mut bytes = Vec::new();
    image_webp::WebPEncoder::new(&mut bytes)
        .encode(&[1, 2, 3].repeat(9), 3, 3, image_webp::ColorType::Rgb8)
        .expect("the lossless encoder writes a picture");
    state.handle_logic_command(picture_drop(doc_id, "image/webp", bytes));
    assert!(matches!(
        sync_rx.try_recv(),
        Ok(SyncCommand::FetchConverter {
            family: ambre_core::ConverterFamily::Images
        })
    ));
    load_converter(&mut state, ambre_core::ConverterFamily::Images);
    // The decode runs on the converter thread (`ARCH-129`), then the one of
    // the thumbnail.
    for _ in 0..2 {
        thread.serve();
        state.take_converted();
    }
    assert!(uploads(&sync_rx), "the decoded picture uploads its blob");
}

/// A JPEG of `width` by `height`, written by the encoder of the `image`
/// crate at test time.
#[cfg(not(target_arch = "wasm32"))]
fn jpeg_bytes(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut bytes)
        .encode_image(&image::RgbImage::from_pixel(
            width,
            height,
            image::Rgb([1, 2, 3]),
        ))
        .expect("a JPEG encodes");
    bytes
}

/// A drop of the picture `bytes` on `doc_id`, at the origin.
#[cfg(not(target_arch = "wasm32"))]
fn picture_drop(doc_id: Id<Document>, mime: &str, bytes: Vec<u8>) -> LogicCommand {
    LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Toile(ToileCommand::import(
            ambre_toile::message::ToileImportFormat::Image(ambre_core::MediaType::from(mime)),
            ambre_core::Payload::<ambre_client_core::FileBytes>::new(bytes),
            kurbo::Point::ZERO,
        )),
    }
}

/// A JPEG drop on `doc_id`, at the origin.
#[cfg(not(target_arch = "wasm32"))]
fn jpeg_drop(doc_id: Id<Document>) -> LogicCommand {
    picture_drop(doc_id, "image/jpeg", jpeg_bytes(40, 20))
}

/// A converter thread linked to `state`, served by hand.
#[cfg(not(target_arch = "wasm32"))]
fn converter_thread(state: &mut LogicState) -> crate::converter_thread::ConverterThread {
    let (link, ends) = crate::converter_thread::converter_channels(&Doorbell::new());
    state.offload = crate::converter_thread::Offload::over(link);
    crate::converter_thread::ConverterThread::new(ends).0
}

/// Whether `sync` received an upload.
#[cfg(not(target_arch = "wasm32"))]
fn uploads(sync_rx: &Receiver<SyncCommand>) -> bool {
    sync_rx.try_iter().any(|c| {
        matches!(
            c,
            SyncCommand::Rest {
                cmd: RestCommand::UploadMedia { .. },
                ..
            }
        )
    })
}

/// `ARCH-097`, `ARCH-098`: a JPEG drop asks for the images module once,
/// and its decode runs on the converter thread. The Logic thread hands
/// the job over and returns: nothing lands until the thread answers, and
/// the next pass lands it.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_jpeg_decodes_on_the_converter_thread_and_the_logic_thread_never_waits() {
    let (mut state, _ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    let doc_id = board_with_content(&mut state);
    sync_rx.try_iter().for_each(drop);
    state.handle_logic_command(jpeg_drop(doc_id));
    assert!(matches!(
        sync_rx.try_recv(),
        Ok(SyncCommand::FetchConverter {
            family: ambre_core::ConverterFamily::Images
        })
    ));
    load_converter(&mut state, ambre_core::ConverterFamily::Images);
    state.take_converted();
    assert!(!uploads(&sync_rx), "the drop waits on the converter thread");
    // A second drop asks for no module: the thread holds it.
    state.handle_logic_command(jpeg_drop(doc_id));
    assert!(
        !sync_rx
            .try_iter()
            .any(|c| matches!(c, SyncCommand::FetchConverter { .. })),
        "the module is asked once"
    );
    thread.serve();
    assert!(
        state.offload.has_answers(),
        "the answers ring the Logic thread"
    );
    state.take_converted();
    let uploaded = sync_rx
        .try_iter()
        .filter(|c| {
            matches!(
                c,
                SyncCommand::Rest {
                    cmd: RestCommand::UploadMedia { .. },
                    ..
                }
            )
        })
        .count();
    assert_eq!(uploaded, 2, "each picture lands once its thumbnail does");
}

/// `ARCH-116`: a PNG dropped on a board decodes on the converter thread too.
/// Nothing lands before its answer, and offline on a first use the user is
/// told why.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_png_dropped_on_a_board_decodes_on_the_converter_thread() {
    let (mut state, ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    let doc_id = board_with_content(&mut state);
    sync_rx.try_iter().for_each(drop);
    ui_rx.try_iter().for_each(drop);
    let png = || picture_drop(doc_id, "image/png", solid_png(8, 8));
    state.handle_logic_command(png());
    state.handle_logic_event(LogicEvent::ConverterRefused {
        family: ambre_core::ConverterFamily::Images,
        cause: ambre_core::ConverterRefusal::NotFetched,
    });
    assert!(toile_answers(&ui_rx).into_iter().any(|a| matches!(
        a,
        ambre_toile::message::ToileEvent::Interop(ambre_bus::interop::InteropAnswer::Failed(_))
    )));
    assert!(!uploads(&sync_rx));
    state.handle_logic_command(png());
    load_converter(&mut state, ambre_core::ConverterFamily::Images);
    state.take_converted();
    assert!(!uploads(&sync_rx), "the drop waits on the converter thread");
    thread.serve();
    state.take_converted();
    assert!(
        uploads(&sync_rx),
        "the picture lands once its thumbnail does"
    );
}

/// The PNG export of `scope`, sent to `doc_id` as the File menu sends it.
#[cfg(all(feature = "toile-pdf", not(target_arch = "wasm32")))]
fn png_export(doc_id: Id<Document>, scope: ambre_toile::message::PngScope) -> LogicCommand {
    LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Toile(ToileCommand::export(
            ambre_toile::message::ToileExport::Png(scope),
        )),
    }
}

/// The PNG export records
/// its page on this thread and hands the raster to the converter thread.
/// The command returns with the job in flight and nothing answered. The
/// Logic thread never waits for a pixel. The UI thread receives the file
/// alone, once the thread answers. No delta leaves for a peer.
#[cfg(all(feature = "toile-pdf", not(target_arch = "wasm32")))]
#[test]
fn a_png_export_rasterizes_on_the_converter_thread_and_the_logic_thread_never_waits() {
    let (mut state, ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    state.handle_logic_command(LogicCommand::LoadFonts { faces: Vec::new() });
    let doc_id = board_with_content(&mut state);
    load_converter(&mut state, ambre_core::ConverterFamily::Pdf);
    ui_rx.try_iter().for_each(drop);
    sync_rx.try_iter().for_each(drop);
    state.handle_logic_command(png_export(doc_id, ambre_toile::message::PngScope::Board));
    state.take_converted();
    assert!(
        toile_answers(&ui_rx).is_empty(),
        "nothing answers before the converter thread runs the job"
    );
    thread.serve();
    assert!(
        state.offload.has_answers(),
        "the answer rings the Logic thread"
    );
    state.take_converted();
    match toile_answers(&ui_rx).as_slice() {
        [
            ambre_toile::message::ToileEvent::Interop(
                ambre_bus::interop::InteropAnswer::ExportReady { file, .. },
            ),
        ] => {
            assert_eq!(file.filename.as_str(), "board.png");
            assert!(file.data.as_bytes().starts_with(b"\x89PNG"), "a PNG header");
        }
        other => panic!("expected the file alone, got {other:?}"),
    }
    assert!(
        sync_rx.try_recv().is_err(),
        "the export sent something to Sync"
    );
}

/// A PNG export with nothing to draw answers at once with
/// the reason, and hands the converter thread no job.
#[cfg(all(feature = "toile-pdf", not(target_arch = "wasm32")))]
#[test]
fn a_png_export_of_an_empty_board_answers_with_a_reason_and_no_job() {
    let (mut state, ui_rx, _sync_rx) = harness();
    let _thread = converter_thread(&mut state);
    state.handle_logic_command(LogicCommand::LoadFonts { faces: Vec::new() });
    let doc_id = live_toile(&mut state, Role::Owner);
    ui_rx.try_iter().for_each(drop);
    state.handle_logic_command(png_export(doc_id, ambre_toile::message::PngScope::Board));
    assert!(matches!(
        toile_answers(&ui_rx).as_slice(),
        [ambre_toile::message::ToileEvent::Interop(
            ambre_bus::interop::InteropAnswer::Failed(_)
        )]
    ));
    assert!(!state.offload.has_answers());
    assert!(state.offload.release().is_empty());
}

/// A picture of each slide of a board is recorded here and rasterized
/// on the converter thread, one job a frame. Each answers the UI thread as a
/// `SlidePicture` of its frame, and no delta leaves for a peer.
#[cfg(all(feature = "toile-pdf", not(target_arch = "wasm32")))]
#[test]
fn the_pictures_of_the_slides_rasterize_on_the_converter_thread() {
    use ambre_toile::message::{SlidePictureSize, ToileEvent};
    let (mut state, ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    state.handle_logic_command(LogicCommand::LoadFonts { faces: Vec::new() });
    let doc_id = live_toile(&mut state, Role::Owner);
    let toile = |state: &mut LogicState, command: ToileCommand| {
        state.handle_logic_command(LogicCommand::App {
            document_id: doc_id,
            command: AppCommand::Toile(command),
        });
    };
    toile(
        &mut state,
        ToileCommand::CreateElement {
            kind: ambre_toile::logic::document::values::ElementKind::Frame,
            at: kurbo::Point::new(0.0, 0.0),
            size: kurbo::Size::new(160.0, 90.0),
            content: ambre_toile::message::InitContent::None,
            fill: None,
            correlate: None,
        },
    );
    load_converter(&mut state, ambre_core::ConverterFamily::Pdf);
    ui_rx.try_iter().for_each(drop);
    toile(&mut state, ToileCommand::ReadDeck);
    let frames: Vec<_> = toile_answers(&ui_rx)
        .into_iter()
        .find_map(|e| match e {
            ToileEvent::DeckData(deck) => Some(deck.show.into_iter().map(|row| row.id)),
            _ => None,
        })
        .expect("the deck answers")
        .collect();
    assert_eq!(frames.len(), 1, "the board holds one frame");
    sync_rx.try_iter().for_each(drop);
    toile(
        &mut state,
        ToileCommand::PictureSlides {
            frames: frames.clone(),
            size: SlidePictureSize::Thumb,
            theme: ambre_toile::message::PageTheme::Dark,
        },
    );
    state.take_converted();
    assert!(
        toile_answers(&ui_rx).is_empty(),
        "nothing answers before the converter thread runs the job"
    );
    thread.serve();
    state.take_converted();
    match toile_answers(&ui_rx).as_slice() {
        [
            ToileEvent::SlidePicture {
                frame,
                size,
                theme,
                png,
            },
        ] => {
            assert_eq!(frame, &frames[0]);
            assert_eq!(*size, SlidePictureSize::Thumb);
            assert_eq!(
                *theme,
                ambre_toile::message::PageTheme::Dark,
                "the theme asked"
            );
            assert!(png.as_bytes().starts_with(b"\x89PNG"), "a PNG header");
        }
        other => panic!("expected the picture alone, got {other:?}"),
    }
    assert!(
        sync_rx.try_recv().is_err(),
        "a picture sent something to Sync"
    );
}

/// The Prose events the UI received, in order, draining the queue.
#[cfg(not(target_arch = "wasm32"))]
fn prose_answers(ui: &Receiver<UiEvent>) -> Vec<ambre_prose::message::ProseEvent> {
    ui.try_iter()
        .filter_map(|e| match e {
            UiEvent::Viewport {
                event: AppEvent::Prose(event),
                ..
            } => Some(event),
            _ => None,
        })
        .collect()
}

/// `ARCH-122`: a Prose import and a Markdown export each call their
/// module on the converter thread. The command returns with the job in
/// flight and the document untouched. The answer lands the import, then
/// the file, each on the pass after the thread served it.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_prose_import_and_export_call_their_module_on_the_converter_thread() {
    use ambre_bus::interop::{InteropAnswer, InteropRequest};
    use ambre_prose::message::{
        ExportFormat, ImportFormat, ProseCommand, ProseEvent, ProseImport, TimeZone,
    };
    let (mut state, ui, sync) = harness();
    let mut thread = converter_thread(&mut state);
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Prose);
    load_converter(&mut state, ambre_core::ConverterFamily::Markup);
    let blocks = |state: &LogicState| match &state.docs[&document_id].state {
        DocState::Prose(prose) => prose
            .root_blocks()
            .iter()
            .filter_map(|block| prose.text_of(block))
            .collect::<Vec<_>>(),
        other => panic!("the registry opened {other:?}"),
    };
    let before = blocks(&state);
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Prose(ProseCommand::Interop(InteropRequest::Import(ProseImport {
            format: ImportFormat::Markdown,
            data: ambre_core::Payload::new(b"# Read off the Logic thread\n".to_vec()),
            now: ambre_core::Instant::new(1_800_000_000_000),
            zone: TimeZone::UTC,
        }))),
    });
    state.answer_pass();
    assert_eq!(blocks(&state), before, "the read is in flight");
    assert!(!state.offload.is_idle(), "the read left for the thread");
    ui.try_iter().for_each(drop);
    thread.serve();
    state.take_converted();
    state.answer_pass();
    assert!(
        prose_answers(&ui).iter().any(|e| matches!(
            e,
            ProseEvent::Interop(InteropAnswer::ImportCompleted { .. })
        )),
        "the answer lands the import"
    );
    assert_eq!(blocks(&state), vec!["Read off the Logic thread".to_owned()]);
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Prose(ProseCommand::Interop(InteropRequest::Export(
            ExportFormat::Markdown,
        ))),
    });
    state.answer_pass();
    assert!(
        !prose_answers(&ui)
            .iter()
            .any(|e| matches!(e, ProseEvent::Interop(InteropAnswer::ExportReady { .. }))),
        "the write is in flight"
    );
    thread.serve();
    state.take_converted();
    let file = prose_answers(&ui).into_iter().find_map(|e| match e {
        ProseEvent::Interop(InteropAnswer::ExportReady { file, .. }) => Some(file),
        _ => None,
    });
    let file = file.expect("the answer hands the file over");
    assert!(
        file.data
            .as_bytes()
            .starts_with(b"# Read off the Logic thread")
    );
    assert!(
        !sync
            .try_iter()
            .any(|c| matches!(c, SyncCommand::FetchConverter { .. })),
        "the thread was handed the module the Logic thread held"
    );
}

/// The Trame events the UI received, in order, draining the queue.
#[cfg(not(target_arch = "wasm32"))]
fn trame_answers(ui: &Receiver<UiEvent>) -> Vec<ambre_trame::message::TrameEvent> {
    ui.try_iter()
        .filter_map(|e| match e {
            UiEvent::Viewport {
                event: AppEvent::Trame(event),
                ..
            } => Some(event),
            _ => None,
        })
        .collect()
}

/// `ARCH-123`: a CSV import and an Excel export of a workbook each call
/// their module on the converter thread. The command returns with the
/// job in flight and the workbook untouched. The answer lands the
/// import, then the file, each once the thread served it.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_workbook_import_and_export_call_their_module_on_the_converter_thread() {
    use ambre_bus::interop::{InteropAnswer, InteropRequest};
    use ambre_trame::message::{TrameEvent, TrameExport};
    let (mut state, ui, sync) = harness();
    let mut thread = converter_thread(&mut state);
    let document_id = live_trame(&mut state, Role::Editor);
    load_converter(&mut state, ambre_core::ConverterFamily::Tables);
    load_converter(&mut state, ambre_core::ConverterFamily::Office);
    sync.try_iter().for_each(drop);
    ui.try_iter().for_each(drop);
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Trame(TrameCommand::import_csv(ambre_trame::message::CsvImport {
            data: ambre_core::Payload::new(b"Read off the Logic thread\n".to_vec()),
            delimiter: None,
            header: ambre_trame::message::HeaderRow::Absent,
            target_sheet_id: None,
            start_row: Pos::<Row>::new(0),
            start_col: Pos::<Col>::new(0),
        })),
    });
    state.answer_pass();
    assert!(!state.offload.is_idle(), "the read left for the thread");
    assert!(
        !sync
            .try_iter()
            .any(|c| matches!(c, SyncCommand::SendUpdate { .. })),
        "the workbook is untouched while the read is in flight"
    );
    assert!(
        !trame_answers(&ui).iter().any(|e| matches!(
            e,
            TrameEvent::Interop(InteropAnswer::ImportCompleted { .. })
        )),
        "nothing lands before the answer"
    );
    thread.serve();
    state.take_converted();
    state.answer_pass();
    assert!(
        trame_answers(&ui).iter().any(|e| matches!(
            e,
            TrameEvent::Interop(InteropAnswer::ImportCompleted { .. })
        )),
        "the answer lands the import"
    );
    assert!(
        sync.try_iter()
            .any(|c| matches!(c, SyncCommand::SendUpdate { .. })),
        "the import reaches the peers"
    );
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Trame(TrameCommand::Interop(InteropRequest::Export(
            TrameExport::Xlsx,
        ))),
    });
    state.answer_pass();
    assert!(
        !trame_answers(&ui)
            .iter()
            .any(|e| matches!(e, TrameEvent::Interop(InteropAnswer::ExportReady { .. }))),
        "the write is in flight"
    );
    thread.serve();
    state.take_converted();
    let file = trame_answers(&ui).into_iter().find_map(|e| match e {
        TrameEvent::Interop(InteropAnswer::ExportReady { file, .. }) => Some(file),
        _ => None,
    });
    let file = file.expect("the answer hands the file over");
    let read = ambre_xlsx::read(&ambre_core::Payload::new(file.data.as_bytes().to_vec()))
        .expect("the file reads back");
    assert!(
        read.workbook
            .sheets
            .iter()
            .any(|sheet| sheet.cells.iter().any(|cell| matches!(
                &cell.content,
                ambre_xlsx::model::Content::Value(ambre_xlsx::model::Value::Text(t))
                    if t == "Read off the Logic thread"
            ))),
        "the file holds the imported cell"
    );
    assert!(
        !sync
            .try_iter()
            .any(|c| matches!(c, SyncCommand::FetchConverter { .. })),
        "the thread was handed the modules the Logic thread held"
    );
}

/// `ARCH-100`: a converter thread that is gone fails each job as a module
/// that did not load. Nothing is fatal: the board is told, and the UI
/// hears no fatal event.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_converter_thread_gone_fails_each_job_and_nothing_is_fatal() {
    let (mut state, ui_rx, sync_rx) = harness();
    drop(converter_thread(&mut state));
    let doc_id = board_with_content(&mut state);
    load_converter(&mut state, ambre_core::ConverterFamily::Images);
    ui_rx.try_iter().for_each(drop);
    state.handle_logic_command(jpeg_drop(doc_id));
    state.take_converted();
    let told = toile_answers(&ui_rx);
    assert!(
        told.iter().any(|a| matches!(
            a,
            ambre_toile::message::ToileEvent::Interop(ambre_bus::interop::InteropAnswer::Failed(_))
        )),
        "the board is told: {told:?}"
    );
    assert!(!uploads(&sync_rx));
    assert!(
        !ui_rx
            .try_iter()
            .any(|e| matches!(e, UiEvent::FatalError { .. })),
        "a lost converter thread is no fatal error"
    );
}

/// `ARCH-100`: a thread lost while a job runs fails that job at the next
/// pass, so no picture waits for ever.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_converter_thread_lost_mid_job_fails_it_at_the_next_pass() {
    let (mut state, ui_rx, _sync_rx) = harness();
    let thread = converter_thread(&mut state);
    let doc_id = board_with_content(&mut state);
    load_converter(&mut state, ambre_core::ConverterFamily::Images);
    ui_rx.try_iter().for_each(drop);
    state.handle_logic_command(jpeg_drop(doc_id));
    assert!(toile_answers(&ui_rx).is_empty(), "the job is in flight");
    drop(thread);
    state.take_converted();
    assert!(toile_answers(&ui_rx).iter().any(|a| matches!(
        a,
        ambre_toile::message::ToileEvent::Interop(ambre_bus::interop::InteropAnswer::Failed(_))
    )));
}

/// `ARCH-108`: a thread that never answers fails its job at the deadline,
/// and the board is told. The next drop runs on the thread spawned after
/// it, which takes the module again from the Logic thread, and lands.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_thread_past_its_deadline_fails_the_job_and_the_next_thread_lands_the_next() {
    let (mut state, ui_rx, sync_rx) = harness();
    let (link, _stuck) = crate::converter_thread::converter_channels(&Doorbell::new());
    let spawned = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = std::sync::Arc::clone(&spawned);
    let spawner = crate::converter_thread::ConverterSpawner::new(move || {
        let (link, ends) = crate::converter_thread::converter_channels(&Doorbell::new());
        kept.lock()
            .expect("the test holds the lock")
            .push(crate::converter_thread::ConverterThread::new(ends).0);
        Some(link)
    });
    state.offload = crate::converter_thread::Offload::over(link)
        .respawning(spawner)
        .with_deadline(ambre_core::TimeSpan::ZERO);
    let doc_id = board_with_content(&mut state);
    load_converter(&mut state, ambre_core::ConverterFamily::Images);
    ui_rx.try_iter().for_each(drop);
    sync_rx.try_iter().for_each(drop);
    state.handle_logic_command(jpeg_drop(doc_id));
    state.take_converted();
    assert!(toile_answers(&ui_rx).is_empty(), "the pass dates the job");
    state.take_converted();
    assert!(
        toile_answers(&ui_rx).iter().any(|a| matches!(
            a,
            ambre_toile::message::ToileEvent::Interop(ambre_bus::interop::InteropAnswer::Failed(_))
        )),
        "the job fails at its deadline"
    );
    state.handle_logic_command(jpeg_drop(doc_id));
    assert!(
        !sync_rx
            .try_iter()
            .any(|c| matches!(c, SyncCommand::FetchConverter { .. })),
        "the Logic thread holds the module, and asks Sync for none"
    );
    spawned
        .lock()
        .expect("the test holds the lock")
        .iter_mut()
        .for_each(crate::converter_thread::ConverterThread::serve);
    state.take_converted();
    assert!(uploads(&sync_rx), "the next drop lands on the next thread");
}

/// `ARCH-112`: a session that converts nothing spawns no converter
/// thread. The first JPEG drop spawns it while the images module is
/// still asked of the Sync worker, and the drop lands on it.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_first_drop_spawns_the_converter_thread_while_its_module_is_asked() {
    let (mut state, ui_rx, sync_rx) = harness();
    let spawned = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = std::sync::Arc::clone(&spawned);
    let spawner = crate::converter_thread::ConverterSpawner::new(move || {
        let (link, ends) = crate::converter_thread::converter_channels(&Doorbell::new());
        kept.lock()
            .expect("the test holds the lock")
            .push(crate::converter_thread::ConverterThread::new(ends).0);
        Some(link)
    });
    state.offload = crate::converter_thread::Offload::started(
        crate::converter_thread::ConverterThreads::on_demand(spawner),
    );
    let doc_id = board_with_content(&mut state);
    state.take_converted();
    assert!(
        spawned.lock().expect("the test holds the lock").is_empty(),
        "an edit and a pass spawn no thread"
    );
    ui_rx.try_iter().for_each(drop);
    sync_rx.try_iter().for_each(drop);
    state.handle_logic_command(jpeg_drop(doc_id));
    assert!(
        sync_rx
            .try_iter()
            .any(|c| matches!(c, SyncCommand::FetchConverter { .. })),
        "the module is asked"
    );
    assert_eq!(
        spawned.lock().expect("the test holds the lock").len(),
        1,
        "the thread starts before its module arrives"
    );
    load_converter(&mut state, ambre_core::ConverterFamily::Images);
    spawned
        .lock()
        .expect("the test holds the lock")
        .iter_mut()
        .for_each(crate::converter_thread::ConverterThread::serve);
    state.take_converted();
    assert!(uploads(&sync_rx), "the drop lands on the first thread");
    assert_eq!(spawned.lock().expect("the test holds the lock").len(), 1);
}

/// `ARCH-081`: offline on a first use, the images module
/// does not arrive. Each JPEG waiting on it fails with the reason, and the
/// next drop asks for the module again.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_refused_images_module_fails_each_waiting_jpeg_and_the_next_asks_again() {
    let (mut state, ui_rx, sync_rx) = harness();
    let _thread = converter_thread(&mut state);
    let doc_id = board_with_content(&mut state);
    sync_rx.try_iter().for_each(drop);
    ui_rx.try_iter().for_each(drop);
    state.handle_logic_command(jpeg_drop(doc_id));
    state.handle_logic_command(jpeg_drop(doc_id));
    assert_eq!(
        sync_rx
            .try_iter()
            .filter(|c| matches!(c, SyncCommand::FetchConverter { .. }))
            .count(),
        1
    );
    state.handle_logic_event(LogicEvent::ConverterRefused {
        family: ambre_core::ConverterFamily::Images,
        cause: ambre_core::ConverterRefusal::NotFetched,
    });
    let failed = toile_answers(&ui_rx)
        .into_iter()
        .filter(|a| {
            matches!(
                a,
                ambre_toile::message::ToileEvent::Interop(
                    ambre_bus::interop::InteropAnswer::Failed(_)
                )
            )
        })
        .count();
    assert_eq!(failed, 2, "each waiting drop is told");
    state.handle_logic_command(jpeg_drop(doc_id));
    assert!(matches!(
        sync_rx.try_recv(),
        Ok(SyncCommand::FetchConverter {
            family: ambre_core::ConverterFamily::Images
        })
    ));
}

/// An SVG drop waits on the images module, and the drawing lands once it
/// does.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_svg_import_waits_on_the_images_module() {
    let (mut state, ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    let doc_id = board_with_content(&mut state);
    sync_rx.try_iter().for_each(drop);
    ui_rx.try_iter().for_each(drop);
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><rect width="4" height="4"/></svg>"#;
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Toile(ToileCommand::import(
            ambre_toile::message::ToileImportFormat::Svg,
            ambre_core::Payload::<ambre_client_core::FileBytes>::new(svg.to_vec()),
            kurbo::Point::ZERO,
        )),
    });
    assert!(matches!(
        sync_rx.try_recv(),
        Ok(SyncCommand::FetchConverter {
            family: ambre_core::ConverterFamily::Images
        })
    ));
    assert!(toile_answers(&ui_rx).is_empty(), "the drop waits");
    load_converter(&mut state, ambre_core::ConverterFamily::Images);
    // The read runs on the converter thread (`ARCH-129`).
    thread.serve();
    state.take_converted();
    state.settle_import(doc_id);
    assert!(toile_answers(&ui_rx).iter().any(|a| matches!(
        a,
        ambre_toile::message::ToileEvent::Interop(
            ambre_bus::interop::InteropAnswer::ImportCompleted { .. }
        )
    )));
}

/// `ARCH-129`: an SVG import and a PowerPoint export of a board each call
/// their module on the converter thread. The command returns with the job
/// in flight and the board untouched. The answer lands the import, then
/// the file, each once the thread served it.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_board_import_and_export_call_their_module_on_the_converter_thread() {
    use ambre_bus::interop::InteropAnswer;
    use ambre_toile::message::ToileEvent;
    let (mut state, ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    let doc_id = live_toile(&mut state, Role::Editor);
    load_converter(&mut state, ambre_core::ConverterFamily::Images);
    load_converter(&mut state, ambre_core::ConverterFamily::Office);
    sync_rx.try_iter().for_each(drop);
    ui_rx.try_iter().for_each(drop);
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><rect width="4" height="4"/></svg>"#;
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Toile(ToileCommand::import(
            ambre_toile::message::ToileImportFormat::Svg,
            ambre_core::Payload::<ambre_client_core::FileBytes>::new(svg.to_vec()),
            kurbo::Point::ZERO,
        )),
    });
    assert!(!state.offload.is_idle(), "the read left for the thread");
    assert!(
        !sync_rx
            .try_iter()
            .any(|c| matches!(c, SyncCommand::SendUpdate { .. })),
        "the board is untouched while the read is in flight"
    );
    assert!(
        toile_answers(&ui_rx).is_empty(),
        "nothing lands before the answer"
    );
    thread.serve();
    state.take_converted();
    state.settle_import(doc_id);
    assert!(
        toile_answers(&ui_rx).iter().any(|a| matches!(
            a,
            ToileEvent::Interop(InteropAnswer::ImportCompleted { .. })
        )),
        "the answer lands the import"
    );
    let Some(DocState::Toile(board)) = state.docs.get(&doc_id).map(|d| &d.state) else {
        panic!("the board is open");
    };
    assert!(
        board.element_count() > ambre_core::Count::<ambre_core::Elements>::ZERO,
        "the answer writes the board"
    );
    state.handle_logic_command(LogicCommand::App {
        document_id: doc_id,
        command: AppCommand::Toile(ToileCommand::export(
            ambre_toile::message::ToileExport::Pptx,
        )),
    });
    assert!(
        !toile_answers(&ui_rx)
            .iter()
            .any(|a| matches!(a, ToileEvent::Interop(InteropAnswer::ExportReady { .. }))),
        "the write is in flight"
    );
    thread.serve();
    state.take_converted();
    let file = toile_answers(&ui_rx).into_iter().find_map(|a| match a {
        ToileEvent::Interop(InteropAnswer::ExportReady { file, .. }) => Some(file),
        _ => None,
    });
    let file = file.expect("the answer hands the file over");
    assert!(file.data.as_bytes().starts_with(b"PK"), "a zip package");
    assert!(
        !sync_rx
            .try_iter()
            .any(|c| matches!(c, SyncCommand::FetchConverter { .. })),
        "the thread was handed the modules the Logic thread held"
    );
}

/// A setup still owed reaches the UI as a setup to complete, and as
/// nothing else (`SYNC-134`).
#[test]
fn a_setup_owed_reaches_the_ui_as_a_setup() {
    let (mut state, ui, _sync) = harness();
    state.handle_logic_event(LogicEvent::SetupRequired);
    let told: Vec<UiEvent> = std::iter::from_fn(|| ui.try_recv().ok()).collect();
    assert!(matches!(told.as_slice(), [UiEvent::SetupRequired]));
}

/// A relay on a newer wire version reaches the UI as an update to
/// install, and as nothing else (`SYNC-137`).
#[test]
fn a_newer_relay_reaches_the_ui_as_an_update() {
    let (mut state, ui, _sync) = harness();
    state.handle_logic_event(LogicEvent::UpdateRequired);
    let told: Vec<UiEvent> = std::iter::from_fn(|| ui.try_recv().ok()).collect();
    assert!(matches!(told.as_slice(), [UiEvent::UpdateRequired]));
}

/// A plain document that could not open reaches the UI as a failed open
/// naming it, and as no authentication error (`BUS-030`).
#[test]
fn a_failed_open_reaches_the_ui_naming_its_document() {
    let (mut state, ui, _sync) = harness();
    let failed = Id::<Document>::mint();
    state.handle_logic_event(LogicEvent::DocumentOpenFailed {
        document_id: failed,
        cause: ambre_bus::OpenFailure::Transient,
    });
    let told: Vec<UiEvent> = std::iter::from_fn(|| ui.try_recv().ok()).collect();
    assert!(
        matches!(
            told.as_slice(),
            [UiEvent::DocumentOpenFailed { document_id, .. }] if *document_id == failed
        ),
        "the failed open was told as {told:?}"
    );
}

/// `SETTINGS-071`: Add to dictionary writes the word into
/// the reader's settings, and clears it in every open document, an English
/// and a French one alike. No command to Sync names the word in the clear.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn add_to_dictionary_writes_the_word_into_the_settings_and_clears_every_document() {
    use ambre_prose::message::{DocChar, ProseCommand, ProseEvent};
    let (mut state, ui, sync) = harness();
    let mut thread = converter_thread(&mut state);
    let mut opened = Vec::new();
    for (locale, family) in [
        ("en", ambre_core::ConverterFamily::SpellEn),
        ("fr", ambre_core::ConverterFamily::SpellFr),
    ] {
        let document_id = Id::<Document>::mint();
        state.open_with_identity(document_id, DocType::Prose);
        state.answer_pass();
        let block = match &state.docs.get(&document_id).expect("a live document").state {
            DocState::Prose(prose) => prose.root_blocks()[0],
            other => panic!("the registry opened {other:?}"),
        };
        for command in [
            ProseCommand::SetDocumentLocale {
                locale: ambre_client_core::DocumentLocale::parse(locale).expect("a tag"),
            },
            ProseCommand::InsertText {
                block_id: block,
                pos: ambre_core::index::Pos::<DocChar>::ZERO,
                text: "zorglub".to_owned(),
            },
        ] {
            state.handle_logic_command(LogicCommand::App {
                document_id,
                command: AppCommand::Prose(command),
            });
        }
        state.answer_pass();
        state.handle_logic_event(LogicEvent::ConverterFetched {
            family,
            module: ambre_core::Payload::new(Vec::new()),
        });
        thread.serve();
        state.take_converted();
        state.answer_pass();
        opened.push((document_id, block));
    }
    let underlined: Vec<_> = ui
        .try_iter()
        .filter_map(|event| match event {
            UiEvent::Viewport {
                event: AppEvent::Prose(ProseEvent::Misspelled { block_id, ranges }),
                ..
            } => Some((block_id, ranges.len())),
            _ => None,
        })
        .collect();
    for (_, block) in &opened {
        assert!(
            underlined.contains(&(*block, 1)),
            "each document underlines it"
        );
    }
    let _: Vec<SyncCommand> = sync.try_iter().collect();

    let (document_id, block) = opened[0];
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Prose(ProseCommand::Spelling(
            ambre_prose::message::SpellingCommand::AddToDictionary {
                block_id: block,
                range: ambre_core::index::Span::<DocChar>::from_usize_range(0..7),
            },
        )),
    });
    thread.serve();
    state.take_converted();
    state.answer_pass();
    let cleared: Vec<_> = ui
        .try_iter()
        .filter_map(|event| match event {
            UiEvent::Viewport {
                event: AppEvent::Prose(ProseEvent::Misspelled { block_id, ranges }),
                ..
            } if ranges.is_empty() => Some(block_id),
            _ => None,
        })
        .collect();
    for (_, block) in &opened {
        assert!(cleared.contains(block), "each document clears it");
    }
    let word =
        ambre_core::Validated::<ambre_client_core::SpellWord>::parse("zorglub").expect("a word");
    assert!(
        state
            .held_settings
            .iter()
            .any(|change| *change == ambre_client_core::SettingChange::DictionaryAdd(word.clone())),
        "the word waits for the settings document"
    );
    for cmd in sync.try_iter() {
        assert!(
            !format!("{cmd:?}").contains("zorglub"),
            "no command to Sync names the word"
        );
    }
}

/// `PROFILE-003`: the picture of an avatar the page hands over decodes on the
/// converter thread, and the view gets its face masked to a circle. A file
/// that is no square avatar answers no face at once, and fetches nothing.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_avatar_picture_answers_the_view_with_its_face() {
    let (mut state, ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    let (user_id, avatar) = (Id::<ambre_core::id::User>::mint(), Id::mint());
    let decode = |bytes: Vec<u8>| LogicCommand::DecodeFace {
        user_id,
        avatar,
        picture: ambre_core::Payload::new(bytes),
    };
    state.handle_logic_command(decode(jpeg_bytes(256, 128)));
    assert!(matches!(
        ui_rx.try_recv(),
        Ok(UiEvent::Face { user_id: u, face: None }) if u == user_id
    ));
    assert!(sync_rx.try_recv().is_err(), "no module is fetched for it");
    state.handle_logic_command(decode(jpeg_bytes(256, 256)));
    assert!(matches!(
        sync_rx.try_recv(),
        Ok(SyncCommand::FetchConverter {
            family: ambre_core::ConverterFamily::Images
        })
    ));
    load_converter(&mut state, ambre_core::ConverterFamily::Images);
    thread.serve();
    state.take_converted();
    let face = ui_rx.try_iter().find_map(|ev| match ev {
        UiEvent::Face { user_id: u, face } if u == user_id => face,
        _ => None,
    });
    let face = face.unwrap_or_else(|| panic!("the view gets the face"));
    assert_eq!(face.avatar, avatar);
    assert_eq!(
        face.size,
        ambre_core::Size::new(crate::faces::FACE_EDGE, crate::faces::FACE_EDGE)
    );
    assert_eq!(face.pixels.as_bytes().get(3), Some(&0), "a corner is clear");
}

/// The media requests `sync` received, draining the queue.
#[cfg(not(target_arch = "wasm32"))]
fn media_asked(
    sync: &Receiver<SyncCommand>,
) -> Vec<(ambre_core::Seq<ambre_bus::Request>, RestCommand)> {
    let asked = sync.try_iter().filter_map(|command| match command {
        SyncCommand::Rest { id, cmd } => Some((id, cmd)),
        _ => None,
    });
    asked
        .filter(|(_, cmd)| {
            matches!(
                cmd,
                RestCommand::UploadMedia { .. } | RestCommand::DownloadMedia { .. }
            )
        })
        .collect()
}

/// `TRAME-UI-403`, `TRAME-IO-135`, `TRAME-IO-137`: a picture the user picks
/// writes nothing before its file is stored, and its upload leaves with the
/// command. An Excel export asks for the file with its own command, and an
/// import of the workbook stores it again.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_picture_of_a_sheet_travels_with_its_command() {
    let (mut state, ui_rx, sync_rx) = harness();
    let mut thread = converter_thread(&mut state);
    let document_id = live_trame(&mut state, Role::Editor);
    load_converter(&mut state, ambre_core::ConverterFamily::Office);
    let mut png = Vec::new();
    image::RgbaImage::new(4, 3)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a png");
    sync_rx.try_iter().for_each(drop);
    let send = |state: &mut LogicState, command| {
        state.handle_logic_command(LogicCommand::App {
            document_id,
            command: AppCommand::Trame(command),
        });
        state.answer_pass();
    };
    let land = |state: &mut LogicState, id, evt| {
        state.handle_logic_event(LogicEvent::Rest { id: Some(id), evt });
        state.answer_pass();
    };
    let uploaded = |digit: &str| RestEvent::MediaUploaded {
        document_id,
        content_hash: ambre_core::Validated::parse(digit.repeat(64)).expect("a hash"),
    };

    let file = ambre_core::Payload::new(png);
    send(&mut state, TrameCommand::InsertPictures(vec![file]));
    let mut asked = media_asked(&sync_rx);
    let Some((id, RestCommand::UploadMedia { data, .. })) = asked.pop() else {
        panic!("the picture leaves to be stored");
    };
    land(&mut state, id, uploaded("c"));
    assert_eq!(trame_of(&state, document_id).picture_addresses().len(), 1);

    send(
        &mut state,
        TrameCommand::export(ambre_trame::message::TrameExport::Xlsx),
    );
    let mut asked = media_asked(&sync_rx);
    let Some((id, RestCommand::DownloadMedia { content_hash, .. })) = asked.pop() else {
        panic!("the export asks for the file");
    };
    let downloaded = RestEvent::MediaDownloaded {
        document_id,
        content_hash,
        data: data.clone(),
    };
    land(&mut state, id, downloaded);
    thread.serve();
    state.take_converted();
    let files = trame_files(&ui_rx);
    let [workbook] = files.as_slice() else {
        panic!("one workbook, got {}", files.len());
    };

    let import = ambre_trame::message::TrameImport::Xlsx(ambre_trame::message::WorkbookImport {
        data: workbook.data.clone(),
    });
    send(
        &mut state,
        TrameCommand::Interop(ambre_bus::interop::InteropRequest::Import(import)),
    );
    thread.serve();
    state.take_converted();
    let mut asked = media_asked(&sync_rx);
    let Some((id, RestCommand::UploadMedia { data: again, .. })) = asked.pop() else {
        panic!("the picture of the file leaves to be stored");
    };
    assert_eq!(again, data);
    assert_eq!(trame_of(&state, document_id).picture_addresses().len(), 1);
    land(&mut state, id, uploaded("d"));
    assert_eq!(trame_of(&state, document_id).picture_addresses().len(), 2);
}
