use super::*;
use crate::logic::outcome::tree_id;
use crate::message::DocChar;
use crate::message::HeadingLevel;
use crate::message::{BlockId, BlockInit, ProseCommand, ResolvedCrossRef};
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
        target_block_id: target,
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
    refer(&mut state, ids[1], ids[2], CrossRefKind::HeadingNumber);
    let anchors = document::anchors(
        state.document(),
        state.roots(),
        crate::logic::document::mark::MarkRoot::CrossRef,
        |value| Some(value.to_owned()),
    );
    assert_eq!(anchors.len(), 1);
    let (named, _) = xref::decode(&anchors[0].value).expect("a record");
    assert_eq!(named, tree_id(ids[2]));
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
    refer(&mut state, ids[1], ids[2], CrossRefKind::HeadingNumber);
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
    refer(&mut alice, ids[1], ids[2], CrossRefKind::HeadingNumber);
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
    refer(&mut state, ids[1], ids[2], CrossRefKind::HeadingNumber);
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
    refer(&mut state, ids[1], ids[2], CrossRefKind::HeadingNumber);
    let _ = state.paginate(&[]);
    assert_eq!(
        state.cross_refs_event(),
        ProseEvent::CrossRefsUpdated {
            refs: vec![ResolvedCrossRef {
                block_id: ids[1],
                offset: Pos::<DocChar>::new(4),
                target: ids[2],
                shown: Some("2".to_owned()),
            }]
        }
    );
}
