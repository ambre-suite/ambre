use super::*;
use crate::app::{AppCommand, AppEvent};
use ambre_bus::DocType;
use ambre_core::index::Pos;
use ambre_prose::message::{ProseCommand, ProseEvent};

/// A state with every outbound receiver kept, and one open Prose document
/// whose opening answers are already drained.
struct Rig {
    state: LogicState,
    ui: Receiver<UiEvent>,
    persist: Receiver<(Id<Document>, PersistWrite)>,
    /// What local persistence was handed before the test began.
    saved: Vec<PersistWrite>,
    _sync: Receiver<SyncCommand>,
    document_id: Id<Document>,
    block: ambre_prose::message::BlockId,
}

/// A rig whose first save already went, so the next ones are deltas.
fn rig() -> Rig {
    let mut rig = Rig::fresh();
    rig.state.handle_logic_command(keystroke(&rig, 0));
    rig.state.answer_pass();
    rig.ui.try_iter().for_each(drop);
    rig.saved = rig
        .persist
        .try_iter()
        .map(|(_, w)| w)
        .filter(PersistWrite::is_write)
        .collect();
    rig
}

impl Rig {
    fn fresh() -> Rig {
        fresh_rig()
    }
}

fn fresh_rig() -> Rig {
    let (to_ui, ui) = test_link();
    let (to_sync, sync) = test_link();
    let (to_persist, persist) = test_link();
    let mut state = LogicState::new(to_ui, to_sync, to_persist);
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Prose);
    state.answer_pass();
    let block = match &state.docs[&document_id].state {
        DocState::Prose(prose) => prose.root_blocks()[0],
        other => panic!("the registry opened {other:?}"),
    };
    ui.try_iter().for_each(drop);
    // The session saved at its identity is not a save of the document.
    assert!(
        persist
            .try_iter()
            .all(|(_, w)| !w.is_write() || matches!(w, PersistWrite::Session { .. }))
    );
    Rig {
        state,
        ui,
        persist,
        saved: Vec::new(),
        _sync: sync,
        document_id,
        block,
    }
}

fn keystroke(rig: &Rig, pos: u32) -> LogicCommand {
    LogicCommand::App {
        document_id: rig.document_id,
        command: AppCommand::Prose(ProseCommand::InsertText {
            block_id: rig.block,
            pos: Pos::<ambre_prose::message::DocChar>::new(pos),
            text: "a".to_owned(),
        }),
    }
}

/// The text of every top-level block of a Prose document, in order.
fn text(state: &DocState) -> String {
    let DocState::Prose(prose) = state else {
        panic!("the rig holds a Prose document");
    };
    prose
        .root_blocks()
        .iter()
        .map(|block| {
            let runs = prose.resolved_runs(block).into_iter();
            format!("[{}]", runs.map(|(run, _)| run).collect::<String>())
        })
        .collect()
}

/// The text of the rig's document.
fn dump(rig: &Rig) -> String {
    text(&rig.state.docs[&rig.document_id].state)
}

/// The document a restore of `writes` rebuilds, in a state of its own.
fn restored(writes: Vec<PersistWrite>) -> String {
    let mut snapshot = None;
    let mut deltas = Vec::new();
    for write in writes {
        match write {
            PersistWrite::Snapshot(bytes) => {
                snapshot = Some(bytes);
                deltas.clear();
            }
            PersistWrite::Delta(bytes) => deltas.push(bytes),
            PersistWrite::Session { .. }
            | PersistWrite::ForgetSession { .. }
            | PersistWrite::ReadBack { .. }
            | PersistWrite::Shown
            | PersistWrite::Hidden
            | PersistWrite::Sent
            | PersistWrite::Erase
            | PersistWrite::KeepInviter(_)
            | PersistWrite::AccountInviters(_)
            | PersistWrite::KeepSettings
            | PersistWrite::KeepLog(_)
            | PersistWrite::Reload
            | PersistWrite::Ack => {}
        }
    }
    let (to_persist, _persist) = test_link();
    let mut state = LogicState::new(test_link().0, test_link().0, to_persist);
    let document_id = Id::<Document>::mint();
    state.handle_logic_command(LogicCommand::RestoreLocalSnapshot {
        document_id,
        doc_type: DocType::Prose,
        snapshot,
        deltas,
        sessions: Vec::new(),
        read: ambre_bus::CopyRead::AtBoot,
    });
    state.grant_identity(document_id);
    text(&state.docs[&document_id].state)
}

/// `ARCH-017`: three keystrokes queued before the thread wakes cost one
/// layout, and the layout carries all three. Each is logged as the delta
/// it wrote, and no snapshot is exported.
#[test]
fn a_burst_of_keystrokes_is_answered_once() {
    let mut rig = rig();
    let (to_logic, from_ui) = ambre_bus::conduit::to_worker(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>(),
        &Doorbell::new(),
    );
    let (_to_logic_events, from_sync) = ambre_bus::conduit::to_worker::<LogicEvent>(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>(),
        &Doorbell::new(),
    );
    for pos in 0..3 {
        to_logic.try_send(keystroke(&rig, pos)).expect("queued");
    }
    rig.state.drain_pass(&from_ui, &from_sync);

    let layouts = rig
        .ui
        .try_iter()
        .filter(|event| {
            matches!(
                event,
                UiEvent::Viewport {
                    event: AppEvent::Prose(ProseEvent::LayoutShaped { .. }),
                    ..
                }
            )
        })
        .count();
    assert_eq!(layouts, 1, "one layout for the pass");
    let writes: Vec<PersistWrite> = rig
        .persist
        .try_iter()
        .map(|(_, w)| w)
        .filter(PersistWrite::is_write)
        .collect();
    assert_eq!(writes.len(), 3, "one delta per keystroke");
    assert!(writes.iter().all(|w| matches!(w, PersistWrite::Delta(_))));
    let log = rig.saved.iter().cloned().chain(writes).collect();
    assert_eq!(restored(log), dump(&rig), "the deltas hold all three");
}

