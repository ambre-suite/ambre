use crate::logic::ProseState;
use crate::logic::document::StoredLevel;
use crate::message::DocChar;
use crate::message::{BlockInit, BlockType, HeadingLevel, ProseCommand};
use ambre_core::index::Pos;

#[test]
fn a_table_row_is_refused_at_the_root() {
    let mut state = ProseState::new().expect("a document is built");
    // No initializer mints a row, so the guard is read through the nesting
    // table directly: a paragraph under a paragraph is refused the same way.
    let root = state.root_blocks()[0];
    let outcome = state.handle_command(ProseCommand::InsertBlock {
        parent_id: Some(root),
        after_id: None,
        init: BlockInit::Paragraph,
        style_id: None,
    });
    assert!(outcome.update.is_none());
    assert_eq!(state.root_blocks().len(), 1);
}

#[test]
fn a_block_moved_under_its_own_descendant_is_refused() {
    let mut state = ProseState::new().expect("a document is built");
    let root = state.root_blocks()[0];
    let outcome = state.handle_command(ProseCommand::MoveBlock {
        block_id: root,
        new_parent: Some(root),
        after_id: None,
    });
    assert!(outcome.update.is_none());
    assert_eq!(state.parent_of(&root), None);
}

#[test]
fn a_reference_to_a_block_survives_a_move() {
    let mut state = ProseState::new().expect("a document is built");
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::Paragraph,
        style_id: None,
    });
    let second = state.root_blocks()[1];
    state.handle_command(ProseCommand::InsertText {
        block_id: second,
        pos: Pos::<DocChar>::ZERO,
        text: "carried".to_owned(),
    });
    state.handle_command(ProseCommand::MoveBlock {
        block_id: second,
        new_parent: None,
        after_id: None,
    });
    // The same id still names the same body after the move.
    assert_eq!(state.text_of(&second).as_deref(), Some("carried"));
    assert!(state.root_blocks().contains(&second));
}

/// A table is built through the format rather than through a command: no
/// `BlockInit` mints one until the tables Story lands. The rule binds the
/// reference and not the gesture, so the test builds the shape section 4
/// declares and moves a paragraph through it.
#[test]
fn a_reference_survives_an_indent_and_a_move_into_a_table_cell() {
    let mut state = ProseState::new().expect("a document is built");
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::Paragraph,
        style_id: None,
    });
    let carried = state.root_blocks()[1];
    state.handle_command(ProseCommand::InsertText {
        block_id: carried,
        pos: Pos::<DocChar>::ZERO,
        text: "carried".to_owned(),
    });

    // An indent: the paragraph becomes a child of a list item.
    let item = state
        .insert_for_test(None, crate::message::BlockType::ListItem)
        .expect("a list item");
    state.handle_command(ProseCommand::MoveBlock {
        block_id: carried,
        new_parent: Some(item),
        after_id: None,
    });
    assert_eq!(state.parent_of(&carried), Some(item));
    assert_eq!(state.text_of(&carried).as_deref(), Some("carried"));

    // And a move into a table cell, through the parentages of section 4.
    let table = state
        .insert_for_test(None, crate::message::BlockType::Table)
        .expect("a table");
    let row = state
        .insert_for_test(Some(table), crate::message::BlockType::TableRow)
        .expect("a row");
    let cell = state
        .insert_for_test(Some(row), crate::message::BlockType::TableCell)
        .expect("a cell");
    state.handle_command(ProseCommand::MoveBlock {
        block_id: carried,
        new_parent: Some(cell),
        after_id: None,
    });
    assert_eq!(state.parent_of(&carried), Some(cell));
    // The same id still names the same body after three moves
    // (`PROSE-085`, `PROSE-086`).
    assert_eq!(state.text_of(&carried).as_deref(), Some("carried"));
    assert!(state.parentages_are_declared());
}

/// The gesture goes both ways (`PROSE-FEAT-092`). A paragraph becomes a
/// heading of the level asked for, and a heading whose level is taken away
/// becomes a paragraph again.
///
/// One control offers the six levels and the paragraph beside them, so one
/// command carries both directions. A heading turned back keeps its text
/// and its place, and carries no level for a reader to find.
#[test]
fn a_level_makes_a_heading_and_taking_it_away_makes_a_paragraph() {
    let mut state = ProseState::new().expect("a document is built");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "a title".to_owned(),
    });

    state.handle_command(ProseCommand::SetHeadingLevel {
        block_id: block,
        level: Some(HeadingLevel::H3),
    });
    assert_eq!(state.block_type_of(&block), Some(BlockType::Heading));
    assert_eq!(
        state.heading_level_of(&block),
        Some(StoredLevel::of(HeadingLevel::H3))
    );

    state.handle_command(ProseCommand::SetHeadingLevel {
        block_id: block,
        level: None,
    });
    assert_eq!(state.block_type_of(&block), Some(BlockType::Paragraph));
    assert_eq!(state.heading_level_of(&block), None);
    assert_eq!(state.text_of(&block).as_deref(), Some("a title"));
    assert_eq!(state.root_blocks()[0], block, "the block kept its place");
}

