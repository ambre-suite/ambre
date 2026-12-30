use crate::logic::layout::run::RunChar;
use crate::message::DocChar;
use crate::message::{BlockId, FindMatch, ProseCommand, ProseEvent, TextEdit, WordCount};
use ambre_bus::interop::InteropAnswer;
use ambre_bus::{LogicCommand, Outbox, SendOutcome};
use ambre_core::id::{Document, Id};
use ambre_core::index::{Delta, Len, Pos, Span};
use ambre_core::{Instant, PageLoad};

/// The view's state carries the document's text in many fields, and its
/// `Debug` prints none of it.
#[test]
fn the_view_state_prints_lengths_and_counts_alone() {
    use crate::message::BlockInit;
    let (mut state, _) = crate::ui::tests::laid_out(1, 3);
    crate::ui::tests::append(&mut state, BlockInit::Paragraph, "unseen");
    let mut ui = super::ProseUiState::default();
    let _ = ui.apply_layout(state.shaped_layout());
    ui.composing = "composed".into();
    let block = state.root_blocks()[0];
    ui.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "drafted",
        &block,
        Pos::<crate::message::DocChar>::ZERO,
    );
    let printed = format!("{ui:?}");
    for secret in ["word", "unseen", "composed", "drafted"] {
        assert!(!printed.contains(secret), "{secret} in {printed}");
    }
    assert!(printed.contains(" 8 chars"), "{printed}");
}

/// `PROSE-IO-056`: a written file waits for the host once, with the media
/// type the Logic thread named.
#[test]
fn a_written_file_is_handed_to_the_host_once() {
    let mut state = ProseUiState::default();
    let filename = ambre_client_core::ExportFilename::named(
        "document",
        ambre_client_core::ExportExtension::Ambre,
    );
    state.apply_event(&ProseEvent::Interop(InteropAnswer::ExportReady {
        file: ambre_bus::interop::ExportedFile {
            filename: filename.clone(),
            media_type: ambre_core::MediaType::from("application/octet-stream"),
            data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(vec![1, 2, 3]),
        },
        report: crate::message::ConversionReport::new(
            ambre_bus::interop::Direction::Export,
            ambre_bus::interop::FileFormat::Ambre,
        ),
    }));
    assert_eq!(
        state.take_export(),
        Some(ExportFile {
            filename,
            media_type: ambre_core::MediaType::from("application/octet-stream"),
            bytes: ambre_core::Payload::<ambre_client_core::FileBytes>::new(vec![1, 2, 3]),
        })
    );
    assert_eq!(state.take_export(), None);
}

/// `PROSE-FEAT-312`: each figure has its label, in the order the status
/// bar shows them, and a count past a thousand reads grouped. The
/// characters read with the spaces (`PROSE-FEAT-120`). A selection stands
/// before them (`PROSE-FEAT-518`).
#[test]
fn the_status_bar_reads_the_words_the_characters_and_the_page() {
    let count = WordCount {
        words: ambre_core::Count::<crate::message::Words>::new(312),
        characters: ambre_core::Count::<crate::message::Graphemes>::new(1530),
        characters_with_spaces: ambre_core::Count::<crate::message::Graphemes>::new(1840),
        paragraphs: ambre_core::Count::<crate::message::Paragraphs>::new(3),
        pages: Len::<crate::message::Page>::new(2),
    };
    assert_eq!(
        super::status_figures(&count, None, Pos::<crate::message::Page>::new(0)).labels(),
        ["312 words", "1,840 characters", "page 1 of 2"]
    );
    // The selection stands before the document (`PROSE-FEAT-518`).
    let part = crate::message::SelectionCount {
        words: ambre_core::Count::<crate::message::Words>::new(1),
        characters: ambre_core::Count::<crate::message::Graphemes>::new(1041),
    };
    assert_eq!(
        super::status_figures(&count, Some(part), Pos::<crate::message::Page>::new(0)).labels(),
        ["1 of 312 words", "1,041 of 1,840 characters", "page 1 of 2"]
    );
    let one = WordCount {
        words: ambre_core::Count::<crate::message::Words>::new(1),
        characters: ambre_core::Count::<crate::message::Graphemes>::new(1),
        characters_with_spaces: ambre_core::Count::<crate::message::Graphemes>::new(1),
        pages: Len::<crate::message::Page>::ZERO,
        ..count
    };
    // A page past the count, or a count of none, reads the last page.
    assert_eq!(
        super::status_figures(&one, None, Pos::<crate::message::Page>::new(5)).labels(),
        ["1 word", "1 character", "page 1 of 1"]
    );
}

use super::*;
use ambre_bus::Port;

fn a_document() -> Id<Document> {
    Id::<Document>::from_bytes([7; 16])
}