/// `ARCH-151`: a change of the text waits for the layout made with it. No
/// answer of the pass reaches the view before, and the layout comes last.
#[test]
fn a_change_of_the_text_leaves_with_its_layout() {
    let mut rig = rig();
    rig.state.handle_logic_command(keystroke(&rig, 0));
    rig.state.handle_logic_command(LogicCommand::App {
        document_id: rig.document_id,
        command: AppCommand::Prose(ProseCommand::Sync {
            seen: ambre_core::Seq::nth(0),
        }),
    });
    let early = rig.ui.try_iter().filter(tells_of_the_text).count();
    assert_eq!(early, 0, "the view would read a text its layout lacks");
    rig.state.answer_pass();
    let answers: Vec<UiEvent> = rig.ui.try_iter().collect();
    let last = answers.iter().rposition(tells_of_the_text);
    let layout = answers.iter().position(|event| {
        matches!(
            event,
            UiEvent::Viewport {
                event: AppEvent::Prose(ProseEvent::LayoutShaped { .. }),
                ..
            }
        )
    });
    assert!(last.is_some() && last < layout, "{last:?}, {layout:?}");
    assert_eq!(layout, Some(answers.len() - 1), "the layout comes last");
}

/// Whether an event tells the view of a change of the text, or that its
/// commands landed.
fn tells_of_the_text(event: &UiEvent) -> bool {
    matches!(
        event,
        UiEvent::Viewport {
            event: AppEvent::Prose(ProseEvent::TextChanged { .. } | ProseEvent::Synced { .. }),
            ..
        }
    )
}

/// The first save of a session is a snapshot, which every delta after it
/// builds on.
#[test]
fn the_first_save_is_a_snapshot() {
    let mut rig = Rig::fresh();
    rig.state.handle_logic_command(keystroke(&rig, 0));
    rig.state.answer_pass();
    let writes: Vec<PersistWrite> = rig
        .persist
        .try_iter()
        .map(|(_, w)| w)
        .filter(PersistWrite::is_write)
        .collect();
    assert!(
        matches!(writes.as_slice(), [PersistWrite::Snapshot(_)]),
        "{writes:?}"
    );
    assert_eq!(restored(writes), dump(&rig));
}

/// Past [`DELTAS_PER_SNAPSHOT`] deltas the save is a snapshot, which the
/// restore reads with the deltas logged after it.
#[test]
fn a_long_log_is_folded_into_a_snapshot() {
    let mut rig = rig();
    let mut writes = rig.saved.clone();
    for pos in 0..DELTAS_PER_SNAPSHOT.get() + 3 {
        rig.state.handle_logic_command(keystroke(&rig, pos));
        rig.state.answer_pass();
        writes.extend(
            rig.persist
                .try_iter()
                .map(|(_, w)| w)
                .filter(PersistWrite::is_write),
        );
    }
    let snapshots = writes
        .iter()
        .filter(|w| matches!(w, PersistWrite::Snapshot(_)))
        .count();
    assert_eq!(snapshots, 2, "the first save and one fold");
    assert_eq!(restored(writes), dump(&rig));
}

/// `ARCH-027`: a document closed in the pass that edited it folds the edit
/// into its closing snapshot. The answer the edit is owed leaves before the
/// state does.
#[test]
fn a_document_closed_in_the_pass_keeps_its_last_edit() {
    let mut rig = rig();
    let (to_logic, from_ui) = ambre_bus::conduit::to_worker(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>(),
        &Doorbell::new(),
    );
    let (_to_logic_events, from_sync) = ambre_bus::conduit::to_worker::<LogicEvent>(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>(),
        &Doorbell::new(),
    );
    to_logic.try_send(keystroke(&rig, 0)).expect("queued");
    to_logic
        .try_send(LogicCommand::CloseDocument {
            document_id: rig.document_id,
        })
        .expect("queued");
    let before = dump(&rig);
    rig.state.drain_pass(&from_ui, &from_sync);
    let writes: Vec<PersistWrite> = rig
        .persist
        .try_iter()
        .map(|(_, w)| w)
        .filter(PersistWrite::is_write)
        .collect();
    assert!(
        matches!(writes.as_slice(), [PersistWrite::Snapshot(_)]),
        "the close folds the edit into a snapshot: {writes:?}"
    );
    assert!(!rig.state.docs.contains_key(&rig.document_id));
    assert_eq!(restored(writes).len(), before.len() + 1);
}

/// An SVG of `n` rectangles, more than one import slice holds.
fn drawing(n: usize) -> Vec<u8> {
    let mut svg = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg">"#);
    for i in 0..n {
        svg.push_str(&format!(r#"<rect x="{i}" y="0" width="5" height="5"/>"#));
    }
    svg.push_str("</svg>");
    svg.into_bytes()
}

/// A state with one open board, and the queues a pass drains.
struct Board {
    state: LogicState,
    document_id: Id<Document>,
    to_logic: ambre_bus::conduit::Sender<LogicCommand>,
    from_ui: Receiver<LogicCommand>,
    from_sync: Receiver<LogicEvent>,
    persist: Receiver<(Id<Document>, PersistWrite)>,
    /// The converter thread, served by hand (`ARCH-129`).
    thread: crate::converter_thread::ConverterThread,
    /// What the view received. Only the deck export tests read it.
    #[cfg_attr(
        not(feature = "toile-pdf"),
        expect(dead_code, reason = "no deck export in this build")
    )]
    ui: Receiver<UiEvent>,
}

