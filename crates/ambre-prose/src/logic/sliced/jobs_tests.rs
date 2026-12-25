use super::super::fault;
use super::*;
use crate::logic::FileWork;
use crate::logic::conversion::host_converter;
use crate::message::ProseCommand;
use crate::message::{DocChar, ImportFormat, MarkdownFlavor, Page, ProseImport};
use ambre_bus::interop::InteropRequest;
use ambre_convert::{Conversion, ConvertError};
use ambre_core::index::Pos;

fn document() -> ProseState {
    ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built")
}

/// A Markdown file of `paragraphs` paragraphs: many more operations than
/// one slice takes.
fn file(paragraphs: usize) -> Vec<u8> {
    (0..paragraphs)
        .map(|i| format!("Paragraph {i} of a long **imported** file.\n\n"))
        .collect::<String>()
        .into_bytes()
}

fn import(data: Vec<u8>) -> ProseCommand {
    ProseCommand::Interop(InteropRequest::Import(ProseImport {
        format: ImportFormat::Markdown,
        data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(data),
        now: ambre_core::Instant::<ambre_core::Authored>::new(1_800_000_000_000),
        zone: crate::message::TimeZone::UTC,
    }))
}

fn export() -> ProseCommand {
    ProseCommand::Interop(InteropRequest::Export(ExportFormat::Markdown(
        MarkdownFlavor::Gfm,
    )))
}

fn progress_of(outcome: &ProseOutcome) -> Option<ConversionProgress> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Interop(InteropAnswer::Progress(progress)) => Some(*progress),
        _ => None,
    })
}

fn completed(outcome: &ProseOutcome) -> bool {
    outcome.display.iter().any(|event| {
        matches!(
            event,
            ProseEvent::Interop(InteropAnswer::ImportCompleted { .. })
        )
    })
}

fn file_of(outcome: &ProseOutcome) -> Option<String> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Interop(InteropAnswer::ExportReady { file, .. }) => {
            Some(String::from_utf8_lossy(file.data.as_bytes()).into_owned())
        }
        _ => None,
    })
}

fn texts(state: &ProseState) -> Vec<String> {
    state
        .root_blocks()
        .iter()
        .filter_map(|block| state.text_of(block))
        .collect()
}

/// A document that holds `paragraphs` imported paragraphs, landed whole.
fn imported(paragraphs: usize) -> ProseState {
    let mut state = document();
    let converter = host_converter();
    let _ = state.convert_in_place(import(file(paragraphs)), Ok(&converter));
    let _ = state.settle_in_place();
    state
}

/// `ARCH-122`: an import owes the converter thread its read, and
/// the document changes nothing until the answer lands. The answer then
/// starts the import, slice by slice.
#[test]
fn an_import_owes_its_read_to_the_converter_thread_and_writes_on_the_answer() {
    let mut state = document();
    let before = state.root_blocks();
    let converter = host_converter();
    let asked = state.handle_conversion(import(file(100)), Ok(&converter));
    assert!(asked.display.is_empty() && asked.update.is_none());
    assert!(!state.has_pending_work(), "no slice runs before the read");
    assert_eq!(state.root_blocks(), before, "the document is untouched");
    let requests = state.take_file_requests();
    let [(ticket, conversion)] = requests.as_slice() else {
        panic!("one read is owed: {}", requests.len());
    };
    assert!(matches!(conversion, Conversion::ReadMarkdown { .. }));
    assert!(state.take_file_requests().is_empty(), "drained once");
    assert_eq!(state.file_work(*ticket), Some(FileWork::Read));
    let first = state
        .handle_file_converted(*ticket, converter.convert(conversion))
        .expect("the ticket is the document's own");
    assert!(progress_of(&first).is_some(), "the answer starts the write");
    assert!(
        state
            .handle_file_converted(*ticket, Err(ConvertError::Absent))
            .is_none()
    );
    let _ = state.settle_in_place();
    assert_eq!(state.root_blocks().len(), 100);
}

