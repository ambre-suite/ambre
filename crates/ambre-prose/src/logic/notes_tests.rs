use super::*;
use crate::logic::outcome::ProseOutcome;
use crate::logic::outcome::block_id;
use crate::message::DocChar;
use crate::message::{BlockId, BlockInit, FootnoteCall, FootnoteEntry, ProseCommand};
use ambre_core::index::Span;
use ambre_core::{Authored, Instant, Ordinal};

fn refusal(outcome: &ProseOutcome) -> Option<ProseRefusal> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Error(error) => Some(error.reason.clone()),
        _ => None,
    })
}

fn listed(outcome: &ProseOutcome) -> Vec<FootnoteEntry> {
    outcome
        .display
        .iter()
        .find_map(|event| match event {
            ProseEvent::FootnotesUpdated { notes } => Some(notes.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

/// A document of paragraphs holding `texts`.
fn document(peer: ambre_core::PeerId, texts: &[&str]) -> (ProseState, Vec<BlockId>) {
    let mut state = ProseState::with_peer(peer).expect("a document");
    let mut ids = state.root_blocks();
    for _ in 1..texts.len() {
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: ids.last().copied(),
            init: BlockInit::Paragraph,
            style_id: None,
        });
        ids = state.root_blocks();
    }
    for (id, text) in ids.iter().zip(texts) {
        state.handle_command(ProseCommand::InsertText {
            block_id: *id,
            pos: Pos::<DocChar>::ZERO,
            text: (*text).to_owned(),
        });
    }
    (state, ids)
}

fn add(state: &mut ProseState, block: BlockId, pos: Pos<DocChar>, text: &str) -> Id<Footnote> {
    let before: Vec<Id<Footnote>> = state.footnotes().iter().map(|n| n.footnote_id).collect();
    state.handle_command(ProseCommand::InsertFootnote {
        block_id: block,
        pos,
        note_text: text.to_owned(),
    });
    state
        .footnotes()
        .into_iter()
        .map(|n| n.footnote_id)
        .find(|id| !before.contains(id))
        .expect("a new note")
}

/// Type `text` at the start of note `id`, as the page does.
fn retype(state: &mut ProseState, id: &Id<Footnote>, text: &str) -> ProseOutcome {
    let block = note::block(state.document(), state.roots(), id).expect("the note's block");
    state.handle_command(ProseCommand::InsertText {
        block_id: block_id(block),
        pos: Pos::<DocChar>::ZERO,
        text: text.to_owned(),
    })
}

/// `PROSE-FEAT-499`: the caret goes to the end of the note just added, so
/// the next letters are its text.
#[test]
fn an_added_note_takes_the_caret() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), &["Hello"]);
    let outcome = state.handle_command(ProseCommand::InsertFootnote {
        block_id: ids[0],
        pos: Pos::<DocChar>::new(5),
        note_text: String::new(),
    });
    let id = state.footnotes()[0].footnote_id;
    let block = note::block(state.document(), state.roots(), &id).map(block_id);
    let placed = outcome.display.iter().find_map(|event| match event {
        ProseEvent::CaretPlaced { block, offset } => Some((*block, *offset)),
        _ => None,
    });
    assert_eq!(placed, block.map(|block| (block, Pos::<DocChar>::ZERO)));
}

/// `PROSE-FEAT-500`: one undo of a deletion brings back the note, its text
/// and its call, and a second one takes the note away again.
#[test]
fn an_undo_brings_a_deleted_note_back_with_its_call() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), &["Hello"]);
    let id = add(&mut state, ids[0], Pos::<DocChar>::new(5), "A note.");
    state.handle_command(ProseCommand::DeleteFootnote { footnote_id: id });
    assert!(state.footnotes().is_empty());
    state.handle_command(ProseCommand::Undo);
    assert_eq!(numbers(&state), [("A note.".to_owned(), Some(1))]);
    state.handle_command(ProseCommand::Undo);
    assert!(state.footnotes().is_empty());
}

fn numbers(state: &ProseState) -> Vec<(String, Option<u32>)> {
    state
        .footnotes()
        .into_iter()
        .map(|n| (n.text, n.ordinal.map(Ordinal::<FootnoteCall>::get)))
        .collect()
}