fn board() -> Board {
    let (to_persist, persist) = test_link();
    let (to_ui, ui) = test_link();
    let mut state = LogicState::new(to_ui, test_link().0, to_persist);
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Toile);
    let (link, ends) = crate::converter_thread::converter_channels(&Doorbell::new());
    state.offload = crate::converter_thread::Offload::over(link);
    let thread = crate::converter_thread::ConverterThread::new(ends).0;
    // The images module is loaded first: these tests time the import,
    // never the one fetch of a session.
    state.handle_logic_event(LogicEvent::ConverterFetched {
        family: ambre_core::ConverterFamily::Images,
        module: ambre_core::Payload::new(Vec::new()),
    });
    state.answer_pass();
    let (to_logic, from_ui) = ambre_bus::conduit::to_worker(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>(),
        &Doorbell::new(),
    );
    let (_to_logic_events, from_sync) = ambre_bus::conduit::to_worker::<LogicEvent>(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>(),
        &Doorbell::new(),
    );
    Board {
        state,
        document_id,
        to_logic,
        from_ui,
        from_sync,
        persist,
        thread,
        ui,
    }
}

fn import(document_id: Id<Document>, n: usize) -> LogicCommand {
    LogicCommand::App {
        document_id,
        command: AppCommand::Toile(ambre_toile::message::ToileCommand::import(
            ambre_toile::message::ToileImportFormat::Svg,
            ambre_core::Payload::<ambre_client_core::FileBytes>::new(drawing(n)),
            kurbo::Point::ZERO,
        )),
    }
}

fn elements(
    state: &LogicState,
    document_id: Id<Document>,
) -> ambre_core::Count<ambre_core::Elements> {
    match &state.docs[&document_id].state {
        DocState::Toile(board) => board.element_count(),
        other => panic!("the registry opened {other:?}"),
    }
}

/// `ARCH-030`: a large import takes several passes, and the loop needs
/// no message to come back for the next slice. Each pass applies one slice,
/// so it ends long before the import does.
#[test]
fn a_large_import_lands_over_several_passes() {
    let Board {
        mut state,
        document_id,
        to_logic,
        from_ui,
        from_sync,
        mut thread,
        ..
    } = board();
    to_logic
        .try_send(import(document_id, 1_000))
        .expect("queued");
    // The first pass hands the read to the converter thread, and the
    // next lands its answer (`ARCH-129`).
    state.drain_pass(&from_ui, &from_sync);
    thread.serve();
    state.drain_pass(&from_ui, &from_sync);
    let first = elements(&state, document_id);
    assert!(
        first > ambre_core::Count::<ambre_core::Elements>::ZERO
            && first < ambre_core::Count::<ambre_core::Elements>::new(1_000),
        "one slice landed: {first}"
    );
    assert!(state.has_pending_work(), "the loop comes back unasked");
    let mut passes = 2;
    while state.has_pending_work() {
        state.drain_pass(&from_ui, &from_sync);
        passes += 1;
    }
    assert!(passes > 3, "the import took {passes} passes");
    assert_eq!(
        elements(&state, document_id),
        ambre_core::Count::<ambre_core::Elements>::new(1_000)
    );
}

/// The bytes of an Excel workbook of `rows` numbers in column A. Host
/// only: the codec that writes it is a dev-dependency of the host tier.
#[cfg(not(target_arch = "wasm32"))]
fn workbook(rows: u32) -> ambre_core::Payload<ambre_client_core::FileBytes> {
    use ambre_xlsx::model::{Cell, Content, Sheet, StyleId, Value, Workbook};
    let mut sheet = Sheet::named(ambre_core::Validated::parse("Big".to_owned()).unwrap());
    sheet.cells = (0..rows)
        .map(|row| Cell {
            at: ambre_xlsx::cellref::CellRef::new(Pos::new(row), Pos::new(0)).unwrap(),
            content: Content::Value(Value::Number(f64::from(row))),
            style: StyleId::DEFAULT,
        })
        .collect();
    let workbook = Workbook {
        sheets: vec![sheet],
        styles: vec![Default::default()],
        media: Default::default(),
    };
    ambre_xlsx::write(&workbook).unwrap().bytes
}

/// `ARCH-030`, on a workbook: an Excel import takes several passes, one
/// slice each, and the loop comes back for the next slice unasked.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn a_large_excel_import_lands_over_several_passes() {
    let (to_persist, _persist) = test_link();
    let mut state = LogicState::new(test_link().0, test_link().0, to_persist);
    let (link, ends) = crate::converter_thread::converter_channels(&Doorbell::new());
    state.offload = crate::converter_thread::Offload::over(link);
    let mut thread = crate::converter_thread::ConverterThread::new(ends).0;
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Trame);
    state.handle_logic_event(LogicEvent::ConverterFetched {
        family: ambre_core::ConverterFamily::Office,
        module: ambre_core::Payload::new(Vec::new()),
    });
    let (to_logic, from_ui) = ambre_bus::conduit::to_worker(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>(),
        &Doorbell::new(),
    );
    let (_to_logic_events, from_sync) = ambre_bus::conduit::to_worker::<LogicEvent>(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>(),
        &Doorbell::new(),
    );
    to_logic
        .try_send(LogicCommand::App {
            document_id,
            command: AppCommand::Trame(ambre_trame::TrameCommand::Interop(
                ambre_bus::interop::InteropRequest::Import(
                    ambre_trame::message::TrameImport::Xlsx(ambre_trame::message::WorkbookImport {
                        data: workbook(1_000),
                    }),
                ),
            )),
        })
        .expect("queued");
    // The first pass hands the read to the converter thread, and the
    // next lands its answer (`ARCH-123`).
    state.drain_pass(&from_ui, &from_sync);
    thread.serve();
    state.drain_pass(&from_ui, &from_sync);
    assert!(state.has_pending_work(), "the loop comes back unasked");
    let mut passes = 2;
    while state.has_pending_work() {
        state.drain_pass(&from_ui, &from_sync);
        passes += 1;
    }
    assert!(passes > 3, "the import took {passes} passes");
}