/// `ARCH-122`: a text export walks the document in slices, then
/// owes the converter thread the write of the form. The file answers
/// once the thread does, and a module that did not run fails it.
#[test]
fn an_export_owes_its_write_to_the_converter_thread() {
    let mut state = imported(10);
    let converter = host_converter();
    let walked = state.handle_conversion(export(), Ok(&converter));
    assert!(file_of(&walked).is_none(), "the walk answers no file");
    assert!(!state.has_pending_work(), "the walk fits one slice");
    let requests = state.take_file_requests();
    let [(ticket, conversion)] = requests.as_slice() else {
        panic!("one write is owed: {}", requests.len());
    };
    assert!(matches!(conversion, Conversion::WriteMarkdown { .. }));
    assert_eq!(state.file_work(*ticket), Some(FileWork::Write));
    let written = state
        .handle_file_converted(*ticket, converter.convert(conversion))
        .expect("the ticket is the document's own");
    let file = file_of(&written).expect("the answer is the file");
    assert!(file.contains("Paragraph 9 of"));
    let _ = state.handle_conversion(export(), Ok(&converter));
    let [(lost, _)] = state.take_file_requests()[..] else {
        panic!("one write is owed");
    };
    let failed = state
        .handle_file_converted(lost, Err(ConvertError::Absent))
        .expect("the ticket is the document's own");
    assert!(matches!(
        failed.display.as_slice(),
        [ProseEvent::Interop(InteropAnswer::Failed(_))]
    ));
}

/// `PROSE-IO-021`, `PROSE-IO-048`, `INTEROP-009`: a large import writes
/// one slice in the command and one per resume. Each slice short of the
/// end reports further on against one total, and every slice of the
/// write sends its delta. The last one reports the report instead, and
/// the document holds what a whole import holds.
#[test]
fn a_large_import_lands_one_slice_at_a_time() {
    let mut state = document();
    let converter = host_converter();
    let first = state.convert_in_place(import(file(100)), Ok(&converter));
    let started = progress_of(&first).expect("the first slice reports");
    assert!(!completed(&first));
    assert!(state.has_pending_work());
    let (mut reached, total) = (started.done(), started.total());
    let mut slices = 1;
    let last = loop {
        let out = state.resume_in_place();
        slices += 1;
        match progress_of(&out) {
            Some(progress) => {
                assert_eq!(progress.total(), total, "one total");
                assert!(progress.done() > reached, "a slice reports further on");
                assert!(progress.done() < total);
                reached = progress.done();
                assert!(!completed(&out));
            }
            None => break out,
        }
    };
    assert!(completed(&last), "the last slice answers the report");
    assert!(!state.has_pending_work());
    assert!(slices > 4, "the import took {slices} slices");
    let texts = texts(&state);
    assert_eq!(texts.len(), 100, "the blank paragraph gave way");
    assert_eq!(
        texts.first().map(String::as_str),
        Some("Paragraph 0 of a long imported file.")
    );
}

/// `PROSE-IO-048`: each slice of the write sends the delta it wrote,
/// so a peer sees the file land block by block.
#[test]
fn every_slice_of_the_write_sends_its_delta() {
    let mut state = document();
    let converter = host_converter();
    let _ = state.convert_in_place(import(file(100)), Ok(&converter));
    let mut deltas = 0;
    while state.has_pending_work() {
        deltas += usize::from(state.resume_in_place().update.is_some());
    }
    assert!(deltas > 2, "{deltas} deltas");
}

/// `PROSE-IO-101`: a command that writes nothing, a scroll or a count,
/// is served between two slices, and the import still runs.
#[test]
fn a_scroll_between_two_slices_is_served_and_the_import_still_runs() {
    let mut state = document();
    let converter = host_converter();
    let _ = state.convert_in_place(import(file(100)), Ok(&converter));
    while progress_of(&state.resume_in_place())
        .is_some_and(|p| p.done() < p.total().minus(Count::new(60)))
    {}
    let blocks = state.root_blocks().len();
    let scroll = state.handle_view_command(ProseCommand::ShowPages {
        first: Pos::<Page>::ZERO,
        last: Pos::<Page>::new(2),
    });
    assert!(!completed(&scroll));
    assert!(scroll.update.is_none(), "a scroll writes nothing");
    assert!(state.has_pending_work(), "the import still runs");
    assert_eq!(state.root_blocks().len(), blocks);
    let count = state.handle_view_command(ProseCommand::CountWords);
    assert!(count.update.is_none());
    assert!(state.has_pending_work(), "the import still runs");
}

