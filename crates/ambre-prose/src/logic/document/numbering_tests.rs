use super::*;
use crate::logic::ProseState;
use crate::message::{BlockId, BlockInit, ListStyle, OrderedStyle, ProseCommand};

/// Append one heading of `level` at the end of the document.
fn heading(state: &mut ProseState, level: u8) -> BlockId {
    let last = *state.root_blocks().last().expect("the document has a root");
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(last),
        init: BlockInit::Heading {
            level: HeadingLevel::new(level).expect("a level of one to six"),
        },
        style_id: None,
    });
    *state.root_blocks().last().expect("the heading landed")
}

/// Write a level no command can carry, the way an import leaves one
/// (`PROSE-FEAT-094`).
fn store_raw_level(state: &ProseState, id: &BlockId, level: i64) {
    let tree = document::blocks(state.document());
    let node =
        document::node_of(&tree, &crate::logic::outcome::tree_id(*id)).expect("a live block");
    let attrs = document::attrs_at(&node).expect("the attribute map");
    attrs
        .insert(document::AttrKey::Level, level)
        .expect("the level is stored");
    state.document().commit();
}

/// Everything the document stores on one block.
fn stored(state: &ProseState, id: &BlockId) -> loro::LoroValue {
    let tree = document::blocks(state.document());
    document::node_of(&tree, &crate::logic::outcome::tree_id(*id))
        .expect("a live block")
        .map()
        .get_deep_value()
}

/// The numbers of the document, in document order.
fn numbers(state: &ProseState) -> Vec<Vec<u32>> {
    heading_numbers(&document::blocks(state.document()))
        .into_iter()
        .map(|(_, number)| number.parts().to_vec())
        .collect()
}

/// The number a heading is drawn with is the one its position implies
/// (`PROSE-FEAT-030`).
#[test]
fn a_heading_is_numbered_by_the_headings_before_it() {
    let mut state = ProseState::new().expect("a document is built");
    for level in [1, 2, 2, 1, 2, 3] {
        heading(&mut state, level);
    }
    assert_eq!(
        numbers(&state),
        vec![
            vec![1],
            vec![1, 1],
            vec![1, 2],
            vec![2],
            vec![2, 1],
            vec![2, 1, 1],
        ]
    );
}

/// A heading inserted in the middle renumbers the ones after it, and
/// nothing is written to them (`PROSE-FEAT-030`, `PROSE-FEAT-090`).
#[test]
fn an_insertion_renumbers_what_follows_it() {
    let mut state = ProseState::new().expect("a document is built");
    let first = heading(&mut state, 1);
    let last = heading(&mut state, 1);
    assert_eq!(numbers(&state), vec![vec![1], vec![2]]);
    let before = stored(&state, &last);

    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::Heading {
            level: HeadingLevel::H1,
        },
        style_id: None,
    });
    assert_eq!(numbers(&state), vec![vec![1], vec![2], vec![3]]);
    assert_eq!(
        stored(&state, &last),
        before,
        "the renumbered heading was written to"
    );
}

/// A stored level outside one to six is numbered as the nearest level
/// inside it, and stays as it was stored (`PROSE-FEAT-029`,
/// `PROSE-FEAT-091`).
#[test]
fn a_level_outside_the_range_is_numbered_at_the_nearest_one() {
    let mut state = ProseState::new().expect("a document is built");
    let low = heading(&mut state, 1);
    let high = heading(&mut state, 1);
    store_raw_level(&state, &low, 0);
    store_raw_level(&state, &high, 9);

    // Zero numbers as a level one, and nine as a level six under it.
    assert_eq!(numbers(&state), vec![vec![1], vec![1, 0, 0, 0, 0, 1]]);
    assert_eq!(
        state.heading_level_of(&low).map(document::StoredLevel::get),
        Some(0)
    );
    assert_eq!(
        state
            .heading_level_of(&high)
            .map(document::StoredLevel::get),
        Some(9)
    );
}

/// Numbering writes nothing: the document after a numbering pass is the
/// document before it (`PROSE-FEAT-090`, `PROSE-FEAT-091`).
///
/// The number and the place in the outline are derived on every read. A
/// document that held either would have to rewrite them on each insertion,
/// and two peers would then merge two numberings.
#[test]
fn numbering_leaves_the_document_untouched() {
    let mut state = ProseState::new().expect("a document is built");
    for level in [1, 3, 2] {
        heading(&mut state, level);
    }
    let before = state.document().get_deep_value();
    let _ = numbers(&state);
    let _ = compute_heading_number(
        &document::blocks(state.document()),
        &crate::logic::outcome::tree_id(state.root_blocks()[1]),
    );
    assert_eq!(state.document().get_deep_value(), before);
}

/// One heading's number is the one the whole walk gives it
/// (`PROSE-FEAT-030`).
#[test]
fn one_heading_reads_the_same_number_as_the_walk() {
    let mut state = ProseState::new().expect("a document is built");
    for level in [1, 2, 2, 1] {
        heading(&mut state, level);
    }
    let tree = document::blocks(state.document());
    for (id, number) in heading_numbers(&tree) {
        assert_eq!(compute_heading_number(&tree, &id), Some(number));
    }
}

/// A block that is not a live heading has no number (`PROSE-FEAT-030`).
#[test]
fn a_block_that_is_no_heading_has_no_number() {
    let mut state = ProseState::new().expect("a document is built");
    let paragraph = state.root_blocks()[0];
    heading(&mut state, 1);
    let tree = document::blocks(state.document());
    assert!(
        compute_heading_number(&tree, &crate::logic::outcome::tree_id(paragraph)).is_none(),
        "a paragraph carries no heading number"
    );
}