/// A Markdown file of `paragraphs` paragraphs of one sentence each.
fn prose_file(paragraphs: usize) -> ambre_core::Payload<ambre_client_core::FileBytes> {
    let text: String = (0..paragraphs)
        .map(|i| format!("Paragraph {i} of a long **imported** file.\n\n"))
        .collect();
    ambre_core::Payload::<ambre_client_core::FileBytes>::new(text.into_bytes())
}

/// A state with the markup module loaded and `n` Prose documents open,
/// and the queues a pass drains.
struct Desk {
    state: LogicState,
    ui: Receiver<UiEvent>,
    documents: Vec<Id<Document>>,
    to_logic: ambre_bus::conduit::Sender<LogicCommand>,
    from_ui: Receiver<LogicCommand>,
    from_sync: Receiver<LogicEvent>,
    /// The converter thread, served by hand after each pass.
    thread: crate::converter_thread::ConverterThread,
}

impl Desk {
    /// One pass of the Logic thread, then one turn of the converter
    /// thread: its answers land on the next pass.
    fn pass(&mut self) {
        self.state.drain_pass(&self.from_ui, &self.from_sync);
        self.thread.serve();
    }

    /// Whether a slice is left to take, or a job is in flight.
    fn busy(&self) -> bool {
        self.state.has_pending_work() || !self.state.offload.is_idle()
    }

    /// Pass until nothing is left to take and no job is in flight.
    fn settle(&mut self) {
        while self.busy() {
            self.pass();
        }
    }
}

fn desk(n: usize) -> Desk {
    let (to_ui, ui) = test_link();
    let mut state = LogicState::new(to_ui, test_link().0, test_link().0);
    let (link, ends) = crate::converter_thread::converter_channels(&Doorbell::new());
    state.offload = crate::converter_thread::Offload::over(link);
    let thread = crate::converter_thread::ConverterThread::new(ends).0;
    let documents: Vec<Id<Document>> = (0..n).map(|_| Id::<Document>::mint()).collect();
    for document_id in &documents {
        state.open_with_identity(*document_id, DocType::Prose);
    }
    state.handle_logic_event(LogicEvent::ConverterFetched {
        family: ambre_core::ConverterFamily::Markup,
        module: ambre_core::Payload::new(Vec::new()),
    });
    state.answer_pass();
    ui.try_iter().for_each(drop);
    let (to_logic, from_ui) = ambre_bus::conduit::to_worker(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>(),
        &Doorbell::new(),
    );
    let (_to_logic_events, from_sync) = ambre_bus::conduit::to_worker::<LogicEvent>(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>(),
        &Doorbell::new(),
    );
    Desk {
        state,
        ui,
        documents,
        to_logic,
        from_ui,
        from_sync,
        thread,
    }
}

fn prose_command(document_id: Id<Document>, command: ProseCommand) -> LogicCommand {
    LogicCommand::App {
        document_id,
        command: AppCommand::Prose(command),
    }
}

fn prose_import(document_id: Id<Document>, paragraphs: usize) -> LogicCommand {
    use ambre_prose::message::{ImportFormat, ProseImport, TimeZone};
    prose_command(
        document_id,
        ProseCommand::Interop(ambre_bus::interop::InteropRequest::Import(ProseImport {
            format: ImportFormat::Markdown,
            data: prose_file(paragraphs),
            now: ambre_core::Instant::<ambre_core::Authored>::new(1_800_000_000_000),
            zone: TimeZone::UTC,
        })),
    )
}

fn prose_blocks(state: &LogicState, document_id: Id<Document>) -> usize {
    match &state.docs[&document_id].state {
        DocState::Prose(prose) => prose.root_blocks().len(),
        other => panic!("the registry opened {other:?}"),
    }
}

/// The Prose answers the view of `document_id` was handed.
fn prose_answers(ui: &Receiver<UiEvent>, document_id: Id<Document>) -> Vec<ProseEvent> {
    ui.try_iter()
        .filter_map(|event| match event {
            UiEvent::Viewport {
                document_id: to,
                event: AppEvent::Prose(event),
            } if to == document_id => Some(event),
            _ => None,
        })
        .collect()
}

/// `ARCH-030`: a Prose import takes several passes, one slice each, and
/// the loop comes back for the next slice unasked. The view is told the
/// progress, then the report, and is laid out at the end.
#[test]
fn a_large_prose_import_lands_over_several_passes() {
    let mut desk = desk(1);
    let document_id = desk.documents[0];
    desk.to_logic
        .try_send(prose_import(document_id, 300))
        .expect("queued");
    // The first pass hands the read to the converter thread, and the
    // next lands its answer.
    desk.pass();
    desk.pass();
    assert!(desk.state.has_pending_work(), "the loop comes back unasked");
    let mut passes = 2;
    while desk.busy() {
        desk.pass();
        passes += 1;
    }
    assert!(passes > 3, "the import took {passes} passes");
    assert_eq!(prose_blocks(&desk.state, document_id), 300);
    let answers = prose_answers(&desk.ui, document_id);
    let interop = |e: &ProseEvent| match e {
        ProseEvent::Interop(answer) => Some(matches!(
            answer,
            ambre_bus::interop::InteropAnswer::Progress(_)
        )),
        _ => None,
    };
    let told: Vec<bool> = answers.iter().filter_map(interop).collect();
    assert!(told.len() > 2, "each slice but the last told its progress");
    assert_eq!(told.last(), Some(&false), "the last answer is the report");
    // A layout measures the whole document: one per slice would cost the
    // import the square of its length.
    let layouts = answers
        .iter()
        .filter(|e| matches!(e, ProseEvent::LayoutShaped { .. }))
        .count();
    assert!(
        layouts <= 2,
        "laid out at the start and the end alone: {layouts}"
    );
}