/// `PROSE-IO-100`, `PROSE-IO-051`: an edit mid-import lands the import
/// first, in the same answer, then the edit. The edit is one undo step
/// and the whole import is the step before it.
#[test]
fn an_edit_lands_the_import_first_and_undo_removes_it_whole() {
    let mut state = document();
    let block = state.root_blocks()[0];
    let _ = state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "Before".to_owned(),
    });
    let converter = host_converter();
    let _ = state.convert_in_place(import(file(100)), Ok(&converter));
    // Into the write: some blocks of the file already landed.
    while state.root_blocks().len() < 20 {
        let _ = state.resume_in_place();
    }
    let edit = state.handle_view_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::new(6),
        text: "!".to_owned(),
    });
    assert!(completed(&edit), "the import landed in the edit's answer");
    assert!(edit.update.is_some());
    assert!(!state.has_pending_work());
    assert_eq!(state.root_blocks().len(), 101);
    assert_eq!(state.text_of(&block).as_deref(), Some("Before!"));
    let _ = state.handle_command(ProseCommand::Undo);
    assert_eq!(
        state.text_of(&block).as_deref(),
        Some("Before"),
        "the edit went alone"
    );
    assert_eq!(state.root_blocks().len(), 101, "the import stays");
    let _ = state.handle_command(ProseCommand::Undo);
    assert_eq!(
        state.root_blocks(),
        vec![block],
        "one undo took the file back"
    );
}

/// `PROSE-IO-057`, `PROSE-IO-048`: a large export walks one slice in the
/// command and one per resume. Each slice short of the end reports
/// further on against one total, and the last one answers the file the
/// whole walk writes. The export writes nothing.
#[test]
fn a_large_export_walks_one_slice_at_a_time() {
    let mut state = imported(200);
    let converter = host_converter();
    let whole =
        crate::logic::interop::markdown::write(&state.walk(), MarkdownFlavor::Gfm, &converter)
            .map(|(file, _)| String::from_utf8_lossy(file.as_bytes()).into_owned())
            .expect("the whole walk writes");
    let vv = state.doc.oplog_vv();
    let first = state.convert_in_place(export(), Ok(&converter));
    let started = progress_of(&first).expect("the first slice reports");
    assert_eq!(started.total(), Count::new(200));
    let mut reached = started.done();
    let last = loop {
        let out = state.resume_in_place();
        match progress_of(&out) {
            Some(progress) => {
                assert_eq!(progress.total(), started.total(), "one total");
                assert!(progress.done() > reached, "a slice reports further on");
                reached = progress.done();
            }
            None => break out,
        }
    };
    assert_eq!(file_of(&last), Some(whole));
    assert!(last.update.is_none());
    assert_eq!(state.doc.oplog_vv(), vv, "the export wrote nothing");
}

/// `PROSE-IO-100`: a picture stored for a paste lands the import first too,
/// though no command carries its write. One undo then takes it back alone.
#[test]
fn a_stored_paste_lands_the_import_first() {
    use ambre_core::Payload;
    let mut source = document();
    source.set_document_id(ambre_core::id::Id::mint());
    source.handle_command(ProseCommand::InsertImage {
        parent_id: None,
        after_id: Some(source.root_blocks()[0]),
        content_hash: crate::logic::tests::hash_of('a'),
        alt: ambre_core::Validated::default(),
        size: ambre_core::Size::new(ambre_core::Px::new(4.0), ambre_core::Px::new(4.0)),
    });
    let picture = source.root_blocks()[1];
    source.handle_command(ProseCommand::CopyPicture(
        ambre_bus::CopyTicket::FIRST,
        picture,
    ));
    let mut copy = source.take_copied_pictures().expect("a copy");
    copy.take_file(Some(Payload::new(crate::logic::tests::png(3, 3))));
    let Some(ProseEvent::Clipboard { payload, .. }) = copy.completed() else {
        panic!("a copy answers with the clipboard");
    };
    let mut state = document();
    let block = state.root_blocks()[0];
    let _ = state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "Before".to_owned(),
    });
    let _ = state.handle_command(ProseCommand::Paste {
        at: (block, Pos::<DocChar>::ZERO),
        over: None,
        text: String::new(),
        html: None,
        payload: Some(payload),
    });
    let [crate::message::MediaRequest::Upload { id, .. }] = state.take_media_requests()[..] else {
        panic!("one upload");
    };
    let _ = state.convert_in_place(import(file(100)), Ok(&host_converter()));
    while state.root_blocks().len() < 20 {
        let _ = state.resume_in_place();
    }
    let stored = state
        .handle_media_event(
            id,
            ambre_bus::rest::RestEvent::MediaUploaded {
                document_id: ambre_core::id::Id::mint(),
                content_hash: crate::logic::tests::hash_of('f'),
            },
        )
        .expect("the answer is this document's");
    assert!(completed(&stored), "the import landed in the same answer");
    assert_eq!(state.root_blocks().len(), 102);
    let _ = state.handle_command(ProseCommand::Undo);
    assert_eq!(state.root_blocks().len(), 101, "the import stays");
}

