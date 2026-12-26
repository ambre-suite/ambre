//! The style commands over two peers
//! (`features/ambre-spec-prose-style-management.md`).

use crate::logic::ProseState;
use crate::logic::document::sheet::{NamedStyle, StyleKind, StyleSheet, read_sheet};
use crate::logic::outcome::ProseOutcome;
use crate::message::{
    Align, BlockId, DocChar, ParagraphStyle, ProseCommand, StyleCommand, StyleEdit, StyleId,
};
use ambre_core::index::Pos;
use ambre_core::{Opaque, PrintLength, Pt};

fn sheet(state: &ProseState) -> StyleSheet {
    read_sheet(&state.doc, &state.roots)
}

fn centred() -> ParagraphStyle {
    ParagraphStyle {
        align: Some(Align::Center),
        ..ParagraphStyle::default()
    }
}

fn spaced(after: f32) -> ParagraphStyle {
    ParagraphStyle {
        space_after: Some(PrintLength::<Pt>::new(after)),
        ..ParagraphStyle::default()
    }
}

fn create(state: &mut ProseState, at: (BlockId, Pos<DocChar>), name: &str) -> ProseOutcome {
    state.handle_command(ProseCommand::Style(
        StyleCommand::CreateStyleFromSelection {
            anchor: at,
            focus: at,
            name: Opaque::new(name.to_owned()),
            kind: StyleKind::Paragraph,
        },
    ))
}

fn edit(state: &mut ProseState, style: &StyleId, edit: StyleEdit) -> ProseOutcome {
    state.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
        style: style.clone(),
        edit,
    }))
}

/// Two peers over one seeded document.
fn two_peers() -> (ProseState, ProseState, BlockId) {
    let alice = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    let block = alice.root_blocks()[0];
    let seed = alice.export_snapshot();
    let mut bob = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document is built");
    bob.import_snapshot(&seed).expect("the seed imports");
    (alice, bob, block)
}

fn exchange(
    alice: &mut ProseState,
    bob: &mut ProseState,
    from_alice: &ProseOutcome,
    from_bob: &ProseOutcome,
) {
    bob.apply_remote(from_alice.update.as_ref().expect("a delta from alice"));
    alice.apply_remote(from_bob.update.as_ref().expect("a delta from bob"));
}

/// `PROSE-STYLE-027`: two peers that edit one built-in for the first time
/// write into one entry, and both fields hold.
#[test]
fn two_first_edits_of_one_built_in_merge_into_one_override() {
    let (mut alice, mut bob, _) = two_peers();
    let heading = StyleId::new("heading-2".to_owned());
    let from_alice = edit(&mut alice, &heading, StyleEdit::SetParagraph(centred()));
    let from_bob = edit(&mut bob, &heading, StyleEdit::SetParagraph(spaced(8.0)));
    exchange(&mut alice, &mut bob, &from_alice, &from_bob);
    for state in [&alice, &bob] {
        let read = sheet(state);
        assert_eq!(read.live().count(), 1, "one override");
        let paragraph = read.paragraph_of(&heading);
        assert_eq!(paragraph.align, Some(Align::Center));
        assert_eq!(paragraph.space_after, Some(PrintLength::<Pt>::new(8.0)));
    }
}