/// `ARCH-030`: between two slices of an import, the thread serves an
/// edit of another document, and the import still runs.
#[test]
fn another_document_is_edited_between_two_prose_slices() {
    let mut desk = desk(2);
    let (importing, other) = (desk.documents[0], desk.documents[1]);
    desk.to_logic
        .try_send(prose_import(importing, 300))
        .expect("queued");
    desk.pass();
    desk.pass();
    assert!(desk.state.has_pending_work());
    let block = match &desk.state.docs[&other].state {
        DocState::Prose(prose) => prose.root_blocks()[0],
        other => panic!("the registry opened {other:?}"),
    };
    desk.to_logic
        .try_send(prose_command(
            other,
            ProseCommand::InsertText {
                block_id: block,
                pos: Pos::<ambre_prose::message::DocChar>::ZERO,
                text: "typed".to_owned(),
            },
        ))
        .expect("queued");
    desk.state.drain_pass(&desk.from_ui, &desk.from_sync);
    let typed = match &desk.state.docs[&other].state {
        DocState::Prose(prose) => prose.text_of(&block),
        other => panic!("the registry opened {other:?}"),
    };
    assert_eq!(typed.as_deref(), Some("typed"), "the edit was served");
    assert!(desk.state.has_pending_work(), "the import still runs");
    assert!(prose_blocks(&desk.state, importing) < 300);
}

/// `ARCH-030`: a Prose export walks over several passes and tells its
/// progress. The last pass hands the file to the view, through the module
/// the thread holds.
#[test]
fn a_large_prose_export_walks_over_several_passes() {
    use ambre_prose::message::ExportFormat;
    let mut desk = desk(1);
    let document_id = desk.documents[0];
    desk.to_logic
        .try_send(prose_import(document_id, 300))
        .expect("queued");
    desk.pass();
    desk.settle();
    desk.ui.try_iter().for_each(drop);
    desk.to_logic
        .try_send(prose_command(
            document_id,
            ProseCommand::Interop(ambre_bus::interop::InteropRequest::Export(
                ExportFormat::Markdown,
            )),
        ))
        .expect("queued");
    desk.pass();
    assert!(desk.state.has_pending_work(), "the walk comes back unasked");
    let mut passes = 1;
    while desk.busy() {
        desk.pass();
        passes += 1;
    }
    assert!(passes > 2, "the export took {passes} passes");
    let answers = prose_answers(&desk.ui, document_id);
    let file = answers.iter().find_map(|e| match e {
        ProseEvent::Interop(ambre_bus::interop::InteropAnswer::ExportReady { file, .. }) => {
            Some(String::from_utf8_lossy(file.data.as_bytes()).into_owned())
        }
        _ => None,
    });
    let file = file.expect("the last pass hands the file over");
    assert!(file.contains("Paragraph 0 of"), "{file:.80}");
    assert!(file.contains("Paragraph 299 of"));
}

/// `ARCH-031`: a board closed mid-import saves the whole import, never
/// half of it.
#[test]
fn a_board_closed_mid_import_saves_it_whole() {
    let Board {
        mut state,
        document_id,
        to_logic,
        from_ui,
        from_sync,
        persist,
        mut thread,
        ..
    } = board();
    to_logic
        .try_send(import(document_id, 1_000))
        .expect("queued");
    // The first pass hands the read to the converter thread, and the
    // next lands its answer (`ARCH-129`).
    state.drain_pass(&from_ui, &from_sync);
    thread.serve();
    state.drain_pass(&from_ui, &from_sync);
    assert!(state.has_pending_work());
    to_logic
        .try_send(LogicCommand::CloseDocument { document_id })
        .expect("queued");
    state.drain_pass(&from_ui, &from_sync);
    assert!(!state.has_pending_work());
    let snapshot = persist
        .try_iter()
        .filter_map(|(_, write)| match write {
            PersistWrite::Snapshot(bytes) => Some(bytes),
            _ => None,
        })
        .last()
        .expect("the close saves a snapshot");
    let mut reopened = board();
    reopened.state.apply_remote(
        reopened.document_id,
        Seq::<Relay>::ZERO,
        ambre_core::LoroPayloadRef::Snapshot(&snapshot),
    );
    assert_eq!(
        elements(&reopened.state, reopened.document_id),
        ambre_core::Count::<ambre_core::Elements>::new(1_000)
    );
}

