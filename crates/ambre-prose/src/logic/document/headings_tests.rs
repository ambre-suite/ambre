use ambre_core::index::Pos;

use crate::logic::ProseState;
use crate::message::{
    BlockId, BlockInit, DocChar, HeadingEntry, HeadingLevel, ProseCommand, ProseEvent,
};

fn fresh(peer: u64) -> ProseState {
    ProseState::with_peer(ambre_core::PeerId::new(peer)).expect("a document is built")
}

/// Append one block of the given level, or a paragraph, holding `text`.
fn append(state: &mut ProseState, level: Option<HeadingLevel>, text: &str) -> BlockId {
    let last = *state.root_blocks().last().expect("a root block");
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(last),
        init: level.map_or(BlockInit::Paragraph, |level| BlockInit::Heading { level }),
        style_id: None,
    });
    let id = *state.root_blocks().last().expect("the block was inserted");
    type_in(state, id, text);
    id
}

fn type_in(state: &mut ProseState, id: BlockId, text: &str) -> crate::logic::outcome::ProseOutcome {
    state.handle_command(ProseCommand::InsertText {
        block_id: id,
        pos: Pos::<DocChar>::ZERO,
        text: text.to_owned(),
    })
}

/// The list a set of events carries, when it carries one.
fn listed(events: &[ProseEvent]) -> Option<Vec<HeadingEntry>> {
    events.iter().find_map(|event| match event {
        ProseEvent::HeadingsUpdated { headings } => Some(headings.clone()),
        _ => None,
    })
}

/// The list the next pause answers.
fn paused(state: &mut ProseState) -> Vec<HeadingEntry> {
    let out = state.handle_view_command(ProseCommand::CountWords);
    assert!(out.update.is_none(), "a pause writes nothing");
    listed(&out.display).expect("a pause lists the headings")
}

/// Each entry as its number and its text, the way a test reads a list.
fn lines(headings: &[HeadingEntry]) -> Vec<String> {
    headings
        .iter()
        .map(|entry| format!("{} {}", entry.number, entry.text))
        .collect()
}

/// `PROSE-FEAT-461`: the list holds each heading that holds text, in
/// document order, with its level, its number and its block. An empty one
/// is left out and still counts in the numbers. A paragraph is no entry.
#[test]
fn the_list_holds_each_heading_with_its_level_its_number_and_its_block() {
    let mut state = fresh(1);
    assert!(paused(&mut state).is_empty(), "a document with no heading");
    let title = append(&mut state, Some(HeadingLevel::H1), "Plan");
    append(&mut state, None, "Some text");
    append(&mut state, Some(HeadingLevel::H2), "  ");
    let budget = append(&mut state, Some(HeadingLevel::H2), " The\n budget ");
    let headings = paused(&mut state);
    assert_eq!(lines(&headings), ["1 Plan", "1.2 The budget"]);
    let read: Vec<_> = headings.iter().map(|e| (e.block_id, e.level)).collect();
    assert_eq!(
        read,
        [(title, HeadingLevel::H1), (budget, HeadingLevel::H2)]
    );
}