/// `PROSE-IO-100`: an edit mid-export lands the walk first. The file
/// holds the document as it stood when the user asked, and the next pass
/// hands it over through the module.
#[test]
fn an_edit_mid_export_leaves_the_file_as_asked() {
    let mut state = imported(200);
    let converter = host_converter();
    let first = state.convert_in_place(export(), Ok(&converter));
    assert!(progress_of(&first).is_some());
    let last = *state.root_blocks().last().expect("a block");
    let edit = state.handle_view_command(ProseCommand::InsertText {
        block_id: last,
        pos: Pos::<DocChar>::ZERO,
        text: "LATER ".to_owned(),
    });
    assert!(edit.update.is_some(), "the edit is served");
    assert!(
        !state.has_pending_work(),
        "the walk landed, and its form left for the converter thread"
    );
    let mut written = ProseOutcome::nothing();
    state.serve_files(&mut written);
    let file = file_of(&written).expect("the thread's answer hands the file over");
    assert!(file.contains("Paragraph 199 of"));
    assert!(!file.contains("LATER"), "the edit came after the walk");
}

/// The Logic thread settles a running import before a remote delta or a
/// close. A settle lands it whole, and answers its delta and its report.
#[test]
fn a_settle_lands_the_rest_at_once() {
    let mut state = document();
    let converter = host_converter();
    let _ = state.convert_in_place(import(file(100)), Ok(&converter));
    let settled = state.settle_in_place();
    assert!(completed(&settled));
    assert!(settled.update.is_some());
    assert!(
        settled.display.iter().any(|e| matches!(
            e,
            ProseEvent::UndoState {
                undo: ambre_core::Availability::Enabled,
                ..
            }
        )),
        "the chrome learns the import can be undone"
    );
    assert_eq!(state.root_blocks().len(), 100);
}

/// Whether `outcome` answers the refusal of an import the document
/// refused midway (`PROSE-IO-112`).
fn refused_midway(outcome: &ProseOutcome) -> bool {
    outcome.display.iter().any(|event| {
        matches!(
            event,
            ProseEvent::Interop(InteropAnswer::Failed(ambre_bus::interop::InteropFailure {
                direction: Direction::Import,
                error: InteropError::Stopped(ambre_core::StopCause::WriteRefused),
            }))
        )
    })
}

/// An author who typed one paragraph, and a peer who holds it.
fn author_and_peer() -> (ProseState, ProseState) {
    let mut author = document();
    let block = author.root_blocks()[0];
    let _ = author.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "Kept".to_owned(),
    });
    let mut peer = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document is built");
    peer.import_snapshot(&author.export_snapshot())
        .expect("the seed imports");
    (author, peer)
}

/// Hand `peer` the delta `outcome` sends, if any.
fn forward(outcome: &ProseOutcome, peer: &mut ProseState) {
    if let Some(delta) = &outcome.update {
        let _ = peer.apply_remote(delta);
    }
}

/// `PROSE-IO-112`: the engine refuses a write in the third slice, after
/// two slices reached the peer. The author sees the refusal, and the
/// author and the peer both read the document as it was. No redo writes
/// the partial import again, and the step before the import stays.
#[test]
fn an_engine_error_midway_takes_the_import_back_on_every_peer() {
    let (mut author, mut peer) = author_and_peer();
    let before = author.shape();
    assert_eq!(peer.shape(), before);
    fault::arm(Count::new(IMPORT_SLICE.get() * 2 + 5));
    let converter = host_converter();
    let mut outcomes = vec![author.convert_in_place(import(file(100)), Ok(&converter))];
    forward(&outcomes[0], &mut peer);
    let mut most = peer.shape().blocks();
    while author.has_pending_work() {
        let out = author.resume_in_place();
        forward(&out, &mut peer);
        most = most.max(peer.shape().blocks());
        outcomes.push(out);
    }
    assert!(
        most > before.blocks().plus(Count::new(20)),
        "two slices reached the peer"
    );
    assert!(
        outcomes.iter().any(refused_midway),
        "the author sees the refusal"
    );
    assert!(!outcomes.iter().any(completed));
    assert_eq!(author.shape(), before);
    assert_eq!(peer.shape(), before, "the peer received the undo");
    assert_eq!(
        author.history.can_redo(),
        ambre_core::Availability::Disabled
    );
    let _ = author.handle_command(ProseCommand::Undo);
    let block = author.root_blocks()[0];
    assert_eq!(author.text_of(&block).as_deref(), Some(""));
}