/// `ARCH-031`: a peer's delta that arrives mid-import lands the import
/// first. Merged inside it, the delta would end the import's undo group,
/// and one Undo would no longer take the whole file back.
#[test]
fn a_remote_delta_mid_import_lands_the_import_first() {
    let Board {
        mut state,
        document_id,
        to_logic,
        from_ui,
        from_sync,
        mut thread,
        ..
    } = board();
    to_logic
        .try_send(import(document_id, 1_000))
        .expect("queued");
    // The first pass hands the read to the converter thread, and the
    // next lands its answer (`ARCH-129`).
    state.drain_pass(&from_ui, &from_sync);
    thread.serve();
    state.drain_pass(&from_ui, &from_sync);
    assert!(state.has_pending_work());
    let mut peer = ambre_toile::ToileState::new();
    let images = ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Images,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the images engine");
    peer.handle_conversion(ambre_toile::message::ToileCommand::import(
        ambre_toile::message::ToileImportFormat::Svg,
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(drawing(1)),
        kurbo::Point::new(-50.0, 0.0),
    ));
    let [(ticket, read)] = &peer.take_file_requests()[..] else {
        panic!("the peer owes one read");
    };
    let delta = peer
        .handle_file_converted(*ticket, images.convert(read))
        .and_then(|outcome| outcome.update)
        .expect("the peer's delta");
    state.apply_remote(
        document_id,
        Seq::<Relay>::new(1),
        ambre_core::LoroPayloadRef::Delta(&delta),
    );
    assert!(!state.has_pending_work(), "the import landed first");
    assert_eq!(
        elements(&state, document_id),
        ambre_core::Count::<ambre_core::Elements>::new(1_001)
    );
    state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Toile(ambre_toile::message::ToileCommand::Undo),
    });
    assert_eq!(
        elements(&state, document_id),
        ambre_core::Count::<ambre_core::Elements>::new(1),
        "one Undo takes the file back"
    );
}

/// A board whose deck holds `slides` frames side by side, each with a
/// rect, and the fonts and the PDF module a deck export needs. Seeded on
/// the board directly: these tests time the export, never the setup.
#[cfg(feature = "toile-pdf")]
fn deck(slides: usize) -> Board {
    use ambre_toile::message::{InitContent, ToileCommand, ToileEvent};
    let mut rig = board();
    rig.state
        .handle_logic_command(LogicCommand::LoadFonts { faces: Vec::new() });
    rig.state.handle_logic_event(LogicEvent::ConverterFetched {
        family: ambre_core::ConverterFamily::Pdf,
        module: ambre_core::Payload::new(Vec::new()),
    });
    let Some(DocState::Toile(board)) = rig
        .state
        .docs
        .get_mut(&rig.document_id)
        .map(|d| &mut d.state)
    else {
        panic!("the rig opened a board");
    };
    let mut order = Vec::new();
    for i in 0..slides {
        let x = i as f64 * 400.0;
        let created = board.handle_command(ToileCommand::CreateElement {
            kind: ambre_toile::ElementKind::Frame,
            at: kurbo::Point::new(x, 0.0),
            size: kurbo::Size::new(320.0, 180.0),
            content: InitContent::None,
            fill: None,
            correlate: None,
        });
        let id = created
            .display
            .into_iter()
            .find_map(|e| match e {
                ToileEvent::ElementCreated { id, .. } => Some(id),
                _ => None,
            })
            .expect("a create names its element");
        order.push(board.frame(&id).expect("a frame"));
        board.handle_command(rect_at(kurbo::Point::new(x + 20.0, 20.0)));
    }
    board.handle_command(ToileCommand::SetSlideOrder { order });
    rig.ui.try_iter().for_each(drop);
    rig
}

/// A rect of 50 by 50 at `at`.
#[cfg(feature = "toile-pdf")]
fn rect_at(at: kurbo::Point) -> ambre_toile::message::ToileCommand {
    ambre_toile::message::ToileCommand::CreateElement {
        kind: ambre_toile::ElementKind::Shape(ambre_toile::message::ShapeKind::Rect),
        at,
        size: kurbo::Size::new(50.0, 50.0),
        content: ambre_toile::message::InitContent::None,
        fill: None,
        correlate: None,
    }
}

/// A converter thread linked to `state`, served by hand: the PDF module
/// writes a deck there, never on the Logic thread (`ARCH-124`).
#[cfg(all(feature = "toile-pdf", not(target_arch = "wasm32")))]
fn converter_thread(state: &mut LogicState) -> crate::converter_thread::ConverterThread {
    let (link, ends) = crate::converter_thread::converter_channels(&Doorbell::new());
    state.offload = crate::converter_thread::Offload::over(link);
    crate::converter_thread::ConverterThread::new(ends).0
}

/// The menu's own deck export command.
#[cfg(feature = "toile-pdf")]
fn export_deck(document_id: Id<Document>) -> LogicCommand {
    LogicCommand::App {
        document_id,
        command: AppCommand::Toile(ambre_toile::message::ToileCommand::export(
            ambre_toile::message::ToileExport::Pdf,
        )),
    }
}

/// The interop answers the view received, in order, draining the queue.
#[cfg(feature = "toile-pdf")]
fn interop_answers(
    ui: &Receiver<UiEvent>,
) -> Vec<ambre_bus::interop::InteropAnswer<ambre_toile::message::ToileConstruct>> {
    ui.try_iter()
        .filter_map(|e| match e {
            UiEvent::Viewport {
                event: AppEvent::Toile(ambre_toile::message::ToileEvent::Interop(answer)),
                ..
            } => Some(answer),
            _ => None,
        })
        .collect()
}