/// A call another build spelled in upper case names the same note, and
/// the numbering counts it. Deleting the note deletes that call too. The
/// delete compared the stored text with the lower-case spelling, so it
/// left the call behind as a carrier that names no note.
#[test]
fn deleting_a_note_deletes_a_call_spelled_another_way() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), &["Hello world"]);
    let id = add(&mut state, ids[0], Pos::<DocChar>::new(5), "A note.");
    let body = document::get_block_text(state.document(), &crate::logic::outcome::tree_id(ids[0]));
    let upper = id.to_hyphenated().to_uppercase();
    body.insert(0, "\u{fffc}").expect("the carrier lands");
    body.mark(0..1, MarkRoot::Footnote.as_str(), upper)
        .expect("the call lands");
    assert_eq!(
        note::footnote_calls(state.document(), state.roots()).len(),
        2
    );
    state.handle_command(ProseCommand::DeleteFootnote { footnote_id: id });
    assert!(note::footnote_calls(state.document(), state.roots()).is_empty());
    assert_eq!(state.text_of(&ids[0]).as_deref(), Some("Hello world"));
}

#[test]
fn a_note_lands_as_one_call_and_an_entry_holding_its_text() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), &["Hello world"]);
    let id = add(&mut state, ids[0], Pos::<DocChar>::new(5), "A note.");
    assert_eq!(
        state.text_of(&ids[0]).as_deref(),
        Some("Hello\u{fffc} world"),
        "the block holds the call and none of the note's text"
    );
    let calls = note::footnote_calls(state.document(), state.roots());
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].offset, Pos::<DocChar>::new(5));
    assert_eq!(calls[0].value, id);
    assert_eq!(
        note::body(state.document(), state.roots(), &id).map(|t| t.to_string()),
        Some("A note.".to_owned())
    );
}

#[test]
fn a_note_touches_no_other_note() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), &["abc"]);
    let first = add(&mut state, ids[0], Pos::<DocChar>::new(3), "one");
    let before =
        note::body(state.document(), state.roots(), &first).map(|t| t.get_richtext_value());
    add(&mut state, ids[0], Pos::<DocChar>::ZERO, "two");
    let after = note::body(state.document(), state.roots(), &first).map(|t| t.get_richtext_value());
    assert_eq!(before, after);
}

#[test]
fn a_note_is_numbered_from_the_order_of_its_calls_and_stores_no_number() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), &["first", "second"]);
    add(&mut state, ids[1], Pos::<DocChar>::new(6), "later");
    add(&mut state, ids[0], Pos::<DocChar>::new(5), "earlier");
    assert_eq!(
        numbers(&state),
        vec![
            ("earlier".to_owned(), Some(1)),
            ("later".to_owned(), Some(2))
        ]
    );
    let stored = format!("{:?}", document::annots(state.document()).get_deep_value());
    assert!(!stored.contains("ordinal") && !stored.contains("number"));
    state.handle_command(ProseCommand::MoveBlock {
        block_id: ids[0],
        new_parent: None,
        after_id: Some(ids[1]),
    });
    assert_eq!(
        numbers(&state),
        vec![
            ("later".to_owned(), Some(1)),
            ("earlier".to_owned(), Some(2))
        ],
        "moving a paragraph past another note swaps the numbers"
    );
}

#[test]
fn a_note_keeps_its_identity_through_a_move_an_edit_and_a_remote_change() {
    let (mut alice, ids) = document(ambre_core::PeerId::new(1), &["one", "two"]);
    let id = add(&mut alice, ids[0], Pos::<DocChar>::new(3), "note");
    let mut bob = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("bob");
    bob.import_snapshot(&alice.export_snapshot())
        .expect("bob opens");
    alice.handle_command(ProseCommand::MoveBlock {
        block_id: ids[0],
        new_parent: None,
        after_id: Some(ids[1]),
    });
    retype(&mut alice, &id, "edited");
    let from_bob = bob.handle_command(ProseCommand::InsertText {
        block_id: ids[1],
        pos: Pos::<DocChar>::ZERO,
        text: "x".to_owned(),
    });
    if let Some(delta) = &from_bob.update {
        alice.apply_remote(delta);
    }
    assert_eq!(
        alice.footnotes(),
        vec![FootnoteEntry {
            footnote_id: id,
            ordinal: Some(Ordinal::<FootnoteCall>::FIRST),
            text: "editednote".to_owned(),
        }]
    );
}

