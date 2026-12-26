use super::*;
use crate::message::DocChar;
use crate::message::{BlockId, BlockInit, OrderedStyle, ProseCommand, ProseEvent, StyleCommand};
use ambre_core::index::Pos;

/// Every live block in document order, with what a list gesture is allowed
/// to leave alone: its type, its marker, its text and its parent.
///
/// Comparing two of these is how the `FRAME` rows are held. A write that
/// reached a block it had no business in moves one of the four.
type Census = Vec<(
    BlockId,
    Option<BlockType>,
    Option<ListStyle>,
    String,
    Option<BlockId>,
)>;

fn census(state: &ProseState) -> Census {
    fn descend(state: &ProseState, ids: Vec<BlockId>, out: &mut Census) {
        for id in ids {
            out.push((
                id,
                state.block_type_of(&id),
                state.list_style_of(&id),
                state.text_of(&id).unwrap_or_default(),
                state.parent_of(&id),
            ));
            descend(state, state.child_blocks(&id), out);
        }
    }
    let mut out = Census::new();
    descend(state, state.root_blocks(), &mut out);
    out
}

/// The census with one block left out, for a comparison across a change
/// that block was the target of.
fn census_without(state: &ProseState, id: BlockId) -> Census {
    census_without_row(&census(state), id)
}

/// The same, over a census taken earlier.
fn census_without_row(taken: &Census, id: BlockId) -> Census {
    taken.iter().filter(|row| row.0 != id).cloned().collect()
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

/// Whether an outcome is the refusal rather than a change.
fn refused(outcome: &crate::logic::outcome::ProseOutcome) -> bool {
    matches!(outcome.display.as_slice(), [ProseEvent::Error(_)])
}

/// The decimal style, which most of these tests number with.
const DECIMAL: ListStyle = ListStyle::Ordered(OrderedStyle::Decimal);

/// A new item lands under the given parent, after the given sibling, with
/// the style it was asked for. Nothing else is written
/// (`PROSE-FEAT-138`, `PROSE-FEAT-139`).
#[test]
fn a_new_item_takes_its_place_and_its_style_and_writes_nothing_else() {
    let mut state = ProseState::new().expect("a document is built");
    let host = item(&mut state, DECIMAL);
    let tail = item(&mut state, DECIMAL);
    let before = census(&state);

    state.handle_command(ProseCommand::InsertBlock {
        parent_id: Some(host),
        after_id: None,
        init: BlockInit::ListItem {
            style: ListStyle::Todo(crate::message::TodoMark::Done),
        },
        style_id: None,
    });
    let child = *state
        .child_blocks(&host)
        .first()
        .expect("the item landed under its parent");

    assert_eq!(state.parent_of(&child), Some(host));
    assert_eq!(
        state.list_style_of(&child),
        Some(ListStyle::Todo(crate::message::TodoMark::Done))
    );
    assert_eq!(state.block_type_of(&tail), Some(BlockType::ListItem));
    assert_eq!(census_without(&state, child), before);
}

/// A style change reaches the item's marker and nothing else
/// (`PROSE-FEAT-140`, `PROSE-FEAT-278`, `PROSE-FEAT-141`).
#[test]
fn a_style_change_reaches_the_marker_alone() {
    let mut state = ProseState::new().expect("a document is built");
    let first = item(&mut state, DECIMAL);
    let second = item(&mut state, ListStyle::Bullet);
    state.handle_command(ProseCommand::InsertText {
        block_id: first,
        pos: Pos::<DocChar>::ZERO,
        text: "kept".to_owned(),
    });
    let before = census(&state);

    state.handle_command(ProseCommand::SetListStyle {
        block_id: first,
        style: ListStyle::Todo(crate::message::TodoMark::Done),
    });
    assert_eq!(
        state.list_style_of(&first),
        Some(ListStyle::Todo(crate::message::TodoMark::Done))
    );
    // The ticked state is the one a checkbox carries, and it is read back.
    state.handle_command(ProseCommand::SetListStyle {
        block_id: first,
        style: ListStyle::Todo(crate::message::TodoMark::Open),
    });
    assert_eq!(
        state.list_style_of(&first),
        Some(ListStyle::Todo(crate::message::TodoMark::Open))
    );

    assert_eq!(state.text_of(&first).unwrap_or_default(), "kept");
    assert_eq!(state.parent_of(&first), None);
    assert_eq!(state.list_style_of(&second), Some(ListStyle::Bullet));
    // Only the first item's marker moved, so every other row is as it was.
    assert_eq!(
        census_without(&state, first),
        census_without_row(&before, first)
    );
}

/// An indented item becomes a child of its previous neighbour, its
/// descendants follow it, and its text and style are untouched
/// (`PROSE-FEAT-142`, `PROSE-FEAT-143`, `PROSE-FEAT-144`).
#[test]
fn an_indented_item_carries_its_subtree_under_its_neighbour() {
    let mut state = ProseState::new().expect("a document is built");
    let first = item(&mut state, DECIMAL);
    let second = item(&mut state, DECIMAL);
    state.handle_command(ProseCommand::InsertText {
        block_id: second,
        pos: Pos::<DocChar>::ZERO,
        text: "kept".to_owned(),
    });
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: Some(second),
        after_id: None,
        init: BlockInit::ListItem {
            style: ListStyle::Bullet,
        },
        style_id: None,
    });
    let child = *state.child_blocks(&second).first().expect("a child item");

    state.handle_command(ProseCommand::IndentList { block_id: second });

    assert_eq!(state.parent_of(&second), Some(first));
    // The subtree moved as one: the child kept its parent, which moved.
    assert_eq!(state.parent_of(&child), Some(second));
    assert_eq!(state.text_of(&second).unwrap_or_default(), "kept");
    assert_eq!(state.list_style_of(&second), Some(DECIMAL));
}

