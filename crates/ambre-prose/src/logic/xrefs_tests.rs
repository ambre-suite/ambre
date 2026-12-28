use super::*;
use crate::logic::outcome::tree_id;
use crate::message::DocChar;
use crate::message::HeadingLevel;
use crate::message::{BlockId, BlockInit, ProseCommand, ResolvedCrossRef};
use ambre_core::Count;
use ambre_core::crdt::CrdtName as _;
use ambre_core::index::Span;

/// A heading "Intro", a paragraph, and a second heading "Details".
fn document() -> (ProseState, Vec<BlockId>) {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let mut ids = state.root_blocks();
    for init in [
        BlockInit::Paragraph,
        BlockInit::Heading {
            level: HeadingLevel::H1,
        },
    ] {
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: ids.last().copied(),
            init,
            style_id: None,
        });
        ids = state.root_blocks();
    }
    state.handle_command(ProseCommand::SetHeadingLevel {
        block_id: ids[0],
        level: Some(HeadingLevel::H1),
    });
    for (id, text) in ids.iter().zip(["Intro", "See ", "Details"]) {
        state.handle_command(ProseCommand::InsertText {
            block_id: *id,
            pos: Pos::<DocChar>::ZERO,
            text: text.to_owned(),
        });
    }
    (state, ids)
}

fn refer(state: &mut ProseState, at: BlockId, target: BlockId, kind: CrossRefKind) {
    state.handle_command(ProseCommand::InsertCrossRef {
        block_id: at,
        pos: Pos::<DocChar>::new(4),
        target: CrossRefTarget::Block(target),
        kind,
    });
}

fn shown(state: &mut ProseState) -> Vec<Option<String>> {
    let _ = state.paginate(&[]);
    match state.cross_refs_event() {
        ProseEvent::CrossRefsUpdated { refs } => refs.into_iter().map(|r| r.shown).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn a_reference_names_its_target_by_identity_and_writes_nothing_there() {
    let (mut state, ids) = document();
    let heading_text = state.text_of(&ids[2]);
    let heading_marks = document::get_block_text(state.document(), &tree_id(ids[2])).to_delta();
    refer(&mut state, ids[1], ids[2], CrossRefKind::Number);
    let anchors = document::anchors(
        state.document(),
        state.roots(),
        crate::logic::document::mark::MarkRoot::CrossRef,
        |value| Some(value.to_owned()),
    );
    assert_eq!(anchors.len(), 1);
    let (named, _) = xref::decode(&anchors[0].value).expect("a record");
    assert_eq!(named, CrossRefTarget::Block(ids[2]));
    assert_eq!(state.text_of(&ids[2]), heading_text);
    assert_eq!(
        document::get_block_text(state.document(), &tree_id(ids[2])).to_delta(),
        heading_marks
    );
    state.handle_command(ProseCommand::InsertText {
        block_id: ids[2],
        pos: Pos::<DocChar>::ZERO,
        text: "More ".to_owned(),
    });
    assert_eq!(shown(&mut state), vec![Some("2".to_owned())]);
}

#[test]
fn a_reference_shows_the_heading_number_and_the_page_of_its_target() {
    let (mut state, ids) = document();
    refer(&mut state, ids[1], ids[2], CrossRefKind::Number);
    refer(&mut state, ids[1], ids[0], CrossRefKind::PageNumber);
    assert_eq!(
        shown(&mut state),
        vec![Some("1".to_owned()), Some("2".to_owned())],
        "the page reference sits first in the text, the section second"
    );
    state.handle_command(ProseCommand::MoveBlock {
        block_id: ids[0],
        new_parent: None,
        after_id: Some(ids[2]),
    });
    assert_eq!(
        shown(&mut state),
        vec![Some("1".to_owned()), Some("1".to_owned())],
        "the moved heading keeps the reference and takes its new number"
    );
}

#[test]
fn a_page_reference_follows_its_target_to_a_later_page() {
    let (mut state, ids) = document();
    refer(&mut state, ids[1], ids[2], CrossRefKind::PageNumber);
    assert_eq!(shown(&mut state), vec![Some("1".to_owned())]);
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(ids[1]),
        init: BlockInit::PageBreak,
        style_id: None,
    });
    let stored = state.document().get_deep_value();
    assert_eq!(shown(&mut state), vec![Some("2".to_owned())]);
    assert_eq!(
        state.document().get_deep_value(),
        stored,
        "nothing written back"
    );
}