#[test]
fn two_converged_peers_count_the_same_numbers() {
    let (mut alice, ids) = document(ambre_core::PeerId::new(1), &["para"]);
    let mut bob = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("bob");
    bob.import_snapshot(&alice.export_snapshot())
        .expect("bob opens");
    let from_alice = alice.handle_command(ProseCommand::InsertFootnote {
        block_id: ids[0],
        pos: Pos::<DocChar>::new(4),
        note_text: "alice".to_owned(),
    });
    let from_bob = bob.handle_command(ProseCommand::InsertFootnote {
        block_id: ids[0],
        pos: Pos::<DocChar>::new(4),
        note_text: "bob".to_owned(),
    });
    alice.apply_remote(&from_bob.update.expect("bob's note travels"));
    bob.apply_remote(&from_alice.update.expect("alice's note travels"));
    assert_eq!(alice.footnotes(), bob.footnotes());
    let ordinals: Vec<_> = alice
        .footnotes()
        .iter()
        .map(|n| n.ordinal.map(Ordinal::<FootnoteCall>::get))
        .collect();
    assert_eq!(ordinals, vec![Some(1), Some(2)]);
}

#[test]
fn deleting_the_text_of_a_call_keeps_the_note_and_lists_it_as_orphaned() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), &["abc"]);
    let id = add(&mut state, ids[0], Pos::<DocChar>::new(1), "kept");
    state.handle_command(ProseCommand::DeleteText {
        block_id: ids[0],
        range: Span::<DocChar>::from_usize_range(0..3),
    });
    assert_eq!(state.text_of(&ids[0]).as_deref(), Some("c"));
    assert_eq!(
        state.footnotes(),
        vec![FootnoteEntry {
            footnote_id: id,
            ordinal: None,
            text: "kept".to_owned(),
        }]
    );
}

#[test]
fn deleting_a_note_removes_its_body_and_its_calls_and_nothing_else() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), &["abcdef"]);
    let gone = add(&mut state, ids[0], Pos::<DocChar>::new(2), "gone");
    let kept = add(&mut state, ids[0], Pos::<DocChar>::new(5), "kept");
    let kept_body = note::body(state.document(), state.roots(), &kept).map(|t| t.to_string());
    let outcome = state.handle_command(ProseCommand::DeleteFootnote { footnote_id: gone });
    assert!(note::entry(state.document(), state.roots(), &gone).is_none());
    assert_eq!(state.text_of(&ids[0]).as_deref(), Some("abcd\u{fffc}ef"));
    assert_eq!(
        listed(&outcome),
        vec![FootnoteEntry {
            footnote_id: kept,
            ordinal: Some(Ordinal::<FootnoteCall>::FIRST),
            text: "kept".to_owned(),
        }]
    );
    assert_eq!(
        note::body(state.document(), state.roots(), &kept).map(|t| t.to_string()),
        kept_body
    );
}

#[test]
fn a_note_deleted_while_a_peer_edits_it_leaves_no_call() {
    let (mut alice, ids) = document(ambre_core::PeerId::new(1), &["text"]);
    let id = add(&mut alice, ids[0], Pos::<DocChar>::new(4), "body");
    let mut bob = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("bob");
    bob.import_snapshot(&alice.export_snapshot())
        .expect("bob opens");
    let deleted = alice.handle_command(ProseCommand::DeleteFootnote { footnote_id: id });
    let edited = retype(&mut bob, &id, "changed");
    alice.apply_remote(&edited.update.expect("the edit travels"));
    bob.apply_remote(&deleted.update.expect("the deletion travels"));
    for peer in [&alice, &bob] {
        assert!(peer.footnotes().is_empty());
        assert_eq!(peer.text_of(&ids[0]).as_deref(), Some("text"));
    }
}

#[test]
fn an_entry_is_a_note_by_its_declared_kind_and_by_nothing_else() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), &["text"]);
    let real = add(&mut state, ids[0], Pos::<DocChar>::new(4), "a note");
    let annots = document::annots(state.document());
    let shaped_alike = Id::<Footnote>::mint();
    let entry = annots
        .insert_container(&shaped_alike.to_hyphenated(), LoroMap::new())
        .map(document::Fields::<document::AnnotKey>::new)
        .expect("an entry");
    entry
        .insert(document::AnnotKey::NoteBlock, "no kind")
        .expect("a block name");
    let other = Id::<Footnote>::mint();
    let entry = annots
        .insert_container(&other.to_hyphenated(), LoroMap::new())
        .map(document::Fields::<document::AnnotKey>::new)
        .expect("an entry");
    entry
        .insert(document::AnnotKey::Kind, "comment")
        .expect("a kind");
    entry
        .insert(document::AnnotKey::NoteBlock, "a comment")
        .expect("a block name");
    state.document().commit();
    assert_eq!(note::all(state.document(), state.roots()), vec![real]);
}