/// Indenting the first item of a run is refused and changes nothing
/// (`PROSE-FEAT-028`).
#[test]
fn indenting_the_first_item_of_a_run_is_refused() {
    let mut state = ProseState::new().expect("a document is built");
    let first = item(&mut state, DECIMAL);
    item(&mut state, DECIMAL);
    // The root paragraph sits before the first item, and a paragraph is no
    // item to nest under. The first item of the run has no target.
    let before = census(&state);

    let outcome = state.handle_command(ProseCommand::IndentList { block_id: first });

    assert!(refused(&outcome), "{:?}", outcome.display);
    assert!(outcome.update.is_none(), "a refusal exports no delta");
    assert_eq!(census(&state), before);
}

/// A nested item rises to its grandparent, after its former parent's
/// subtree, keeping its text (`PROSE-FEAT-145`, `PROSE-FEAT-146`).
#[test]
fn an_outdented_item_rises_after_the_subtree_it_leaves() {
    let mut state = ProseState::new().expect("a document is built");
    let first = item(&mut state, DECIMAL);
    let second = item(&mut state, DECIMAL);
    let third = item(&mut state, DECIMAL);
    state.handle_command(ProseCommand::IndentList { block_id: second });
    // Twice: the first indent puts the third item beside the second, under
    // the first, and the second indent nests it under the second.
    state.handle_command(ProseCommand::IndentList { block_id: third });
    state.handle_command(ProseCommand::IndentList { block_id: third });
    state.handle_command(ProseCommand::InsertText {
        block_id: third,
        pos: Pos::<DocChar>::ZERO,
        text: "kept".to_owned(),
    });
    assert_eq!(state.parent_of(&third), Some(second));

    state.handle_command(ProseCommand::UnindentList { block_id: third });

    assert_eq!(state.parent_of(&third), Some(first));
    assert_eq!(state.child_blocks(&first), vec![second, third]);
    assert_eq!(state.text_of(&third).unwrap_or_default(), "kept");
    assert_eq!(state.list_style_of(&second), Some(DECIMAL));
}

/// Outdenting a top-level item turns it into an ordinary paragraph, and
/// its text stays (`PROSE-FEAT-027`, `PROSE-FEAT-146`).
#[test]
fn outdenting_a_top_level_item_leaves_the_list() {
    let mut state = ProseState::new().expect("a document is built");
    let only = item(&mut state, DECIMAL);
    let neighbour = item(&mut state, DECIMAL);
    state.handle_command(ProseCommand::InsertText {
        block_id: only,
        pos: Pos::<DocChar>::ZERO,
        text: "kept".to_owned(),
    });

    state.handle_command(ProseCommand::UnindentList { block_id: only });

    assert_eq!(state.block_type_of(&only), Some(BlockType::Paragraph));
    assert_eq!(state.list_style_of(&only), None);
    assert_eq!(state.text_of(&only).unwrap_or_default(), "kept");
    // The item it leaves behind keeps its own marker.
    assert_eq!(state.list_style_of(&neighbour), Some(DECIMAL));
}

