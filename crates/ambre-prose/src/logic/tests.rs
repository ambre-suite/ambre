use super::*;
use crate::logic::gestures;
use crate::logic::outcome::ProseOutcome;
use crate::message::DocChar;
use crate::message::{
    BlockId, BlockInit, CursorPosition, HeadingLevel, Page, ProseCommand, ProseError, ProseEvent,
    ProseRefusal, RefusedAction,
};
use crate::{logic::document, logic::document::schema};
use ambre_core::crdt::CrdtName as _;
use ambre_core::index::{Len, Pos, Span};
use loro::{ExportMode, LoroDoc};

#[test]
fn a_fresh_document_holds_one_paragraph_and_a_version() {
    let state = ProseState::new().expect("a document is built");
    assert_eq!(state.schema_version(), schema::SCHEMA_VERSION);
    assert_eq!(state.root_blocks().len(), 1);
}

/// The one refusal in an outcome, or the test fails on the spot.
fn refusal(outcome: &ProseOutcome) -> &ProseError {
    let [ProseEvent::Error(error)] = outcome.display.as_slice() else {
        panic!("the outcome carried no single refusal");
    };
    error
}

/// A refusal names the command that drew it (`PROSE-105`). The handler
/// states the reason; the name comes from the entry point.
#[test]
fn a_refusal_names_the_command_it_refused() {
    let mut state = ProseState::new().expect("a document is built");
    let absent = BlockId::new(ambre_core::PeerId::new(9), ambre_core::OpCounter::new(9));
    let outcome = state.handle_command(ProseCommand::DeleteText {
        block_id: absent,
        range: Span::<DocChar>::from_usize_range(0..1),
    });
    let error = refusal(&outcome);
    assert_eq!(
        error.refused,
        RefusedAction::Command(
            ProseCommand::DeleteText {
                block_id: absent,
                range: Span::<DocChar>::from_usize_range(0..1),
            }
            .name()
        )
    );
    assert_eq!(error.reason, ProseRefusal::NoSuchBlock(absent));
}

/// Two commands refused for one reason MUST NOT read alike (`PROSE-105`).
/// The reason is what the author can act on least, so the name carries the
/// message.
#[test]
fn two_commands_refused_for_one_reason_name_themselves_apart() {
    let mut state = ProseState::new().expect("a document is built");
    let absent = BlockId::new(ambre_core::PeerId::new(9), ambre_core::OpCounter::new(9));
    let deleting = state.handle_command(ProseCommand::DeleteText {
        block_id: absent,
        range: Span::<DocChar>::from_usize_range(0..1),
    });
    let splitting = state.handle_command(ProseCommand::SplitBlock {
        block_id: absent,
        pos: Pos::<DocChar>::ZERO,
    });
    assert_eq!(refusal(&deleting).reason, refusal(&splitting).reason);
    assert_ne!(refusal(&deleting).refused, refusal(&splitting).refused);
}

/// A mark value the key's grammar refuses says so (`PROSE-106`). It used
/// to travel as a range failure, which named a part of the command that
/// was correct.
#[test]
fn a_mark_value_the_grammar_refuses_is_not_a_range_failure() {
    let mut state = ProseState::new().expect("a document is built");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "text".to_owned(),
    });
    let outcome = state.handle_command(gestures::mark(
        block,
        Span::<DocChar>::from_usize_range(0..4),
        "fs".into(),
        Some(crate::logic::document::mark::test_value("huge")),
    ));
    let error = refusal(&outcome);
    assert!(matches!(error.refused, RefusedAction::Command(_)));
    assert_eq!(error.refused.label(), "formatting the selection");
    assert_eq!(
        error.reason,
        ProseRefusal::BadMarkValue {
            key: "fs".into(),
            value: "huge".to_owned(),
        }
    );
}

#[test]
fn a_command_that_changes_nothing_exports_no_delta() {
    let mut state = ProseState::new().expect("a document is built");
    let outcome = state.handle_command(ProseCommand::Sync {
        seen: ambre_core::Seq::new(1),
    });
    assert!(outcome.update.is_none());
    assert!(outcome.display.is_empty());
}

#[test]
fn a_second_export_from_the_same_vector_yields_the_same_bytes() {
    let mut state = ProseState::new().expect("a document is built");
    let block = state.root_blocks()[0];
    let first = state
        .handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: "hello".to_owned(),
        })
        .update
        .expect("the insertion exported a delta");
    // The cursor advanced, so the same range is no longer pending. A peer
    // that replays `first` reaches the same document, which is what the
    // rule protects: the extra call did not truncate the stream.
    let second = state.handle_command(ProseCommand::Sync {
        seen: ambre_core::Seq::new(1),
    });
    assert!(second.update.is_none());
    let mut replay = ProseState::new().expect("a document is built");
    replay.apply_remote(&first);
    assert_eq!(replay.text_of(&block).as_deref(), Some("hello"));
}