/// A deck export records one page per pass, and the loop
/// comes back for the next one unasked. A local edit and a peer's delta
/// of the same board each land between two pages, while the export runs.
/// The export then answers each page short of the end. The last page
/// leaves the write to the converter thread, and the Logic thread never
/// waits for it (`ARCH-124`). The file lands once, on the pass after the
/// thread served it.
#[cfg(all(feature = "toile-pdf", not(target_arch = "wasm32")))]
#[test]
fn an_edit_and_a_remote_delta_land_mid_deck_export() {
    use ambre_bus::interop::InteropAnswer;
    let Board {
        mut state,
        document_id,
        to_logic,
        from_ui,
        from_sync,
        ui,
        ..
    } = deck(4);
    let mut thread = converter_thread(&mut state);
    let before = elements(&state, document_id);
    to_logic.try_send(export_deck(document_id)).expect("queued");
    state.drain_pass(&from_ui, &from_sync);
    assert!(state.has_pending_work(), "the export comes back unasked");

    to_logic
        .try_send(LogicCommand::App {
            document_id,
            command: AppCommand::Toile(rect_at(kurbo::Point::new(500.0, 100.0))),
        })
        .expect("queued");
    state.drain_pass(&from_ui, &from_sync);
    assert_eq!(
        elements(&state, document_id),
        before.incremented(),
        "the local edit landed"
    );
    assert!(state.has_pending_work(), "the export still runs");

    let mut peer = ambre_toile::ToileState::new();
    let delta = peer
        .handle_command(rect_at(kurbo::Point::new(-80.0, 0.0)))
        .update
        .expect("the peer's delta");
    state.apply_remote(
        document_id,
        Seq::<Relay>::new(1),
        ambre_core::LoroPayloadRef::Delta(&delta),
    );
    assert_eq!(
        elements(&state, document_id),
        before.incremented().incremented(),
        "the remote delta landed"
    );
    assert!(state.has_pending_work(), "the delta waited for no page");

    while state.has_pending_work() {
        state.drain_pass(&from_ui, &from_sync);
    }
    let mut answers = interop_answers(&ui);
    assert!(
        !answers
            .iter()
            .any(|a| matches!(a, InteropAnswer::ExportReady { .. })),
        "the write is in flight"
    );
    assert!(!state.offload.is_idle(), "the pages left for the thread");
    thread.serve();
    state.drain_pass(&from_ui, &from_sync);
    answers.extend(interop_answers(&ui));
    let progress: Vec<u32> = answers
        .iter()
        .filter_map(|a| match a {
            InteropAnswer::Progress(p) => Some(p.done().get()),
            _ => None,
        })
        .collect();
    assert_eq!(progress, vec![1, 2, 3], "each page short of the end");
    match answers.last() {
        Some(InteropAnswer::ExportReady { file, .. }) => {
            assert!(file.data.as_bytes().starts_with(b"%PDF-"), "a PDF header");
        }
        other => panic!("the export ends on its file: {other:?}"),
    }
    let files = answers
        .iter()
        .filter(|a| matches!(a, InteropAnswer::ExportReady { .. }))
        .count();
    assert_eq!(files, 1);
}

/// A deck of one frame holding a 600 x 400 picture, its stored file, and
/// the Sync link the export's downloads leave on.
#[cfg(all(feature = "toile-pdf", not(target_arch = "wasm32")))]
fn deck_with_picture() -> (
    Board,
    ambre_core::Payload<ambre_core::MediaBytes>,
    Receiver<SyncCommand>,
) {
    let mut rig = deck(1);
    let (to_sync, sync) = test_link();
    rig.state.to_sync = to_sync;
    let picture = image::RgbaImage::from_pixel(600, 400, image::Rgba([10, 20, 30, 255]));
    let mut file = Vec::new();
    image::DynamicImage::ImageRgba8(picture)
        .write_to(
            &mut std::io::Cursor::new(&mut file),
            image::ImageFormat::Png,
        )
        .expect("a PNG encodes");
    let Some(DocState::Toile(board)) = rig
        .state
        .docs
        .get_mut(&rig.document_id)
        .map(|d| &mut d.state)
    else {
        panic!("the rig opened a board");
    };
    let out = board.handle_command(ambre_toile::message::ToileCommand::import(
        ambre_toile::message::ToileImportFormat::Image(ambre_core::MediaType::from("image/png")),
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(file.clone()),
        kurbo::Point::new(10.0, 10.0),
    ));
    // The thumbnail comes from the converter thread, then the file leaves.
    let Some(ambre_toile::logic::command::ToileRequest::DecodePicture { id, .. }) =
        out.requests.first()
    else {
        panic!("a picture import asks for its thumbnail");
    };
    let thumb = ambre_convert::images::Pixels {
        size: ambre_core::Size::new(ambre_core::Px::new(60), ambre_core::Px::new(40)),
        rgba: ambre_core::Payload::new([10, 20, 30, 255].repeat(60 * 40)),
    };
    let out = board.handle_decoded(*id, Ok(thumb));
    let Some(ambre_toile::logic::command::ToileRequest::UploadMedia { id, .. }) =
        out.requests.first()
    else {
        panic!("a picture import uploads its file");
    };
    board.handle_service_event(
        *id,
        RestEvent::MediaUploaded {
            document_id: rig.document_id,
            content_hash: ambre_core::Validated::<ambre_core::ContentHash>::parse("ab".repeat(32))
                .expect("an address"),
        },
    );
    rig.ui.try_iter().for_each(drop);
    (rig, ambre_core::Payload::new(file), sync)
}

/// The downloads the Sync worker was asked for, by request id.
#[cfg(all(feature = "toile-pdf", not(target_arch = "wasm32")))]
fn downloads(sync: &Receiver<SyncCommand>) -> Vec<Seq<ambre_bus::Request>> {
    sync.try_iter()
        .filter_map(|cmd| match cmd {
            SyncCommand::Rest {
                id,
                cmd: RestCommand::DownloadMedia { .. },
            } => Some(id),
            _ => None,
        })
        .collect()
}

