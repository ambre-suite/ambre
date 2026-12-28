use ambre_core::index::{Len, Pos};

use crate::logic::ProseState;
use crate::logic::outcome::ProseOutcome;
use crate::message::{
    BlockId, BlockInit, DocChar, ListStyle, MoveStep, ProseCommand, ProseEvent, ProseRefusal,
};

type Spot = (BlockId, Pos<DocChar>);

const START: Pos<DocChar> = Pos::<DocChar>::ZERO;

/// A document whose root blocks are paragraphs of these texts.
fn page(texts: &[&str]) -> (ProseState, Vec<BlockId>) {
    let mut state = ProseState::new().expect("a document is built");
    for text in texts {
        let _ = add(&mut state, BlockInit::Paragraph, text);
    }
    state.handle_command(ProseCommand::DeleteBlock {
        block_id: state.root_blocks()[0],
    });
    let blocks = state.root_blocks();
    (state, blocks)
}

/// Add one block at the end of the body. Answers it.
fn add(state: &mut ProseState, init: BlockInit, text: &str) -> BlockId {
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: state.root_blocks().last().copied(),
        init,
        style_id: None,
    });
    let block = *state.root_blocks().last().unwrap();
    if !text.is_empty() {
        state.handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: START,
            text: text.to_owned(),
        });
    }
    block
}

fn step(state: &mut ProseState, from: Spot, to: Spot, step: MoveStep) -> bool {
    let out = state.handle_command(ProseCommand::MoveSelection {
        anchor: from,
        focus: to,
        step,
    });
    assert_eq!(refusal(&out), None);
    out.update.is_some()
}

fn refusal(outcome: &ProseOutcome) -> Option<ProseRefusal> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Error(error) => Some(error.reason.clone()),
        _ => None,
    })
}

/// The texts of the root blocks, in order.
fn texts(state: &ProseState) -> Vec<String> {
    let blocks = state.root_blocks();
    blocks
        .iter()
        .map(|block| state.text_of(block).unwrap_or_default())
        .collect()
}

/// `PROSE-192`: the block of a caret goes past one neighbour, up then down,
/// and keeps its id.
#[test]
fn a_block_goes_past_one_neighbour() {
    let (mut state, blocks) = page(&["one", "two", "three"]);
    let at = (blocks[2], Pos::<DocChar>::new(2));
    assert!(step(&mut state, at, at, MoveStep::Up));
    assert_eq!(texts(&state), ["one", "three", "two"]);
    assert!(step(&mut state, at, at, MoveStep::Up));
    assert_eq!(state.root_blocks(), [blocks[2], blocks[0], blocks[1]]);
    assert!(step(&mut state, at, at, MoveStep::Down));
    assert_eq!(texts(&state), ["one", "three", "two"]);
}

/// `PROSE-192`: the blocks a selection touches keep their order, whichever
/// end it started from, and one undo takes the whole move back.
#[test]
fn the_blocks_of_a_selection_move_as_one() {
    let (mut state, blocks) = page(&["one", "two", "three", "four"]);
    let (from, to) = (
        (blocks[1], Pos::<DocChar>::new(1)),
        (blocks[2], Pos::<DocChar>::new(2)),
    );
    assert!(step(&mut state, to, from, MoveStep::Down));
    assert_eq!(texts(&state), ["one", "four", "two", "three"]);
    state.handle_command(ProseCommand::Undo);
    assert_eq!(texts(&state), ["one", "two", "three", "four"]);
    assert!(step(&mut state, from, to, MoveStep::Up));
    assert_eq!(texts(&state), ["two", "three", "one", "four"]);
    // A selection that ends at the start of a block holds no letter of it.
    let end = (blocks[0], START);
    assert!(step(&mut state, (blocks[1], START), end, MoveStep::Down));
    assert_eq!(texts(&state), ["one", "two", "three", "four"]);
}

/// `PROSE-193`: with no block on that side, nothing is written, for a block
/// alone and for the whole document.
#[test]
fn a_block_at_the_end_stays() {
    let (mut state, blocks) = page(&["one", "two"]);
    let (first, last) = ((blocks[0], START), (blocks[1], Pos::<DocChar>::new(3)));
    assert!(!step(&mut state, first, first, MoveStep::Up));
    assert!(!step(&mut state, last, last, MoveStep::Down));
    assert!(!step(&mut state, first, last, MoveStep::Up));
    assert!(!step(&mut state, first, last, MoveStep::Down));
    assert_eq!(texts(&state), ["one", "two"]);
}

/// `PROSE-194`: a caret in a cell moves the table whole, and a selection from
/// a paragraph into a cell moves both.
#[test]
fn a_table_moves_whole() {
    let (mut state, blocks) = page(&["one", "two"]);
    state.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(blocks[1]),
        rows: Len::new(2),
        cols: Len::new(2),
    });
    let table = state.root_blocks()[2];
    let row = state.child_blocks(&table)[1];
    let cell = state.child_blocks(&row)[1];
    let inside = (state.child_blocks(&cell)[0], START);
    assert!(step(&mut state, inside, inside, MoveStep::Up));
    assert_eq!(state.root_blocks(), [blocks[0], table, blocks[1]]);
    state.handle_command(ProseCommand::InsertText {
        block_id: inside.0,
        pos: START,
        text: "x".to_owned(),
    });
    let (from, to) = ((blocks[0], START), (inside.0, Pos::<DocChar>::new(1)));
    assert!(step(&mut state, from, to, MoveStep::Down));
    assert_eq!(state.root_blocks(), [blocks[1], blocks[0], table]);
}