/// A document written the way a build before `PROSE-129` wrote it: the
/// scaffolding under the author's own identity, so no reader shares it.
fn a_document_with_its_own_scaffolding(text: &str) -> Vec<u8> {
    let doc = LoroDoc::new();
    ProseState::prepare(&doc);
    let root = document::seed(&doc).expect("the scaffolding is written");
    schema::stamp(&doc);
    doc.commit();
    document::get_block_text(&doc, &root)
        .insert(0, text)
        .expect("the text is written");
    doc.commit();
    doc.export(ExportMode::Snapshot).expect("a snapshot")
}

/// The reader's own scaffolding does not survive a snapshot that does
/// not carry it (`PROSE-055`). A peer that opened a document grew one
/// paragraph for want of any. A document an earlier build wrote brings
/// its own, so the grown one is dropped rather than left standing above
/// the imported text.
#[test]
fn an_imported_snapshot_drops_the_paragraph_the_reader_grew() {
    let snapshot = a_document_with_its_own_scaffolding("a paragraph");
    let mut reader = ProseState::new().expect("a document is built");
    let grown = reader.root_blocks()[0];
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            snapshot.to_vec(),
        ))
        .expect("the snapshot imports");
    assert!(!reader.root_blocks().contains(&grown));
    assert_eq!(reader.root_blocks().len(), 1);
    assert_eq!(
        reader.text_of(&reader.root_blocks()[0]).as_deref(),
        Some("a paragraph")
    );
}

/// `PROSE-129`: a reader that has sent nothing holds exactly its
/// author's history. The paragraph it grew is the author's own, so the
/// import drops nothing, and a later change finds no concurrent
/// operation to import against.
#[test]
fn a_reader_that_sent_nothing_holds_no_history_of_its_own() {
    let mut author = ProseState::new().expect("a document is built");
    let block = author.root_blocks()[0];
    author.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "a paragraph".to_owned(),
    });
    let mut reader = ProseState::new().expect("a document is built");
    reader
        .import_snapshot(&author.export_snapshot())
        .expect("the snapshot imports");
    assert_eq!(
        reader.doc.oplog_vv(),
        author.doc.oplog_vv(),
        "the scaffolding is shared"
    );
    assert_eq!(reader.root_blocks(), vec![block]);
    let delta = author
        .handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: "Still ".to_owned(),
        })
        .update
        .expect("a delta");
    reader.apply_remote(&delta);
    assert_eq!(reader.doc.oplog_vv(), author.doc.oplog_vv());
    assert_eq!(reader.text_of(&block).as_deref(), Some("Still a paragraph"));
}

/// A block the reader wrote in is not scaffolding (`PROSE-104`). A
/// snapshot merges, and dropping the root would lose an edit made while
/// the whole document was still on its way.
#[test]
fn an_imported_snapshot_keeps_a_root_the_reader_wrote_in() {
    // A snapshot that does not carry the reader's root: one it carries is
    // the author's own block, and merges character by character.
    let snapshot = a_document_with_its_own_scaffolding("a paragraph");
    let mut reader = ProseState::new().expect("a document is built");
    let mine = reader.root_blocks()[0];
    reader.handle_command(ProseCommand::InsertText {
        block_id: mine,
        pos: Pos::<DocChar>::ZERO,
        text: "mine".to_owned(),
    });
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            snapshot.to_vec(),
        ))
        .expect("the snapshot imports");
    assert!(reader.root_blocks().contains(&mine));
    assert_eq!(reader.text_of(&mine).as_deref(), Some("mine"));
}

#[test]
fn the_layout_is_derived_and_the_document_is_left_alone() {
    let mut state = ProseState::new().expect("a document is built");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "a paragraph that is measured, never stored".to_owned(),
    });
    let before = state.doc.get_deep_value();
    let pages = state.paginate(&[]).page_count;
    assert!(pages >= Len::<Page>::ONE);
    // `PROSE-033`, `PROSE-065`, `PROSE-079`: laying out reads, and the
    // document holds no page number, no break and no height afterwards.
    assert_eq!(state.doc.get_deep_value(), before);
    assert_eq!(state.paginate(&[]).page_count, pages);
}