#[test]
fn a_target_an_undo_restores_resolves_again_on_the_other_peer() {
    let (mut alice, ids) = document();
    refer(&mut alice, ids[1], ids[2], CrossRefKind::Number);
    let mut bob = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document");
    bob.load_faces(&crate::logic::layout::fonts::shipped_faces());
    bob.import_snapshot(&alice.export_snapshot())
        .expect("the seed imports");
    assert_eq!(shown(&mut bob), vec![Some("2".to_owned())]);

    let deleted = alice
        .handle_command(ProseCommand::DeleteBlock { block_id: ids[2] })
        .update
        .expect("a delta");
    bob.apply_remote(&deleted);
    assert_eq!(shown(&mut bob), vec![None], "the target is gone");

    let undone = alice
        .handle_command(ProseCommand::Undo)
        .update
        .expect("a delta");
    bob.apply_remote(&undone);
    assert_eq!(
        shown(&mut bob),
        vec![Some("2".to_owned())],
        "the reference resolves again"
    );
    assert_eq!(bob.text_of(&ids[2]).as_deref(), Some("Details"));
    assert_eq!(bob.root_blocks(), alice.root_blocks());
}

#[test]
fn a_gone_target_breaks_the_reference_and_the_reference_stays() {
    let (mut state, ids) = document();
    refer(&mut state, ids[1], ids[2], CrossRefKind::Number);
    refer(
        &mut state,
        ids[1],
        ids[2],
        CrossRefKind::CustomText("see: below".to_owned()),
    );
    state.handle_command(ProseCommand::DeleteBlock { block_id: ids[2] });
    assert_eq!(
        shown(&mut state),
        vec![Some("see: below".to_owned()), None],
        "the label survives, the number breaks and resolves to no neighbour"
    );
    assert_eq!(
        document::anchors(
            state.document(),
            state.roots(),
            crate::logic::document::mark::MarkRoot::CrossRef,
            xref::decode
        )
        .len(),
        2,
        "both references stay in the document"
    );
}

#[test]
fn a_reference_is_one_character_to_the_caret() {
    let (mut state, ids) = document();
    refer(
        &mut state,
        ids[1],
        ids[2],
        CrossRefKind::CustomText("a long label".to_owned()),
    );
    assert_eq!(state.text_of(&ids[1]).as_deref(), Some("See \u{fffc}"));
    state.handle_command(ProseCommand::DeleteText {
        block_id: ids[1],
        range: Span::<DocChar>::from_usize_range(4..5),
    });
    assert!(
        document::anchors(
            state.document(),
            state.roots(),
            crate::logic::document::mark::MarkRoot::CrossRef,
            xref::decode
        )
        .is_empty()
    );
}

#[test]
fn following_a_reference_reveals_its_target_and_writes_nothing() {
    let (mut state, ids) = document();
    refer(&mut state, ids[1], ids[2], CrossRefKind::PageNumber);
    let before = state.document().oplog_vv();
    let outcome = state.handle_command(ProseCommand::FollowCrossRef {
        block_id: ids[1],
        pos: Pos::<DocChar>::new(4),
    });
    assert_eq!(
        outcome.display,
        vec![ProseEvent::RevealBlock {
            block: ids[2],
            page: Pos::<crate::message::Page>::ZERO,
        }]
    );
    assert!(outcome.update.is_none());
    assert_eq!(state.document().oplog_vv(), before);
}

#[test]
fn the_resolved_list_names_where_each_reference_sits() {
    let (mut state, ids) = document();
    refer(&mut state, ids[1], ids[2], CrossRefKind::Number);
    let _ = state.paginate(&[]);
    assert_eq!(
        state.cross_refs_event(),
        ProseEvent::CrossRefsUpdated {
            refs: vec![ResolvedCrossRef {
                block_id: ids[1],
                offset: Pos::<DocChar>::new(4),
                target: CrossRefTarget::Block(ids[2]),
                shown: Some("2".to_owned()),
            }]
        }
    );
}