/// Append one list item of `style` at the end of the document.
fn item(state: &mut ProseState, style: ListStyle) -> BlockId {
    let last = *state.root_blocks().last().expect("the document has a root");
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(last),
        init: BlockInit::ListItem { style },
        style_id: None,
    });
    *state.root_blocks().last().expect("the item landed")
}

/// Append one paragraph at the end of the document.
fn paragraph(state: &mut ProseState) -> BlockId {
    let last = *state.root_blocks().last().expect("the document has a root");
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(last),
        init: BlockInit::Paragraph,
        style_id: None,
    });
    *state.root_blocks().last().expect("the paragraph landed")
}

/// The ordinal of one block.
fn ordinal(state: &ProseState, id: &BlockId) -> Option<u32> {
    compute_ordinal(
        &document::blocks(state.document()),
        &crate::logic::outcome::tree_id(*id),
    )
    .map(Ordinal::<ListItem>::get)
}

/// The decimal style, which most of these tests number with.
const DECIMAL: ListStyle = ListStyle::Ordered(OrderedStyle::Decimal);

/// Neighbours of one style are numbered one after the other, and a
/// neighbour of any other kind ends the run (`PROSE-FEAT-026`).
#[test]
fn an_ordinal_counts_the_unbroken_run_of_one_style() {
    let mut state = ProseState::new().expect("a document is built");
    let first = item(&mut state, DECIMAL);
    let second = item(&mut state, DECIMAL);
    let bullet = item(&mut state, ListStyle::Bullet);
    let roman = item(&mut state, ListStyle::Ordered(OrderedStyle::LowerRoman));

    assert_eq!(ordinal(&state, &first), Some(1));
    assert_eq!(ordinal(&state, &second), Some(2));
    // A bullet carries no ordinal, and it is what ends the run.
    assert_eq!(ordinal(&state, &bullet), None);
    // Another numbering style is another run, so it starts again at one.
    assert_eq!(ordinal(&state, &roman), Some(1));
}

/// A run that resumes after an interruption starts again at one
/// (`PROSE-FEAT-136`).
#[test]
fn a_run_that_resumes_after_an_interruption_starts_at_one() {
    let mut state = ProseState::new().expect("a document is built");
    item(&mut state, DECIMAL);
    item(&mut state, DECIMAL);
    paragraph(&mut state);
    let resumed = item(&mut state, DECIMAL);
    let after = item(&mut state, DECIMAL);

    assert_eq!(ordinal(&state, &resumed), Some(1));
    assert_eq!(ordinal(&state, &after), Some(2));
}

/// A nested item is numbered among its own siblings, and its depth is the
/// parent chain rather than a stored number (`PROSE-005`,
/// `PROSE-FEAT-026`).
#[test]
fn a_nested_run_is_numbered_and_measured_on_its_own_level() {
    let mut state = ProseState::new().expect("a document is built");
    let first = item(&mut state, DECIMAL);
    let second = item(&mut state, DECIMAL);
    state.handle_command(ProseCommand::IndentList { block_id: second });

    let tree = document::blocks(state.document());
    assert_eq!(
        list_depth(&tree, &crate::logic::outcome::tree_id(first)),
        Count::<ListDepth>::ZERO
    );
    assert_eq!(
        list_depth(&tree, &crate::logic::outcome::tree_id(second)),
        Count::<ListDepth>::new(1)
    );
    // The nested item opens a run of its own under its new parent.
    assert_eq!(ordinal(&state, &second), Some(1));
}

/// Reading an ordinal writes nothing, and no ordinal is stored
/// (`PROSE-FEAT-002`).
#[test]
fn reading_the_ordinals_leaves_the_document_untouched() {
    let mut state = ProseState::new().expect("a document is built");
    let first = item(&mut state, DECIMAL);
    let second = item(&mut state, DECIMAL);
    let before = state.document().get_deep_value();
    assert_eq!(ordinal(&state, &first), Some(1));
    assert_eq!(ordinal(&state, &second), Some(2));
    assert_eq!(state.document().get_deep_value(), before);
}

/// An item inserted in the middle renumbers the ones after it, and no write
/// reaches them (`PROSE-FEAT-002`, `PROSE-FEAT-139`).
#[test]
fn an_inserted_item_renumbers_the_ones_after_it() {
    let mut state = ProseState::new().expect("a document is built");
    let first = item(&mut state, DECIMAL);
    let last = item(&mut state, DECIMAL);
    assert_eq!(ordinal(&state, &last), Some(2));
    let before = stored(&state, &last);

    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::ListItem { style: DECIMAL },
        style_id: None,
    });
    assert_eq!(ordinal(&state, &last), Some(3));
    assert_eq!(
        stored(&state, &last),
        before,
        "the renumbered item was written to"
    );
}

/// A block that is no ordered item has no ordinal.
#[test]
fn a_block_that_is_no_ordered_item_has_no_ordinal() {
    let mut state = ProseState::new().expect("a document is built");
    let bullet = item(&mut state, ListStyle::Bullet);
    let ticked = item(&mut state, ListStyle::Todo(crate::message::TodoMark::Open));
    let text = paragraph(&mut state);

    assert_eq!(ordinal(&state, &bullet), None);
    assert_eq!(ordinal(&state, &ticked), None);
    assert_eq!(ordinal(&state, &text), None);
}