/// `PROSE-STYLE-030`, `PROSE-STYLE-025`. Two peers that make one name keep
/// two styles. A delete against a peer that applies the style keeps the
/// block naming it, and the cascade reads through.
#[test]
fn two_peers_keep_two_styles_of_one_name_and_a_delete_writes_no_block() {
    let (mut alice, mut bob, block) = two_peers();
    let at = (block, Pos::<DocChar>::ZERO);
    let from_alice = create(&mut alice, at, "Note");
    let from_bob = create(&mut bob, at, "Note");
    exchange(&mut alice, &mut bob, &from_alice, &from_bob);
    assert_eq!(sheet(&alice).live().count(), 2);
    assert_eq!(sheet(&alice), sheet(&bob));
    let named = alice.style_of(&block).expect("the block names one");
    assert_eq!(bob.style_of(&block), Some(named.clone()));
    let from_alice = alice.handle_command(ProseCommand::Style(StyleCommand::DeleteStyle {
        style: named.clone(),
    }));
    let from_bob = bob.handle_command(ProseCommand::SetSelectionStyle {
        anchor: at,
        focus: at,
        style: named.clone(),
    });
    assert!(from_bob.update.is_none(), "the block already names it");
    bob.apply_remote(from_alice.update.as_ref().expect("a delta"));
    for state in [&alice, &bob] {
        assert_eq!(state.style_of(&block), Some(named.clone()));
        assert!(sheet(state).get(&named).is_some_and(NamedStyle::is_deleted));
    }
}

/// Two peers that both hold a style alice made.
fn two_peers_with_a_style() -> (ProseState, ProseState, StyleId) {
    let (mut alice, mut bob, block) = two_peers();
    let at = (block, Pos::<DocChar>::ZERO);
    let made = create(&mut alice, at, "Shared");
    bob.apply_remote(made.update.as_ref().expect("a delta"));
    let id = alice.style_of(&block).expect("the block names the style");
    (alice, bob, id)
}

/// `PROSE-STYLE-026`: two values of one field resolve to one on both peers.
#[test]
fn two_values_of_one_field_resolve_alike() {
    let (mut alice, mut bob, id) = two_peers_with_a_style();
    let from_alice = edit(&mut alice, &id, StyleEdit::SetParagraph(spaced(6.0)));
    let from_bob = edit(&mut bob, &id, StyleEdit::SetParagraph(spaced(9.0)));
    exchange(&mut alice, &mut bob, &from_alice, &from_bob);
    let resolved = sheet(&alice).paragraph_of(&id).space_after;
    assert!(resolved.is_some());
    assert_eq!(resolved, sheet(&bob).paragraph_of(&id).space_after);
}

/// `PROSE-STYLE-028`: two parents set into a cycle resolve every property of
/// both styles alike on both peers.
#[test]
fn two_parents_set_into_a_cycle_resolve_alike() {
    let (mut alice, mut bob, block) = two_peers();
    let at = (block, Pos::<DocChar>::ZERO);
    // Each peer makes its style before it sees the other's, so neither is
    // based on the other yet.
    let made_a = create(&mut alice, at, "A");
    let made_b = create(&mut bob, at, "B");
    let a = alice.style_of(&block).expect("the block names A");
    let b = bob.style_of(&block).expect("the block names B");
    exchange(&mut alice, &mut bob, &made_a, &made_b);
    let centre = edit(&mut alice, &a, StyleEdit::SetParagraph(centred()));
    bob.apply_remote(centre.update.as_ref().expect("a delta"));
    let from_alice = edit(&mut alice, &a, StyleEdit::SetParent(b.clone()));
    let from_bob = edit(&mut bob, &b, StyleEdit::SetParent(a.clone()));
    assert!(from_alice.update.is_some() && from_bob.update.is_some());
    exchange(&mut alice, &mut bob, &from_alice, &from_bob);
    for id in [&a, &b] {
        assert_eq!(sheet(&alice).paragraph_of(id), sheet(&bob).paragraph_of(id));
        assert_eq!(sheet(&alice).marks_of(id), sheet(&bob).marks_of(id));
    }
}

/// `PROSE-STYLE-029`: a rename concurrent with a deletion leaves the style
/// deleted on both peers.
#[test]
fn a_rename_against_a_deletion_leaves_the_style_deleted() {
    let (mut alice, mut bob, id) = two_peers_with_a_style();
    let from_alice = alice.handle_command(ProseCommand::Style(StyleCommand::RenameStyle {
        style: id.clone(),
        name: Opaque::new("Renamed".to_owned()),
    }));
    let from_bob = bob.handle_command(ProseCommand::Style(StyleCommand::DeleteStyle {
        style: id.clone(),
    }));
    exchange(&mut alice, &mut bob, &from_alice, &from_bob);
    for state in [&alice, &bob] {
        assert!(sheet(state).get(&id).is_some_and(NamedStyle::is_deleted));
    }
}