#[test]
fn a_note_is_refused_in_a_band_and_the_refusal_is_reported() {
    let (mut state, _) = document(ambre_core::PeerId::new(1), &["body"]);
    state.handle_command(ProseCommand::SetFooterEnabled {
        shown: crate::message::BandState::On,
    });
    let footer = document::read_bands(state.document(), state.roots())
        .footer
        .block
        .expect("the footer block");
    let before = state.document().oplog_vv();
    let outcome = state.handle_command(ProseCommand::InsertFootnote {
        block_id: block_id(footer),
        pos: Pos::<DocChar>::ZERO,
        note_text: "no".to_owned(),
    });
    assert_eq!(refusal(&outcome), Some(ProseRefusal::FootnoteInBand));
    assert_eq!(state.document().oplog_vv(), before);
    assert_eq!(state.text_of(&block_id(footer)).as_deref(), Some(""));
}

/// `PROSE-FEAT-305`: a note's text lives in a block the body flow never
/// meets. Deleting the note takes the block with it.
#[test]
fn a_note_holds_its_text_in_a_block_out_of_the_flow() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), &["text"]);
    let id = add(&mut state, ids[0], Pos::<DocChar>::new(4), "a note");
    let block = note::block(state.document(), state.roots(), &id).expect("the note's block");
    assert_eq!(state.text_of(&block_id(block)).as_deref(), Some("a note"));
    assert_eq!(state.root_blocks(), ids, "the flow holds no note");
    // Typing in the note is typing in any block.
    state.handle_command(ProseCommand::InsertText {
        block_id: block_id(block),
        pos: Pos::<DocChar>::new(6),
        text: " more".to_owned(),
    });
    assert_eq!(
        note::body(state.document(), state.roots(), &id).map(|t| t.to_string()),
        Some("a note more".to_owned())
    );
    state.handle_command(ProseCommand::DeleteFootnote { footnote_id: id });
    let tree = document::blocks(state.document());
    assert!(
        !document::children_of(&tree, None).contains(&block),
        "the block went with it"
    );
}

/// `PROSE-FEAT-306`, `PROSE-FEAT-307`: a note's text holds no note and no
/// comment, and does not split.
#[test]
fn a_note_refuses_a_note_a_comment_and_a_split() {
    let (mut state, ids) = document(ambre_core::PeerId::new(1), &["text"]);
    let id = add(&mut state, ids[0], Pos::<DocChar>::new(4), "a note");
    let block =
        block_id(note::block(state.document(), state.roots(), &id).expect("the note's block"));
    let outcome = state.handle_command(ProseCommand::InsertFootnote {
        block_id: block,
        pos: Pos::<DocChar>::new(1),
        note_text: "inner".to_owned(),
    });
    assert_eq!(refusal(&outcome), Some(ProseRefusal::FootnoteInNote));
    let outcome = state.handle_command(ProseCommand::AddComment {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..2),
        text: "a thread".to_owned(),
        now: Instant::<Authored>::new(0),
    });
    assert_eq!(refusal(&outcome), Some(ProseRefusal::CommentInNote));
    let outcome = state.handle_command(ProseCommand::SplitBlock {
        block_id: block,
        pos: Pos::<DocChar>::new(2),
    });
    assert!(refusal(&outcome).is_some(), "a note does not split");
    assert_eq!(state.root_blocks(), ids);
}

/// `PROSE-FEAT-308`: a reload keeps a note's text and its marks. The
/// marks live on the note's own block, so the snapshot carries them.
#[test]
fn a_reloaded_note_keeps_its_text_and_its_marks() {
    let (mut author, ids) = document(ambre_core::PeerId::new(1), &["text"]);
    let id = add(&mut author, ids[0], Pos::<DocChar>::new(4), "a note");
    let block =
        block_id(note::block(author.document(), author.roots(), &id).expect("the note's block"));
    author.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..1),
        key: "b".into(),
        value: None,
    });
    let marked = note::body(author.document(), author.roots(), &id).map(|t| t.get_richtext_value());

    let mut reader = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a reader");
    reader
        .import_snapshot(&author.export_snapshot())
        .expect("the reload");
    assert_eq!(
        note::body(reader.document(), reader.roots(), &id).map(|t| t.get_richtext_value()),
        marked
    );
    assert_eq!(
        reader.footnotes().first().map(|n| n.text.clone()),
        Some("a note".to_owned())
    );
}