#[test]
fn a_full_channel_drops_the_command_rather_than_holding_the_frame() {
    let (tx, _rx) = ambre_bus::conduit::local::<LogicCommand<ProseCommand>>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<1>());
    let outbox = Outbox::new(Port::direct(tx));
    assert_eq!(
        send_request(&outbox, a_document(), ProseCommand::CountWords),
        SendResult::Sent
    );
    // The channel holds one, so the second send finds it full. It answers
    // at once rather than parking this thread.
    assert_eq!(
        send_request(&outbox, a_document(), ProseCommand::CountWords),
        SendResult::Dropped
    );
    assert!(!outbox.is_busy());
}

#[test]
fn a_lossless_command_never_leaves_as_a_request() {
    let (tx, rx) = ambre_bus::conduit::local::<LogicCommand<ProseCommand>>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let outbox = Outbox::new(Port::direct(tx));
    assert_eq!(
        send_request(
            &outbox,
            a_document(),
            ProseCommand::Sync {
                seen: ambre_core::Seq::new(1),
            }
        ),
        SendResult::Dropped
    );
    assert!(rx.try_recv().is_err());
}

#[test]
fn a_full_channel_holds_an_edit_rather_than_the_frame() {
    let (tx, rx) = ambre_bus::conduit::local::<LogicCommand<ProseCommand>>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<1>());
    let mut outbox = Outbox::new(Port::direct(tx));
    assert_eq!(
        send_edit(
            &mut outbox,
            a_document(),
            ProseCommand::Sync {
                seen: ambre_core::Seq::new(1),
            }
        ),
        SendResult::Sent
    );
    // The channel holds one, so the second edit waits in the outbox. It
    // answers at once, and the edit is still on its way.
    let held = send_edit(
        &mut outbox,
        a_document(),
        ProseCommand::Sync {
            seen: ambre_core::Seq::new(1),
        },
    );
    assert_eq!(held, SendResult::Held);
    assert!(held.accepted());
    assert!(outbox.is_busy());
    assert!(rx.try_recv().is_ok());
    assert_eq!(outbox.flush(), SendOutcome::Sent);
    assert!(rx.try_recv().is_ok());
}

#[test]
fn a_closed_channel_is_told_apart_from_a_full_one() {
    let (tx, rx) = ambre_bus::conduit::local::<LogicCommand<ProseCommand>>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<1>());
    drop(rx);
    let mut outbox = Outbox::new(Port::direct(tx));
    assert_eq!(
        send_edit(
            &mut outbox,
            a_document(),
            ProseCommand::Sync {
                seen: ambre_core::Seq::new(1),
            }
        ),
        SendResult::Disconnected
    );
    assert_eq!(
        send_request(&outbox, a_document(), ProseCommand::CountWords),
        SendResult::Disconnected
    );
}

#[test]
fn the_draft_echo_never_reaches_the_wire() {
    let (tx, rx) = ambre_bus::conduit::local::<LogicCommand<ProseCommand>>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let block = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0));
    let mut state = ProseUiState::default();
    state.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "hel",
        &block,
        Pos::<DocChar>::ZERO,
    );
    send_edit(
        &mut Outbox::new(Port::direct(tx)),
        a_document(),
        ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: "hel".to_owned(),
        },
    );
    let sent = rx.try_recv().expect("the command crossed");
    let LogicCommand::App { command, .. } = sent else {
        panic!("the envelope carries the command");
    };
    // The draft is still held here, and the wire carries the typed command
    // rather than the echo.
    assert!(!state.draft.is_empty());
    assert!(matches!(command, ProseCommand::InsertText { .. }));
}

#[test]
fn a_confirming_change_clears_the_draft_it_covers() {
    let block = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0));
    let mut state = ProseUiState::default();
    state.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "hel",
        &block,
        Pos::<DocChar>::ZERO,
    );
    // A change alone keeps the draft: the text is not laid out yet.
    state.apply_event(&ProseEvent::DocUpdated {
        payload: ambre_core::LoroPayload::Delta(
            ambre_core::Payload::<ambre_core::DeltaBytes>::new(vec![1]),
        ),
    });
    assert_eq!(state.draft.text_of(block, ""), "hel");
    let typed = TextEdit {
        block_id: block,
        at: Pos::<DocChar>::ZERO,
        delta: Delta::<DocChar>::new(3),
    };
    state.inflight.push_back(typed);
    state.apply_event(&ProseEvent::TextChanged {
        origin: crate::message::ChangeOrigin::Local,
        seq: ambre_core::Seq::ZERO,
        acked: ambre_core::Seq::<crate::message::TextAck>::nth(1),
        edits: vec![typed.into()],
        removed: Vec::new(),
    });
    assert!(state.inflight.is_empty());
    assert_eq!(state.draft.text_of(block, ""), "hel");
    state.draft.laid();
    assert!(state.draft.is_empty());
}