/// `PROSE-STYLE-079`: while the edit view of a style is open, a peer's edit
/// of that style reaches it as new values. Once the view closes, a remote
/// change reads nothing.
#[test]
fn a_peer_edit_of_the_style_in_the_edit_view_reaches_it() {
    let (mut alice, mut bob, block) = two_peers();
    let at = (block, Pos::<DocChar>::ZERO);
    let made = create(&mut alice, at, "Lead");
    bob.apply_remote(made.update.as_ref().expect("a delta from alice"));
    let lead = alice.style_of(&block).expect("the block names Lead");
    alice.handle_command(ProseCommand::Style(StyleCommand::ReadStyle {
        style: lead.clone(),
    }));
    let from_bob = edit(&mut bob, &lead, StyleEdit::SetParagraph(centred()));
    let events = alice.apply_remote(from_bob.update.as_ref().expect("a delta from bob"));
    let shown = events.iter().find_map(|event| match event {
        crate::message::ProseEvent::StyleValues(shown) => Some(shown.as_ref().clone()),
        _ => None,
    });
    let shown = shown.expect("the view reads the new values");
    assert_eq!(shown.style, lead);
    assert_eq!(
        shown.marks.values.align,
        ambre_commands::Reading::Uniform(Align::Center)
    );
    alice.handle_command(ProseCommand::Style(StyleCommand::StopReadingStyle));
    let again = edit(&mut bob, &lead, StyleEdit::SetParagraph(spaced(4.0)));
    let events = alice.apply_remote(again.update.as_ref().expect("a delta from bob"));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, crate::message::ProseEvent::StyleValues(_))),
        "a closed view reads nothing"
    );
}

/// `PROSE-STYLE-083`: an undo reaches the open edit view of a style, and a
/// style a peer deletes closes it. The next change reads nothing.
#[test]
fn an_undo_and_a_peer_deletion_reach_the_edit_view() {
    use crate::message::ProseEvent;
    let (mut alice, mut bob, block) = two_peers();
    let at = (block, Pos::<DocChar>::ZERO);
    let made = create(&mut alice, at, "Lead");
    bob.apply_remote(made.update.as_ref().expect("a delta from alice"));
    let lead = alice.style_of(&block).expect("the block names Lead");
    alice.handle_command(ProseCommand::Style(StyleCommand::ReadStyle {
        style: lead.clone(),
    }));
    let edited = edit(&mut alice, &lead, StyleEdit::SetParagraph(centred()));
    bob.apply_remote(edited.update.as_ref().expect("a delta from alice"));
    let undone = alice.handle_command(ProseCommand::Undo);
    let shown = undone.display.iter().find_map(|event| match event {
        ProseEvent::StyleValues(shown) => Some(shown.marks.values.align),
        _ => None,
    });
    assert_eq!(
        shown,
        Some(ambre_commands::Reading::Uniform(Align::Left)),
        "the undo reaches the view"
    );
    bob.apply_remote(undone.update.as_ref().expect("a delta from alice"));
    let gone = bob.handle_command(ProseCommand::Style(StyleCommand::DeleteStyle {
        style: lead.clone(),
    }));
    let events = alice.apply_remote(gone.update.as_ref().expect("a delta from bob"));
    assert!(events.contains(&ProseEvent::StyleLost(lead)));
    let typed = alice.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "x".to_owned(),
    });
    assert!(
        !typed
            .display
            .iter()
            .any(|event| matches!(event, ProseEvent::StyleLost(_) | ProseEvent::StyleValues(_)))
    );
}