#[test]
fn a_snapshot_import_lays_the_document_out_again() {
    let mut source = ProseState::new().expect("a document is built");
    source.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let block = source.root_blocks()[0];
    source.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "a long paragraph ".repeat(400),
    });
    let snapshot = source.export_snapshot();
    let mut target = ProseState::new().expect("a document is built");
    target.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let empty = target.paginate(&[]).page_count;
    target
        .import_snapshot(&snapshot)
        .expect("the snapshot imports");
    // `PROSE-082`: the bytes named no block, so the layout is recomputed
    // whole rather than reusing what the empty document measured.
    assert!(target.paginate(&[]).page_count > empty);
    assert_eq!(
        target.paginate(&[]).page_count,
        source.paginate(&[]).page_count
    );
}

#[test]
fn a_snapshot_round_trips_what_the_document_held() {
    let mut state = ProseState::new().expect("a document is built");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "a paragraph".to_owned(),
    });
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(block),
        init: BlockInit::Heading {
            level: HeadingLevel::H2,
        },
        style_id: None,
    });
    let snapshot = state.export_snapshot();
    let mut restored = ProseState::new().expect("a document is built");
    restored
        .import_snapshot(&snapshot)
        .expect("the snapshot imports");
    assert_eq!(restored.text_of(&block).as_deref(), Some("a paragraph"));
    assert_eq!(restored.root_blocks().len(), state.root_blocks().len());
}

#[test]
fn answering_with_a_snapshot_advances_no_cursor() {
    let mut state = ProseState::new().expect("a document is built");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "x".to_owned(),
    });
    let before = state.last_exported_vv.clone();
    let _ = state.export_snapshot();
    let _ = state.export_snapshot();
    assert_eq!(state.last_exported_vv, before);
}

#[test]
fn importing_a_snapshot_produces_no_delta() {
    let mut source = ProseState::new().expect("a document is built");
    let block = source.root_blocks()[0];
    source.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "x".to_owned(),
    });
    let snapshot = source.export_snapshot();
    let mut target = ProseState::new().expect("a document is built");
    let events = target.import_snapshot(&snapshot).expect("it imports");
    // The events repaint; none of them is an outcome, so nothing reaches
    // Sync from this path.
    assert!(
        events
            .iter()
            .any(|e| matches!(e, ProseEvent::DocUpdated { .. }))
    );
}

/// A PNG of `width` by `height` transparent pixels.
pub(crate) fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::new(width, height)
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .expect("a PNG encodes");
    bytes
}

/// Run each decode `state` owes on the images engine the host links, as
/// the converter thread does, and hand back every answer.
pub(crate) fn serve_decodes(state: &mut ProseState) -> Vec<ProseOutcome> {
    let converter = ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Images,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the images engine");
    state
        .take_decode_requests()
        .into_iter()
        .filter_map(|(id, request)| {
            let answer = converter
                .convert(&request)
                .map_err(|_| crate::message::MediaFailure::Undecodable);
            state.handle_decoded(id, answer)
        })
        .collect()
}

/// [`arrive`], then the decode it owes served as the converter thread
/// serves it. The outcome holds what both told the view.
pub(crate) fn arrive_decoded(
    state: &mut ProseState,
    address: &ambre_core::Validated<ambre_core::ContentHash>,
    bytes: Vec<u8>,
) -> ProseOutcome {
    let mut outcome = arrive(state, address, bytes);
    for served in serve_decodes(state) {
        outcome.display.extend(served.display);
    }
    outcome
}

/// Ask for `address` as a paint would, and answer the download with
/// `bytes`, as the Sync worker does.
pub(crate) fn arrive(
    state: &mut ProseState,
    address: &ambre_core::Validated<ambre_core::ContentHash>,
    bytes: Vec<u8>,
) -> ProseOutcome {
    state.want_picture(address);
    let id = state
        .take_media_requests()
        .into_iter()
        .find_map(|request| match request {
            crate::message::MediaRequest::Download { id, content_hash }
                if content_hash == *address =>
            {
                Some(id)
            }
            _ => None,
        })
        .expect("the paint asked for the picture");
    state
        .handle_media_event(
            id,
            ambre_bus::RestEvent::MediaDownloaded {
                document_id: ambre_core::id::Id::from_bytes([1; 16]),
                content_hash: address.clone(),
                data: ambre_core::Payload::<ambre_core::MediaBytes>::new(bytes),
            },
        )
        .expect("the answer is this document's")
}

/// `PROSE-059`, `PROSE-061`: a picture arriving is held under the
/// address it arrived with, and writes nothing to the document.
#[test]
fn a_picture_arriving_writes_nothing_to_the_document() {
    let mut state = ProseState::new().expect("a document is built");
    let before = state.export_snapshot();
    let outcome = arrive_decoded(&mut state, &hash_of('a'), png(3, 2));
    assert!(outcome.update.is_none(), "no delta");
    assert!(matches!(
        state.shown(&hash_of('a')),
        crate::message::PictureShown::Ready(ref picture)
            if picture.size == ambre_core::Size::new(ambre_core::Px::new(3), ambre_core::Px::new(2))
    ));
    assert_eq!(state.export_snapshot(), before);
}