/// Run the import of `file(100)` to its end, the fault armed at `at`.
/// `between` runs after the first slice. Every delta reaches `peer`.
/// Answers the outcomes and the most blocks the peer held.
fn run_refused(
    author: &mut ProseState,
    peer: &mut ProseState,
    at: Count<Steps>,
    between: impl FnOnce(&mut ProseState, &mut ProseState),
) -> (Vec<ProseOutcome>, Count<crate::logic::fuzz::Level>) {
    fault::arm(at);
    let converter = host_converter();
    let first = author.convert_in_place(import(file(100)), Ok(&converter));
    forward(&first, peer);
    between(author, peer);
    let mut most = peer.shape().blocks();
    let mut outcomes = vec![first];
    while author.has_pending_work() {
        let out = author.resume_in_place();
        forward(&out, peer);
        most = most.max(peer.shape().blocks());
        outcomes.push(out);
    }
    (outcomes, most)
}

/// `PROSE-IO-113`: a commit the history cannot replay clears it after
/// the first slice reached the peer. The refusal in the third slice
/// finds no step to withdraw, and the import still leaves both peers as
/// they were. No undo or redo brings the partial import back.
#[test]
fn a_refusal_after_the_history_was_cleared_takes_the_import_back_on_every_peer() {
    let (mut author, mut peer) = author_and_peer();
    let before = author.shape();
    let (outcomes, most) = run_refused(
        &mut author,
        &mut peer,
        Count::new(IMPORT_SLICE.get() * 2 + 5),
        lose_history,
    );
    assert!(most > before.blocks().plus(Count::new(20)));
    assert!(outcomes.iter().any(refused_midway));
    assert_eq!(author.shape(), before);
    assert_eq!(peer.shape(), before, "the peer received the take-back");
    let _ = author.handle_command(ProseCommand::Undo);
    let _ = author.handle_command(ProseCommand::Redo);
    assert_eq!(author.shape(), before);
}

/// A local commit the history cannot replay, a counter. It stands in for
/// a write of the import that no step replays, and it writes no block.
fn lose_history(author: &mut ProseState, _: &mut ProseState) {
    author
        .doc
        .get_counter("lost")
        .increment(1.0)
        .expect("a counter counts");
    author.doc.commit();
}

/// The peer types "!" after "Kept", and the author receives it.
fn peer_edit(author: &mut ProseState, peer: &mut ProseState) {
    let block = peer.root_blocks()[0];
    let edit = peer.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::new(4),
        text: "!".to_owned(),
    });
    forward(&edit, author);
}

/// `PROSE-IO-120`: a refused import leaves the history as it stood
/// before the import, whichever way the refusal finds the history. The
/// typing before the import undoes on both peers and redoes, and no step
/// of the import stays.
#[test]
fn a_refused_import_leaves_the_history_as_it_stood() {
    type Between = fn(&mut ProseState, &mut ProseState);
    let cases: [(&str, Between, &str); 3] = [
        ("the import's step held", |_, _| {}, ""),
        ("the history lost midway", lose_history, ""),
        ("a peer's edit ended the step", peer_edit, "!"),
    ];
    for (case, between, undone) in cases {
        let (mut author, mut peer) = author_and_peer();
        let depth = author.history.depth();
        let (outcomes, most) = run_refused(
            &mut author,
            &mut peer,
            Count::new(IMPORT_SLICE.get() * 2 + 5),
            between,
        );
        assert!(most.get() > 20, "{case}: slices reached the peer");
        assert!(outcomes.iter().any(refused_midway), "{case}");
        assert_eq!(author.history.depth(), depth, "{case}");
        assert_eq!(
            author.history.can_redo(),
            ambre_core::Availability::Disabled,
            "{case}"
        );
        let undo = author.handle_command(ProseCommand::Undo);
        forward(&undo, &mut peer);
        let roots = author.root_blocks();
        assert_eq!(roots.len(), 1, "{case}: no block of the import stayed");
        assert_eq!(author.text_of(&roots[0]).as_deref(), Some(undone), "{case}");
        assert_eq!(author.shape(), peer.shape(), "{case}: the peer undid too");
        let _ = author.handle_command(ProseCommand::Undo);
        assert_eq!(author.text_of(&roots[0]).as_deref(), Some(undone), "{case}");
        let _ = author.handle_command(ProseCommand::Redo);
        let redone = format!("Kept{undone}");
        assert_eq!(
            author.text_of(&roots[0]).as_deref(),
            Some(redone.as_str()),
            "{case}"
        );
    }
}