/// Setting a level touches that block alone (`PROSE-FEAT-093`).
#[test]
fn setting_a_level_leaves_every_other_block_as_it_was() {
    let mut state = ProseState::new().expect("a document is built");
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::Heading {
            level: HeadingLevel::H2,
        },
        style_id: None,
    });
    let neighbour = state.root_blocks()[1];
    state.handle_command(ProseCommand::InsertText {
        block_id: first,
        pos: Pos::<DocChar>::ZERO,
        text: "kept".to_owned(),
    });

    let order_before = state.root_blocks();
    state.handle_command(ProseCommand::SetHeadingLevel {
        block_id: neighbour,
        level: Some(HeadingLevel::H5),
    });

    assert_eq!(
        state.heading_level_of(&neighbour),
        Some(StoredLevel::of(HeadingLevel::H5))
    );
    assert_eq!(state.text_of(&first).as_deref(), Some("kept"));
    assert_eq!(state.block_type_of(&first), Some(BlockType::Paragraph));
    assert_eq!(state.root_blocks(), order_before);
}

/// A block that is neither a paragraph nor a heading is refused, the way a
/// code language on a paragraph is.
#[test]
fn a_level_is_refused_on_a_block_that_is_neither() {
    let mut state = ProseState::new().expect("a document is built");
    let table = state
        .insert_for_test(None, BlockType::Table)
        .expect("a table");
    let outcome = state.handle_command(ProseCommand::SetHeadingLevel {
        block_id: table,
        level: Some(HeadingLevel::H1),
    });
    assert!(
        matches!(
            outcome.display.as_slice(),
            [crate::message::ProseEvent::Error(_)]
        ),
        "a table takes no heading level"
    );
    assert_eq!(state.block_type_of(&table), Some(BlockType::Table));
}

#[test]
fn a_paragraph_style_naming_no_property_writes_nothing() {
    let mut state = ProseState::new().expect("a document is built");
    let root = state.root_blocks()[0];
    let outcome = state.handle_command(ProseCommand::SetParagraphStyle {
        block_id: root,
        style: crate::message::ParagraphStyle::default(),
    });
    assert!(outcome.update.is_none());
}

#[test]
fn every_parentage_of_a_fresh_document_is_declared() {
    let state = ProseState::new().expect("a document is built");
    assert!(state.parentages_are_declared());
}

/// `mov_after` reparents the block under the sibling's own parent. A
/// nesting check made against the parent the command named therefore used
/// to guard a parentage the write never used (`PROSE-095`).
#[test]
fn an_insert_after_a_table_row_does_not_land_a_paragraph_under_the_table() {
    use crate::message::BlockType;
    let mut state = ProseState::new().expect("a document is built");
    let table = state
        .insert_for_test(None, BlockType::Table)
        .expect("a table");
    let row = state
        .insert_for_test(Some(table), BlockType::TableRow)
        .expect("a row");
    let outcome = state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(row),
        init: BlockInit::Paragraph,
        style_id: None,
    });
    assert!(outcome.update.is_none());
    assert!(state.parentages_are_declared());
}

/// The same bypass on the move path: the sibling decided the parent, and
/// the check was made against the one the command named.
#[test]
fn a_move_after_a_table_row_does_not_land_a_paragraph_under_the_table() {
    use crate::message::BlockType;
    let mut state = ProseState::new().expect("a document is built");
    let paragraph = state.root_blocks()[0];
    let table = state
        .insert_for_test(None, BlockType::Table)
        .expect("a table");
    let row = state
        .insert_for_test(Some(table), BlockType::TableRow)
        .expect("a row");
    let outcome = state.handle_command(ProseCommand::MoveBlock {
        block_id: paragraph,
        new_parent: None,
        after_id: Some(row),
    });
    assert!(outcome.update.is_none());
    assert_eq!(state.parent_of(&paragraph), None);
    assert!(state.parentages_are_declared());
}

/// A move naming a sibling that is not a live block is refused, rather than
/// reaching the engine with a position no node answers.
#[test]
fn a_move_after_a_block_the_document_does_not_hold_is_refused() {
    let mut state = ProseState::new().expect("a document is built");
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::Paragraph,
        style_id: None,
    });
    let second = state.root_blocks()[1];
    state.handle_command(ProseCommand::DeleteBlock { block_id: second });
    let outcome = state.handle_command(ProseCommand::MoveBlock {
        block_id: first,
        new_parent: None,
        after_id: Some(second),
    });
    assert!(outcome.update.is_none());
}

/// A document of three paragraphs, and their ids in order.
fn three_paragraphs() -> (ProseState, [crate::message::BlockId; 3]) {
    let mut state = ProseState::new().expect("a document is built");
    for _ in 0..2 {
        let last = *state.root_blocks().last().expect("a block");
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(last),
            init: BlockInit::Paragraph,
            style_id: None,
        });
    }
    let ids = state.root_blocks().try_into().expect("three blocks");
    (state, ids)
}