/// `PROSE-FEAT-462`: after a pause the list is the one of the document as it
/// stands. The steps are an open, an edit, an undo, a redo and a peer's edit.
#[test]
fn the_list_follows_local_edits_undo_redo_and_a_peer() {
    let mut alice = fresh(1);
    let first = append(&mut alice, Some(HeadingLevel::H1), "One");
    append(&mut alice, Some(HeadingLevel::H1), "Two");
    let mut bob = fresh(2);
    bob.import_snapshot(&alice.export_snapshot())
        .expect("the document opens");
    assert_eq!(lines(&paused(&mut bob)), ["1 One", "2 Two"], "just opened");

    let to_paragraph = ProseCommand::SetHeadingLevel {
        block_id: first,
        level: None,
    };
    let mut steps = [
        (to_paragraph, vec!["1 Two"]),
        (ProseCommand::Undo, vec!["1 One", "2 Two"]),
        (ProseCommand::Redo, vec!["1 Two"]),
    ]
    .into_iter();
    assert!(steps.all(|(command, expected)| {
        let delta = alice.handle_command(command).update;
        bob.apply_remote(&delta.expect("an edit leaves"));
        lines(&paused(&mut alice)) == expected && lines(&paused(&mut bob)) == expected
    }));

    let level = ProseCommand::SetHeadingLevel {
        block_id: first,
        level: Some(HeadingLevel::H2),
    };
    let delta = bob.handle_command(level).update;
    alice.apply_remote(&delta.expect("an edit leaves"));
    assert_eq!(paused(&mut alice), paused(&mut bob));
    assert_eq!(paused(&mut alice).len(), 2, "the heading of the peer");
}

/// `PROSE-FEAT-463`: neither a key nor a change of a peer reads the headings
/// again. The pause after them does.
#[test]
fn a_key_and_a_remote_change_list_nothing() {
    let mut alice = fresh(1);
    let title = append(&mut alice, Some(HeadingLevel::H1), "One");
    let mut bob = fresh(2);
    bob.import_snapshot(&alice.export_snapshot())
        .expect("the document opens");
    let out = type_in(&mut alice, title, "x");
    assert_eq!(listed(&out.display), None, "a key");
    let events = bob.apply_remote(&out.update.expect("an edit leaves"));
    assert_eq!(listed(&events), None, "a peer's key");
    assert_eq!(lines(&paused(&mut bob)), ["1 xOne"]);
}

/// `PROSE-FEAT-461`: a heading in a cell names the table a layout places for
/// it, so a jump has a block to reach.
#[test]
fn a_heading_in_a_cell_names_its_table() {
    let mut state = fresh(1);
    let last = *state.root_blocks().last().expect("a root block");
    state.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(last),
        rows: ambre_core::index::Len::new(1),
        cols: ambre_core::index::Len::new(1),
    });
    let table = *state.root_blocks().last().expect("the table");
    let tree = crate::logic::document::blocks(&state.doc);
    let mut inner = crate::logic::outcome::tree_id(table);
    while let Some(child) = crate::logic::document::children_of(&tree, Some(inner)).first() {
        inner = *child;
    }
    let cell_text = crate::logic::outcome::block_id(inner);
    state.handle_command(ProseCommand::SetHeadingLevel {
        block_id: cell_text,
        level: Some(HeadingLevel::H1),
    });
    type_in(&mut state, cell_text, "In a cell");
    let headings = paused(&mut state);
    let read: Vec<_> = headings.iter().map(|e| (e.block_id, e.placed)).collect();
    assert_eq!(read, [(cell_text, table)]);
}

/// `PROSE-FEAT-461`: a note is no part of the body, so a heading a peer
/// makes of one is left out.
#[test]
fn a_heading_in_a_note_is_left_out() {
    let mut state = fresh(1);
    let title = append(&mut state, Some(HeadingLevel::H1), "One");
    state.handle_command(ProseCommand::InsertFootnote {
        block_id: title,
        pos: Pos::<DocChar>::ZERO,
        note_text: "A note".to_owned(),
    });
    let tree = crate::logic::document::blocks(&state.doc);
    let note = tree
        .roots()
        .into_iter()
        .find(|id| crate::logic::document::is_aside(&tree, id))
        .expect("the note has its block");
    state.handle_command(ProseCommand::SetHeadingLevel {
        block_id: crate::logic::outcome::block_id(note),
        level: Some(HeadingLevel::H1),
    });
    assert_eq!(
        crate::logic::document::numbering::heading_numbers(&tree).len(),
        2,
        "the note is a heading"
    );
    let headings = paused(&mut state);
    let read: Vec<_> = headings.iter().map(|e| e.block_id).collect();
    assert_eq!(read, [title]);
}