#[test]
fn an_event_carrying_no_change_leaves_the_draft_alone() {
    let block = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0));
    let mut state = ProseUiState::default();
    state.draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "hel",
        &block,
        Pos::<DocChar>::ZERO,
    );
    state.apply_event(&ProseEvent::PictureState {
        content_hash: ambre_core::Validated::<ambre_core::ContentHash>::parse("a".repeat(64))
            .expect("a hash"),
        shown: crate::message::PictureShown::Failed(crate::message::MediaFailure::Unavailable),
        blocks: Vec::new(),
    });
    assert_eq!(state.draft.text_of(block, ""), "hel");
}

#[test]
fn a_split_leaves_the_caret_at_the_start_of_the_new_paragraph() {
    let source = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0));
    let new_block = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(4));
    let mut state = ProseUiState::default();
    state.apply_event(&ProseEvent::BlockSplit { source, new_block });
    let cursor = state.cursor.expect("the caret moved");
    assert_eq!(cursor.block_id, new_block);
    assert_eq!(cursor.offset, Pos::<DocChar>::ZERO);
}

#[test]
fn the_draft_lays_its_entries_over_the_laid_text_in_order() {
    let block = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0));
    let other = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(1));
    let mut draft = DraftBuffer::default();
    draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "he",
        &block,
        Pos::<DocChar>::ZERO,
    );
    draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(2),
        "llo",
        &block,
        Pos::<DocChar>::new(2),
    );
    draft.push_delete(
        ambre_core::Seq::<crate::message::TextAck>::nth(3),
        &block,
        Pos::<DocChar>::new(1),
        Pos::<DocChar>::new(3),
    );
    assert_eq!(draft.text_of(block, "!"), "hlo!");
    assert_eq!(draft.delta(block), Delta::<DocChar>::new(3));
    assert_eq!(draft.text_of(other, "ab"), "ab");
    // An offset of the laid text, and back.
    assert_eq!(
        draft.to_doc(block, Pos::<RunChar>::new(1)),
        Pos::<DocChar>::new(4)
    );
    assert_eq!(
        draft.to_laid(block, Pos::<DocChar>::new(4)),
        Pos::<RunChar>::new(1)
    );
}

/// `VERSION-005`: a version changes no more, so the view asks for its count as
/// it opens.
#[test]
fn a_document_shown_afresh_is_counted_with_no_change() {
    let mut state = ProseUiState::default();
    state.owe_recount();
    assert_eq!(state.tick(Instant::<PageLoad>::new(0.0)), None);
    let later = Instant::<PageLoad>::new(RECOUNT_DELAY.get());
    assert_eq!(state.tick(later), Some(ProseCommand::CountWords));
}

#[test]
fn a_run_of_changes_costs_one_recount_after_it_stops() {
    let mut state = ProseUiState::default();
    let mut recounts = 0;
    // A change on every frame for a second, one frame every sixteen
    // milliseconds: no recount while the run lasts.
    let mut now = 0.0;
    while now < 1000.0 {
        state.apply_event(&ProseEvent::DocUpdated {
            payload: ambre_core::LoroPayload::Delta(
                ambre_core::Payload::<ambre_core::DeltaBytes>::new(vec![1]),
            ),
        });
        recounts += usize::from(state.tick(Instant::<PageLoad>::new(now)).is_some());
        now += 16.0;
    }
    assert_eq!(recounts, 0);
    // Then the text stays still for two seconds: one recount, once the
    // delay has run out, and no second one.
    let stopped = now;
    while now < stopped + 2000.0 {
        if let Some(command) = state.tick(Instant::<PageLoad>::new(now)) {
            assert_eq!(command, ProseCommand::CountWords);
            assert!(now - stopped >= RECOUNT_DELAY.get() - 16.0);
            recounts += 1;
        }
        now += 16.0;
    }
    assert_eq!(recounts, 1);
}

#[test]
fn a_closed_search_leaves_nothing_highlighted() {
    let mut ui = ProseUiState::default();
    let hit = FindMatch {
        block_id: BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0)),
        range: Span::<DocChar>::from_usize_range(0..3),
    };
    ui.apply_event(&ProseEvent::FindResults {
        reveal: crate::message::FindReveal::Match,
        matches: vec![hit],
        current: Some(Pos::<ambre_bus::app::find::Match>::ZERO),
    });
    assert_eq!(ui.find_matches, vec![hit]);
    ui.apply_event(&ProseEvent::FindResults {
        reveal: crate::message::FindReveal::Match,
        matches: Vec::new(),
        current: None,
    });
    assert!(ui.find_matches.is_empty());
    assert_eq!(ui.find_current, None);
}