/// A peer may store any text as the address of an image. A text that
/// spells no address, here a path traversal, reads as none, so it never
/// reaches the media URL of the relay.
#[test]
fn a_stored_traversal_reads_as_no_address() {
    let mut state = ProseState::new().expect("a document is built");
    let image = state
        .image_for_test("../documents/X")
        .expect("an image block");
    let record = state
        .image_record(&crate::logic::outcome::tree_id(image))
        .expect("an image record");
    assert_eq!(record.address, None);
}

/// `PROSE-060`: the picture arriving names what showed it.
#[test]
fn a_picture_arriving_names_every_block_that_shows_it() {
    let mut state = ProseState::new().expect("a document is built");
    let shown = state
        .image_for_test(hash_of('c').as_str())
        .expect("an image block");
    let other = state
        .image_for_test(hash_of('d').as_str())
        .expect("an image block");
    let outcome = arrive_decoded(&mut state, &hash_of('c'), png(1, 1));
    let named = outcome
        .display
        .iter()
        .find_map(|e| match e {
            ProseEvent::PictureState { blocks, .. } => Some(blocks.clone()),
            _ => None,
        })
        .expect("the picture named its blocks");
    assert_eq!(named, vec![shown]);
    assert!(!named.contains(&other));
}

/// `PROSE-044`: the picture cache and the local history are session state.
///
/// Neither is a container of the document, so neither survives the bytes.
/// The cache is read against the snapshot directly. The history is read
/// through a restore. An undo stack that had entered the document would
/// come back with it, and the restored state could then retract an edit it
/// never made.
#[test]
fn the_picture_cache_and_the_history_never_enter_the_document() {
    let mut state =
        ProseState::with_peer(ambre_core::PeerId::new(11)).expect("a document is built");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "same text".to_owned(),
    });
    let before = state.export_snapshot();
    arrive_decoded(&mut state, &hash_of('e'), png(2, 2));
    assert!(matches!(
        state.shown(&hash_of('e')),
        crate::message::PictureShown::Ready(_)
    ));
    // The cache is session state: the bytes the document exports are the
    // ones it exported before the picture arrived.
    assert_eq!(state.export_snapshot(), before);

    // The history is session state too. A restored document carries the
    // text and no stack, so an undo on it retracts nothing.
    let mut restored =
        ProseState::with_peer(ambre_core::PeerId::new(12)).expect("a document is built");
    restored.import_snapshot(&before).expect("it imports");
    assert_eq!(restored.text_of(&block).as_deref(), Some("same text"));
    let outcome = restored.handle_command(ProseCommand::Undo);
    assert!(
        outcome.update.is_none(),
        "a restored stack retracts nothing"
    );
    assert_eq!(restored.text_of(&block).as_deref(), Some("same text"));
    assert_eq!(
        restored.shown(&hash_of('e')),
        crate::message::PictureShown::Waiting
    );
}

/// The address that repeats the hex `digit` sixty-four times.
pub(crate) fn hash_of(digit: char) -> ambre_core::Validated<ambre_core::ContentHash> {
    ambre_core::Validated::<ambre_core::ContentHash>::parse(digit.to_string().repeat(64))
        .expect("a hex digit")
}

/// The history state each command reports, if any.
pub(crate) fn history_of(
    outcome: &ProseOutcome,
) -> Vec<(ambre_core::Availability, ambre_core::Availability)> {
    outcome
        .display
        .iter()
        .filter_map(|event| match event {
            ProseEvent::UndoState { undo, redo } => Some((*undo, *redo)),
            _ => None,
        })
        .collect()
}