/// `PROSE-195`: an item takes the items nested under it, and moves among the
/// items of its own parent.
#[test]
fn an_item_takes_its_items_along() {
    let (mut state, blocks) = page(&["one"]);
    let style = ListStyle::Bullet;
    let items: Vec<BlockId> = ["a", "b", "c", "d"]
        .map(|text| add(&mut state, BlockInit::ListItem { style }, text))
        .to_vec();
    for block_id in [items[2], items[1]] {
        state.handle_command(ProseCommand::IndentList { block_id });
    }
    state.handle_command(ProseCommand::IndentList { block_id: items[2] });
    let nested = state.child_blocks(&items[0]);
    assert!(nested.contains(&items[1]), "{nested:?}");
    let (at, inner) = ((items[0], START), (items[1], START));
    assert!(step(&mut state, at, inner, MoveStep::Up));
    assert_eq!(state.root_blocks(), [items[0], blocks[0], items[3]]);
    assert_eq!(state.child_blocks(&items[0]), nested);
    assert!(
        !step(&mut state, inner, inner, MoveStep::Up),
        "the first item of its parent"
    );
}

/// `PROSE-193`: a header holds one line, which has no place to go. While the
/// user suggests changes, the move is refused.
#[test]
fn a_header_and_a_suggestion_move_nothing() {
    let (mut state, blocks) = page(&["one", "two"]);
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    let band = (state.bands().header.expect("a header"), START);
    assert!(!step(&mut state, band, band, MoveStep::Down));
    state.set_user_id(ambre_core::id::Id::mint());
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Suggesting,
    });
    let at = (blocks[0], START);
    let out = state.handle_command(ProseCommand::MoveSelection {
        anchor: at,
        focus: at,
        step: MoveStep::Down,
    });
    assert_eq!(refusal(&out), Some(ProseRefusal::NotWhileSuggesting));
    assert_eq!(texts(&state), ["one", "two"]);
}

/// `PROSE-192`: Alice moves a paragraph while Bob writes in it, then each
/// moves it another way. Both documents hold it once, in one order.
#[test]
fn two_people_move_and_write_in_one_block() {
    let (mut alice, blocks) = page(&["one", "two", "three", "four"]);
    let mut bob = ProseState::new().expect("a document is built");
    let share = |from: &ProseState, to: &mut ProseState| {
        let bytes = from.crdt().export(loro::ExportMode::all_updates());
        to.apply_remote(&ambre_core::Payload::new(bytes.expect("exported")));
    };
    share(&alice, &mut bob);
    let at = (blocks[2], START);
    assert!(step(&mut alice, at, at, MoveStep::Up));
    bob.handle_command(ProseCommand::InsertText {
        block_id: blocks[2],
        pos: START,
        text: "x".to_owned(),
    });
    share(&alice, &mut bob);
    share(&bob, &mut alice);
    assert_eq!(texts(&alice), texts(&bob));
    assert_eq!(texts(&alice)[1], "xthree");
    assert!(step(&mut alice, at, at, MoveStep::Up));
    assert!(step(&mut bob, at, at, MoveStep::Down));
    share(&alice, &mut bob);
    share(&bob, &mut alice);
    assert_eq!(texts(&alice), texts(&bob));
    let held = texts(&alice);
    assert_eq!(held.iter().filter(|text| *text == "xthree").count(), 1);
    assert_eq!(held.len(), 4);
}

/// Delete the blocks from one place to another.
fn delete(state: &mut ProseState, from: Spot, to: Spot) -> ProseOutcome {
    state.handle_command(ProseCommand::DeleteBlocks {
        anchor: from,
        focus: to,
    })
}

/// `PROSE-198`: the blocks of a selection leave in one undo step, and a
/// document left empty takes an empty paragraph.
#[test]
fn the_blocks_of_a_selection_are_deleted_as_one() {
    let (mut state, blocks) = page(&["one", "two", "three", "four"]);
    let inside = Pos::<DocChar>::new(1);
    delete(&mut state, (blocks[2], inside), (blocks[1], START));
    assert_eq!(texts(&state), ["one", "four"]);
    state.handle_command(ProseCommand::Undo);
    assert_eq!(texts(&state), ["one", "two", "three", "four"]);
    let roots = state.root_blocks();
    let ends = (roots[0], *roots.last().expect("a block"));
    delete(&mut state, (ends.0, START), (ends.1, inside));
    assert_eq!(texts(&state), [""]);
    state.handle_command(ProseCommand::Undo);
    assert_eq!(texts(&state), ["one", "two", "three", "four"]);
}

/// `PROSE-199`: a deletion in a header, or while the user suggests changes,
/// writes nothing.
#[test]
fn a_header_and_a_suggestion_delete_nothing() {
    let (mut state, blocks) = page(&["one", "two"]);
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    let band = (state.bands().header.expect("a header"), START);
    delete(&mut state, band, band);
    assert_eq!(state.bands().header, Some(band.0));
    state.set_user_id(ambre_core::id::Id::mint());
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Suggesting,
    });
    let out = delete(&mut state, (blocks[0], START), (blocks[0], START));
    assert_eq!(refusal(&out), Some(ProseRefusal::NotWhileSuggesting));
    assert_eq!(texts(&state), ["one", "two"]);
}