/// `PROSE-IO-120`: the redo side stands too. The typing undone before
/// the import redoes after the refusal.
#[test]
fn a_refused_import_keeps_the_redo_side() {
    let (mut author, mut peer) = author_and_peer();
    let undo = author.handle_command(ProseCommand::Undo);
    forward(&undo, &mut peer);
    let (outcomes, _) = run_refused(
        &mut author,
        &mut peer,
        Count::new(IMPORT_SLICE.get() * 2 + 5),
        lose_history,
    );
    assert!(outcomes.iter().any(refused_midway));
    let roots = author.root_blocks();
    assert_eq!(roots.len(), 1, "no block of the import stayed");
    assert_eq!(author.text_of(&roots[0]).as_deref(), Some(""));
    let _ = author.handle_command(ProseCommand::Redo);
    assert_eq!(author.text_of(&roots[0]).as_deref(), Some("Kept"));
}

/// `PROSE-IO-113`: a peer's edit lands between two slices. The refusal
/// still leaves both peers as they were, the peer's edit kept.
#[test]
fn a_refusal_after_a_peer_edit_ended_the_step_keeps_only_the_edit() {
    let (mut author, mut peer) = author_and_peer();
    let (outcomes, _) = run_refused(
        &mut author,
        &mut peer,
        Count::new(IMPORT_SLICE.get() * 2 + 5),
        peer_edit,
    );
    assert!(outcomes.iter().any(refused_midway));
    assert_eq!(author.shape(), peer.shape());
    let roots = author.root_blocks();
    assert_eq!(roots.len(), 1, "no block of the import stayed");
    assert_eq!(author.text_of(&roots[0]).as_deref(), Some("Kept!"));
}

/// `PROSE-IO-112`: a refusal in the first slice takes back the writes it
/// left pending. No slice committed yet, and the step of the command
/// before the import stays.
#[test]
fn an_engine_error_in_the_first_slice_keeps_the_step_before_it() {
    let (mut author, mut peer) = author_and_peer();
    let before = author.shape();
    let depth = author.history.depth();
    fault::arm(Count::new(5));
    let converter = host_converter();
    let out = author.convert_in_place(import(file(100)), Ok(&converter));
    forward(&out, &mut peer);
    assert!(refused_midway(&out));
    assert!(!author.has_pending_work());
    assert_eq!(author.shape(), before);
    assert_eq!(peer.shape(), before);
    assert_eq!(author.history.depth(), depth);
}

/// `PROSE-IO-112`: an edit lands the rest of the import first, and the
/// document refuses it there. The edit's answer carries
/// the refusal, and the edit lands on the document as it was.
#[test]
fn an_import_refused_while_an_edit_lands_it_leaves_the_edit_alone() {
    let (mut author, mut peer) = author_and_peer();
    let block = author.root_blocks()[0];
    fault::arm(Count::new(IMPORT_SLICE.get() + 3));
    let converter = host_converter();
    let first = author.convert_in_place(import(file(100)), Ok(&converter));
    forward(&first, &mut peer);
    let edit = author.handle_view_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::new(4),
        text: "!".to_owned(),
    });
    forward(&edit, &mut peer);
    assert!(refused_midway(&edit));
    assert!(!author.has_pending_work());
    assert_eq!(author.shape(), peer.shape());
    let roots = author.root_blocks();
    assert_eq!(roots.len(), 1, "no block of the import stayed");
    assert_eq!(author.text_of(&roots[0]).as_deref(), Some("Kept!"));
}