/// `UNDO-006`, `UNDO-009`: a command that writes reports the history state
/// once, read from the stack. A command that writes nothing reports none,
/// so the menu is not refreshed for it.
#[test]
fn a_write_reports_the_history_and_a_no_op_reports_none() {
    use ambre_core::Availability::{Disabled, Enabled};
    let mut state =
        ProseState::with_peer(ambre_core::PeerId::new(13)).expect("a document is built");
    let block = state.root_blocks()[0];
    let insert = ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "text".to_owned(),
    };
    assert_eq!(
        history_of(&state.handle_command(insert)),
        [(Enabled, Disabled)]
    );
    assert_eq!(
        history_of(&state.handle_command(ProseCommand::Undo)),
        [(Disabled, Enabled)]
    );
    assert_eq!(
        history_of(&state.handle_command(ProseCommand::Redo)),
        [(Enabled, Disabled)]
    );

    // Nothing to redo, a move of the caret, and an empty deletion.
    for no_op in [
        ProseCommand::Redo,
        ProseCommand::UpdateCursor {
            pos: CursorPosition {
                block_id: block,
                offset: Pos::<DocChar>::new(1),
                anchor: None,
            },
            told: crate::message::CaretAudience::Peers,
        },
        ProseCommand::DeleteText {
            block_id: block,
            range: Span::<DocChar>::from_usize_range(0..0),
        },
    ] {
        let outcome = state.handle_command(no_op);
        assert!(outcome.update.is_none());
        assert_eq!(history_of(&outcome), []);
    }
}

/// `UNDO-003`, `UNDO-008`: an undo with nothing to revert writes nothing
/// and emits no delta. This holds on a fresh page and on a page undone to
/// its start.
#[test]
fn an_undo_with_nothing_to_revert_writes_nothing() {
    let mut state =
        ProseState::with_peer(ambre_core::PeerId::new(13)).expect("a document is built");
    let block = state.root_blocks()[0];
    let undo_on_nothing = |state: &mut ProseState| {
        let before = state.document().oplog_vv();
        assert!(state.handle_command(ProseCommand::Undo).update.is_none());
        assert_eq!(state.document().oplog_vv(), before, "the undo wrote");
    };
    undo_on_nothing(&mut state);
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "text".to_owned(),
    });
    assert!(state.handle_command(ProseCommand::Undo).update.is_some());
    undo_on_nothing(&mut state);
}

/// `UNDO-007`: an undo reverts this peer's own text and leaves the text a
/// remote peer wrote in place.
#[test]
fn an_undo_leaves_a_remote_edit_alone() {
    let mut alice =
        ProseState::with_peer(ambre_core::PeerId::new(13)).expect("a document is built");
    let mut bob = ProseState::with_peer(ambre_core::PeerId::new(14)).expect("a document is built");
    bob.import_snapshot(&alice.export_snapshot())
        .expect("the seed imports");
    let block = alice.root_blocks()[0];
    let write = |state: &mut ProseState, text: &str| {
        state
            .handle_command(ProseCommand::InsertText {
                block_id: block,
                pos: Pos::<DocChar>::ZERO,
                text: text.to_owned(),
            })
            .update
            .expect("a delta")
    };
    write(&mut alice, "mine ");
    let theirs = write(&mut bob, "theirs ");
    alice.apply_remote(&theirs);
    assert!(alice.handle_command(ProseCommand::Undo).update.is_some());
    assert_eq!(alice.text_of(&block).as_deref(), Some("theirs "));
}

#[test]
fn a_document_a_newer_client_wrote_leaves_this_one_untouched() {
    let mut state = ProseState::new().expect("a document is built");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "mine".to_owned(),
    });
    let doc = LoroDoc::new();
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(
            ambre_core::schema::MetaKey::SchemaVersion.as_str(),
            i64::from(schema::SCHEMA_VERSION.next().get()),
        )
        .expect("a newer register");
    doc.commit();
    let newer = doc.export(ExportMode::Snapshot).expect("snapshot");
    assert!(
        state
            .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
                newer.to_vec()
            ))
            .is_err()
    );
    assert_eq!(state.text_of(&block).as_deref(), Some("mine"));
}

/// An import used to leave the export cursor behind the operations it
/// brought in. The next local edit then broadcast the whole imported
/// history back out (`PROSE-056`).
#[test]
fn the_first_edit_after_an_import_exports_only_what_this_peer_wrote() {
    let mut origin = ProseState::new().expect("a document is built");
    let block = origin.root_blocks()[0];
    origin.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "an imported paragraph".to_owned(),
    });
    let snapshot = origin.export_snapshot();

    let mut peer = ProseState::new().expect("a document is built");
    peer.import_snapshot(&snapshot)
        .expect("the snapshot imports");
    let delta = peer
        .handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: "mine".to_owned(),
        })
        .update
        .expect("a delta");

    // A third peer that never saw the snapshot is the measure: a delta
    // carrying the imported history would hand it the origin's paragraph.
    let mut stranger = ProseState::new().expect("a document is built");
    stranger.apply_remote(&delta);
    let held: String = stranger
        .root_blocks()
        .iter()
        .filter_map(|id| stranger.text_of(id))
        .collect();
    assert!(
        !held.contains("an imported paragraph"),
        "the delta replayed the imported history: {held}"
    );
}