/// `PROSE-154`, audit `W453`: a peer that marks a long run pays one anchor
/// per carrier at most. A marked run of plain characters is no anchor. A
/// label past the bound reads as no reference, and a run of carriers stops
/// at the anchor bound. A command never writes a label past the bound.
#[test]
fn a_marked_run_reads_one_anchor_per_carrier_within_the_bound() {
    let (mut state, ids) = document();
    let body = document::get_block_text(state.document(), &tree_id(ids[1]));
    let key = crate::logic::document::mark::MarkRoot::CrossRef.as_str();
    let small = xref::encode(
        CrossRefTarget::Block(ids[2]),
        &CrossRefKind::CustomText("x".to_owned()),
    );
    let huge = xref::encode(
        CrossRefTarget::Block(ids[2]),
        &CrossRefKind::CustomText("y".repeat(30_000)),
    );
    assert!(small.fits() && !huge.fits());

    let plain = "z".repeat(30_000);
    body.insert(0, &plain).expect("a run of plain text");
    body.mark(0..30_000, key, huge.as_str())
        .expect("a mark over the run");
    state.document().commit();
    let read = |state: &ProseState| {
        document::anchors(
            state.document(),
            state.roots(),
            crate::logic::document::mark::MarkRoot::CrossRef,
            xref::decode,
        )
    };
    assert!(read(&state).is_empty(), "plain text and a huge label");
    body.mark(0..30_000, key, small.as_str())
        .expect("a small mark over the run");
    state.document().commit();
    assert!(
        read(&state).is_empty(),
        "a marked plain character is no anchor"
    );

    let carriers = document::CARRIER.to_string().repeat(20_000);
    body.insert(0, &carriers).expect("a run of carriers");
    body.mark(0..20_000, key, small.as_str())
        .expect("a mark over the carriers");
    state.document().commit();
    assert_eq!(
        Count::<document::Anchors>::of(read(&state).len()),
        document::MAX_ANCHORS
    );

    let before = state.text_of(&ids[0]);
    state.handle_command(ProseCommand::InsertCrossRef {
        block_id: ids[0],
        pos: Pos::<DocChar>::ZERO,
        target: CrossRefTarget::Block(ids[2]),
        kind: CrossRefKind::CustomText("y".repeat(30_000)),
    });
    assert_eq!(state.text_of(&ids[0]), before, "no label past the bound");
}

/// `PROSE-FEAT-512`: a reference to a heading shows its words, and follows
/// them. Emptied, it shows the page of the heading.
#[test]
fn a_reference_shows_the_words_of_its_heading_and_follows_them() {
    let (mut state, ids) = document();
    refer(&mut state, ids[1], ids[2], CrossRefKind::Words);
    assert_eq!(shown(&mut state), vec![Some("Details".to_owned())]);
    state.handle_command(ProseCommand::InsertText {
        block_id: ids[2],
        pos: Pos::<DocChar>::ZERO,
        text: "All the ".to_owned(),
    });
    assert_eq!(shown(&mut state), vec![Some("All the Details".to_owned())]);
    state.handle_command(ProseCommand::DeleteText {
        block_id: ids[2],
        range: Span::<DocChar>::from_usize_range(0..15),
    });
    assert_eq!(shown(&mut state), vec![Some("1".to_owned())]);
}

/// `PROSE-FEAT-512`: a long heading is cut, since every read copies it.
#[test]
fn the_words_of_a_reference_are_bounded() {
    let (mut state, ids) = document();
    refer(&mut state, ids[1], ids[2], CrossRefKind::Words);
    state.handle_command(ProseCommand::InsertText {
        block_id: ids[2],
        pos: Pos::<DocChar>::ZERO,
        text: "\u{e9}".repeat(5_000),
    });
    let words = shown(&mut state).remove(0).expect("some words");
    assert_eq!(words.chars().count(), 161);
    assert!(words.ends_with('\u{2026}'));
}

/// `PROSE-FEAT-513`: a reference to a note shows the number its call is
/// drawn with, and takes a new one with it. It breaks when the note goes.
#[test]
fn a_reference_to_a_note_shows_its_number() {
    let (mut state, ids) = document();
    let call = |state: &mut ProseState, block, text: &str| {
        state.handle_command(ProseCommand::InsertFootnote {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            note_text: text.to_owned(),
        });
        state
            .footnotes()
            .into_iter()
            .find(|note| note.text == text)
            .expect("the note")
            .footnote_id
    };
    let note = call(&mut state, ids[2], "The list hangs beside the door");
    for kind in [CrossRefKind::PageNumber, CrossRefKind::Number] {
        state.handle_command(ProseCommand::InsertCrossRef {
            block_id: ids[1],
            pos: Pos::<DocChar>::ZERO,
            target: CrossRefTarget::Note(note),
            kind,
        });
    }
    let one = Some("1".to_owned());
    assert_eq!(shown(&mut state), vec![one.clone(), one.clone()]);
    call(&mut state, ids[0], "Ask the desk");
    assert_eq!(shown(&mut state), vec![Some("2".to_owned()), one]);
    let followed = state.handle_command(ProseCommand::FollowCrossRef {
        block_id: ids[1],
        pos: Pos::<DocChar>::ZERO,
    });
    assert_eq!(
        followed.display,
        vec![ProseEvent::RevealBlock {
            block: ids[2],
            page: Pos::<crate::message::Page>::ZERO,
        }]
    );
    state.handle_command(ProseCommand::DeleteFootnote { footnote_id: note });
    assert_eq!(shown(&mut state), vec![None, None]);
    let gone = state.handle_command(ProseCommand::InsertCrossRef {
        block_id: ids[1],
        pos: Pos::<DocChar>::ZERO,
        target: CrossRefTarget::Note(note),
        kind: CrossRefKind::Number,
    });
    assert!(matches!(
        gone.display.as_slice(),
        [ProseEvent::Error(error)] if error.reason == ProseRefusal::NoSuchFootnote(note)
    ));
}