/// A list gesture is refused on a block that is no list item.
#[test]
fn a_list_gesture_is_refused_on_a_block_that_is_no_item() {
    let mut state = ProseState::new().expect("a document is built");
    let paragraph = state.root_blocks()[0];
    for command in [
        ProseCommand::SetListStyle {
            block_id: paragraph,
            style: DECIMAL,
        },
        ProseCommand::IndentList {
            block_id: paragraph,
        },
        ProseCommand::UnindentList {
            block_id: paragraph,
        },
    ] {
        let outcome = state.handle_command(command);
        assert!(refused(&outcome), "{:?}", outcome.display);
    }
    assert_eq!(state.block_type_of(&paragraph), Some(BlockType::Paragraph));
}

/// A document of one paragraph that holds `text`.
fn paragraph_of(text: &str) -> (ProseState, BlockId) {
    let mut state = ProseState::new().expect("a document is built");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: text.to_owned(),
    });
    (state, block)
}

/// Ask for the list a typed hyphen starts.
fn start(state: &mut ProseState, block_id: BlockId) -> crate::logic::outcome::ProseOutcome {
    state.handle_command(ProseCommand::StartTypedList {
        block_id,
        marker: TypedMarker::Hyphen,
    })
}

/// `PROSE-FEAT-452`: the item keeps the marks of its text, its alignment and
/// its named style, and every other block stays as it was.
#[test]
fn a_typed_list_keeps_the_text_the_settings_and_the_other_blocks() {
    let (mut state, block) = paragraph_of("- bold");
    let neighbour = item(&mut state, DECIMAL);
    let spot = |at| (block, Pos::<DocChar>::new(at));
    state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: ambre_core::index::Span::<DocChar>::from_usize_range(2..6),
        key: "b".into(),
        value: None,
    });
    state.handle_command(ProseCommand::SetParagraphStyle {
        block_id: block,
        style: ParagraphStyle {
            align: Some(crate::message::Align::Center),
            ..ParagraphStyle::default()
        },
    });
    state.handle_command(ProseCommand::Style(
        StyleCommand::CreateStyleFromSelection {
            anchor: spot(0),
            focus: spot(0),
            name: ambre_core::Opaque::new("Mine".to_owned()),
            kind: document::sheet::StyleKind::Paragraph,
        },
    ));
    let tree = |state: &ProseState| document::blocks(state.crdt());
    let id = crate::logic::outcome::tree_id(block);
    let named = document::style_of(&tree(&state), &id);
    assert!(named.is_some(), "the paragraph names its style");
    let settings = document::read_paragraph_style(&tree(&state), &id);
    let before = census(&state);

    start(&mut state, block);

    assert_eq!(state.list_style_of(&block), Some(ListStyle::Bullet));
    let body = document::get_block_text(state.crdt(), &id);
    let runs = crate::logic::text::marked_runs(&body, crate::logic::text::body_span(&body));
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text, "bold");
    assert_eq!(runs[0].marks.len(), 1);
    assert_eq!(document::style_of(&tree(&state), &id), named);
    assert_eq!(
        document::read_paragraph_style(&tree(&state), &id).align,
        settings.align
    );
    assert_eq!(
        census_without(&state, block),
        census_without_row(&before, block)
    );
    assert_eq!(state.list_style_of(&neighbour), Some(DECIMAL));
}

/// `PROSE-FEAT-454`: a quote, a header and a footnote take the characters as
/// text. The command writes nothing and reports nothing.
#[test]
fn a_typed_marker_stays_text_in_a_quote_a_header_and_a_note() {
    let (mut state, quote) = paragraph_of("- said");
    let spot = (quote, Pos::<DocChar>::ZERO);
    state.handle_command(ProseCommand::SetSelectionKind {
        anchor: spot,
        focus: spot,
        kind: crate::message::ParagraphKind::Quote,
    });
    let outcome = start(&mut state, quote);
    assert!(outcome.display.is_empty() && outcome.update.is_none());
    assert_eq!(state.block_type_of(&quote), Some(BlockType::Paragraph));

    for key in [document::NodeKey::Band, document::NodeKey::Note] {
        let (mut state, aside) = paragraph_of("- kept");
        let tree = document::blocks(state.crdt());
        document::node_of(&tree, &crate::logic::outcome::tree_id(aside))
            .expect("a live block")
            .insert(key, true)
            .expect("the key is written");
        state.crdt().commit();
        let outcome = start(&mut state, aside);
        assert!(outcome.display.is_empty() && outcome.update.is_none());
        assert_eq!(state.block_type_of(&aside), Some(BlockType::Paragraph));
        assert_eq!(state.text_of(&aside).as_deref(), Some("- kept"));
    }
}