/// Covers the stored-file wait of a deck export across the thread
/// (`ambre-spec-toile-pdf-export.md section 3`). A deck export asks the Sync
/// worker for the stored file of its picture. It records no page and does
/// not spin while it waits. It writes the PDF once the opened bytes came
/// back. The file reports no approximated picture.
#[cfg(all(feature = "toile-pdf", not(target_arch = "wasm32")))]
#[test]
fn a_deck_export_awaits_the_stored_file_of_its_picture() {
    use ambre_bus::interop::InteropAnswer;
    let (
        Board {
            mut state,
            document_id,
            to_logic,
            from_ui,
            from_sync,
            ui,
            ..
        },
        file,
        sync,
    ) = deck_with_picture();
    let mut thread = converter_thread(&mut state);
    to_logic.try_send(export_deck(document_id)).expect("queued");
    state.drain_pass(&from_ui, &from_sync);
    let [id] = downloads(&sync)[..] else {
        panic!("one download for the one picture");
    };
    assert!(!state.has_pending_work(), "the wait does not spin the loop");
    assert!(interop_answers(&ui).is_empty(), "no file before the answer");
    state.handle_logic_event(LogicEvent::Rest {
        id: Some(id),
        evt: RestEvent::MediaDownloaded {
            document_id,
            content_hash: ambre_core::Validated::<ambre_core::ContentHash>::parse("ab".repeat(32))
                .expect("an address"),
            data: file,
        },
    });
    while {
        state.drain_pass(&from_ui, &from_sync);
        thread.serve();
        state.has_pending_work() || !state.offload.is_idle()
    } {}
    match interop_answers(&ui).last() {
        Some(InteropAnswer::ExportReady { file, report }) => {
            assert!(file.data.as_bytes().starts_with(b"%PDF-"), "a PDF header");
            assert!(report.is_lossless(), "{report:?}");
        }
        other => panic!("the export ends on its file: {other:?}"),
    }
}

/// Covers the refused stored file of a deck export across the thread
/// (`ambre-spec-toile-pdf-export.md section 3`). The Sync worker
/// answers an error, as it does for an altered blob or a key that does
/// not open it. The export still writes its file, from the thumbnail, and
/// its report names the picture as approximated: no silent fallback.
#[cfg(all(feature = "toile-pdf", not(target_arch = "wasm32")))]
#[test]
fn a_deck_export_whose_stored_file_did_not_open_reports_the_fallback() {
    use ambre_bus::interop::InteropAnswer;
    let (
        Board {
            mut state,
            document_id,
            to_logic,
            from_ui,
            from_sync,
            ui,
            ..
        },
        _,
        sync,
    ) = deck_with_picture();
    let mut thread = converter_thread(&mut state);
    to_logic.try_send(export_deck(document_id)).expect("queued");
    state.drain_pass(&from_ui, &from_sync);
    let [id] = downloads(&sync)[..] else {
        panic!("one download for the one picture");
    };
    state.handle_logic_event(LogicEvent::ApiError {
        id: Some(id),
        request: ambre_bus::ApiRequest::DownloadMedia,
        failure: ambre_bus::ApiFailure::Local(ambre_core::LocalFailure::Crypto),
    });
    while {
        state.drain_pass(&from_ui, &from_sync);
        thread.serve();
        state.has_pending_work() || !state.offload.is_idle()
    } {}
    match interop_answers(&ui).last() {
        Some(InteropAnswer::ExportReady { file, report }) => {
            assert!(file.data.as_bytes().starts_with(b"%PDF-"), "a PDF header");
            assert_eq!(
                report.count(
                    ambre_toile::message::ToileConstruct::Picture,
                    ambre_bus::interop::Outcome::Approximated,
                ),
                ambre_core::Count::new(1),
                "the fallback is reported"
            );
        }
        other => panic!("the export ends on its file: {other:?}"),
    }
}

/// A board closed mid-export takes its export along: no file reaches a
/// view that is gone, and the loop stops coming back.
#[cfg(feature = "toile-pdf")]
#[test]
fn a_board_closed_mid_deck_export_answers_no_file() {
    let Board {
        mut state,
        document_id,
        to_logic,
        from_ui,
        from_sync,
        ui,
        ..
    } = deck(3);
    to_logic.try_send(export_deck(document_id)).expect("queued");
    state.drain_pass(&from_ui, &from_sync);
    assert!(state.has_pending_work());
    to_logic
        .try_send(LogicCommand::CloseDocument { document_id })
        .expect("queued");
    state.drain_pass(&from_ui, &from_sync);
    assert!(!state.has_pending_work(), "the export left with the board");
    assert!(
        !interop_answers(&ui)
            .iter()
            .any(|a| matches!(a, ambre_bus::interop::InteropAnswer::ExportReady { .. })),
        "no file for a closed board"
    );
}

/// A second export asked while the first runs ends the first one, so each
/// request answers its own file.
#[cfg(all(feature = "toile-pdf", not(target_arch = "wasm32")))]
#[test]
fn a_second_deck_export_answers_both_files() {
    let Board {
        mut state,
        document_id,
        to_logic,
        from_ui,
        from_sync,
        ui,
        ..
    } = deck(3);
    let mut thread = converter_thread(&mut state);
    to_logic.try_send(export_deck(document_id)).expect("queued");
    state.drain_pass(&from_ui, &from_sync);
    to_logic.try_send(export_deck(document_id)).expect("queued");
    while {
        state.drain_pass(&from_ui, &from_sync);
        thread.serve();
        state.has_pending_work() || !state.offload.is_idle()
    } {}
    let files = interop_answers(&ui)
        .iter()
        .filter(|a| matches!(a, ambre_bus::interop::InteropAnswer::ExportReady { .. }))
        .count();
    assert_eq!(files, 2, "one file per request");
}