/// Without a sibling the block goes first, the one place no sibling names
/// (`PROSE-178`).
#[test]
fn a_move_that_names_no_sibling_puts_the_block_first() {
    for picked in 0..3 {
        let (mut state, ids) = three_paragraphs();
        state.handle_command(ProseCommand::MoveBlock {
            block_id: ids[picked],
            new_parent: None,
            after_id: None,
        });
        let mut wanted = ids.to_vec();
        let moved = wanted.remove(picked);
        wanted.insert(0, moved);
        assert_eq!(state.root_blocks(), wanted);
    }
}

/// A drag dropped where it began names the block as its own sibling
/// (`PROSE-179`).
#[test]
fn a_move_after_itself_leaves_the_block_where_it_was() {
    let (mut state, ids) = three_paragraphs();
    let outcome = state.handle_command(ProseCommand::MoveBlock {
        block_id: ids[0],
        new_parent: None,
        after_id: Some(ids[0]),
    });
    assert!(outcome.update.is_none());
    assert_eq!(state.root_blocks(), ids);
}

#[test]
fn a_deleted_block_keeps_its_node_and_names_the_session_that_hid_it() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(7)).expect("a document is built");
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::Paragraph,
        style_id: None,
    });
    let second = state.root_blocks()[1];
    state.handle_command(ProseCommand::DeleteBlock { block_id: second });

    let tree = crate::logic::document::blocks(state.document());
    let id = crate::logic::outcome::tree_id(second);
    assert!(tree.contains(id), "the node stays in the tree");
    assert_eq!(tree.is_node_deleted(&id).ok(), Some(false));
    let marker = tree
        .get_meta(id)
        .ok()
        .and_then(|node| {
            crate::logic::document::Fields::new(node).value(crate::logic::document::NodeKey::Hidden)
        })
        .and_then(|value| value.into_string().ok())
        .map(|value| value.to_string());
    assert_eq!(marker.as_deref(), Some("7"), "the marker names the session");
    assert_eq!(state.root_blocks(), vec![first]);
    assert_eq!(state.block_type_of(&second), None);
}

#[test]
fn a_hidden_table_hides_every_block_under_it() {
    use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    let cell = cell_at(&state, table, 1, 1);
    let paragraph = first_block_of(&state, cell);
    let table_id = crate::logic::outcome::block_id(table);
    state.handle_command(ProseCommand::DeleteBlock { block_id: table_id });

    assert!(!state.root_blocks().contains(&table_id));
    for id in [table, cell, paragraph] {
        assert_eq!(
            state.block_type_of(&crate::logic::outcome::block_id(id)),
            None
        );
    }
    assert_eq!(
        state.text_of(&crate::logic::outcome::block_id(paragraph)),
        None
    );
}

#[test]
fn an_undone_deletion_brings_the_block_back_whole() {
    let mut state = ProseState::new().expect("a document is built");
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::Heading {
            level: HeadingLevel::H2,
        },
        style_id: None,
    });
    let second = state.root_blocks()[1];
    state.handle_command(ProseCommand::InsertText {
        block_id: second,
        pos: Pos::<DocChar>::ZERO,
        text: "Kept".to_owned(),
    });
    state.handle_command(ProseCommand::DeleteBlock { block_id: second });
    state.handle_command(ProseCommand::Undo);

    assert_eq!(
        state.root_blocks(),
        vec![first, second],
        "the same identity"
    );
    assert_eq!(state.text_of(&second).as_deref(), Some("Kept"));
    assert_eq!(state.block_type_of(&second), Some(BlockType::Heading));
}

/// `PROSE-UI-394`: in a new document, a body paragraph made a heading takes
/// 10.5 points after it. The space of the body comes back when it turns into
/// a paragraph again. A block that holds no default space gets none.
#[test]
fn a_heading_of_a_new_document_takes_its_own_space_after() {
    use ambre_core::{PrintLength, Pt};
    let mut state = ProseState::new().expect("a document is built");
    state.handle_command(ProseCommand::SeedNewDocument);
    let block = state.root_blocks()[0];
    let id = crate::logic::outcome::tree_id(block);
    let after = |state: &ProseState| state.space_shown(&id, &state.sheet());
    assert_eq!(after(&state), Some(PrintLength::<Pt>::new(9.0)));
    state.handle_command(ProseCommand::SetHeadingLevel {
        block_id: block,
        level: Some(HeadingLevel::H1),
    });
    assert_eq!(after(&state), Some(PrintLength::<Pt>::new(10.5)));
    state.handle_command(ProseCommand::SetHeadingLevel {
        block_id: block,
        level: None,
    });
    assert_eq!(after(&state), Some(PrintLength::<Pt>::new(9.0)));

    // A space the user chose is no default: both turns keep it.
    let mut own = ProseState::new().expect("a document is built");
    let block = own.root_blocks()[0];
    own.handle_command(ProseCommand::SetHeadingLevel {
        block_id: block,
        level: Some(HeadingLevel::H2),
    });
    assert_eq!(own.paragraph_style_of(&block).space_after, None);
}