/// `PROSE-FEAT-512`: a picture is named by its caption, and by its page
/// while it has none.
#[test]
fn a_reference_to_a_picture_shows_its_caption_or_its_page() {
    let (mut state, ids) = document();
    let hash = crate::logic::tests::hash_of('a');
    let alt = ambre_core::Validated::new("a card");
    let size = ambre_core::Size::new(ambre_core::Px::new(20.0), ambre_core::Px::new(20.0));
    let _ = state.insert_picture(None, ids.last().copied(), &hash, &alt, size);
    let picture = *state.root_blocks().last().expect("the picture");
    refer(&mut state, ids[1], picture, CrossRefKind::Words);
    assert_eq!(shown(&mut state), vec![Some("1".to_owned())]);
    state.handle_command(ProseCommand::SetImageCaption {
        block_id: picture,
        caption: ambre_core::Validated::new("The red card"),
    });
    assert_eq!(shown(&mut state), vec![Some("The red card".to_owned())]);
}

/// `PROSE-UI-583`: the picker is offered each heading that holds a word, then
/// the pictures, then the called notes. Each list is in document order and
/// tells the page. Reading it writes nothing.
#[test]
fn the_picker_lists_what_a_reference_can_name() {
    let (mut state, ids) = document();
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(ids[1]),
        init: BlockInit::PageBreak,
        style_id: None,
    });
    let hash = crate::logic::tests::hash_of('a');
    let alt = ambre_core::Validated::new("a card");
    let size = ambre_core::Size::new(ambre_core::Px::new(20.0), ambre_core::Px::new(20.0));
    let _ = state.insert_picture(None, ids.last().copied(), &hash, &alt, size);
    let picture = state.root_blocks().last().copied();
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: picture,
        init: BlockInit::Heading {
            level: HeadingLevel::H1,
        },
        style_id: None,
    });
    state.handle_command(ProseCommand::InsertFootnote {
        block_id: ids[2],
        pos: Pos::<DocChar>::new(7),
        note_text: "why".to_owned(),
    });
    let before = state.doc.state_frontiers();
    let told = state.handle_command(ProseCommand::ListRefTargets).display;
    let [ProseEvent::RefTargets { targets }] = told.as_slice() else {
        panic!("{told:?}");
    };
    let read: Vec<_> = targets
        .iter()
        .map(|t| {
            let number = t.number.map(|n| n.get());
            (t.group, t.words.as_str(), number, t.page.map(|p| p.get()))
        })
        .collect();
    use crate::message::RefGroup::{Figures, Headings, Notes};
    assert_eq!(
        read,
        [
            (Headings, "Intro", None, Some(1)),
            (Headings, "Details", None, Some(2)),
            (Figures, "", None, Some(2)),
            (Notes, "why", Some(1), Some(2)),
        ]
    );
    assert_eq!(state.doc.state_frontiers(), before);
}

/// `PROSE-UI-694`: the caret is told to go after the new reference.
#[test]
fn the_caret_follows_a_new_reference() {
    let (mut state, ids) = document();
    let done = state.handle_command(ProseCommand::InsertCrossRef {
        block_id: ids[1],
        pos: Pos::<DocChar>::new(4),
        target: CrossRefTarget::Block(ids[2]),
        kind: CrossRefKind::Words,
    });
    assert!(done.display.contains(&ProseEvent::CaretPlaced {
        block: ids[1],
        offset: Pos::<DocChar>::new(5),
    }));
}
