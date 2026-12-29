use crate::message::DocChar;
use crate::message::{HeadingLevel, TocNumbering};
use ambre_core::crdt::CrdtName as _;
use ambre_core::index::Pos;
use loro::LoroValue;

use super::ProseState;
use crate::logic::document;
use crate::logic::document::count::compute_word_count;
use crate::logic::outcome::tree_id;
use crate::message::{BlockId, BlockInit, BlockType, ProseCommand, ProseEvent, TableOfContents};
use crate::ui::state::{ProseUiState, RECOUNT_DELAY};
use ambre_core::{Instant, PageLoad};

/// A document laid out on the shipped faces, holding nothing yet.
fn fresh() -> ProseState {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    state
}

/// Append one block at the root, after the last one, and answer its id.
fn append(state: &mut ProseState, init: BlockInit, text: &str) -> BlockId {
    let last = *state.root_blocks().last().expect("a root block");
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(last),
        init,
        style_id: None,
    });
    let id = *state.root_blocks().last().expect("the block was inserted");
    if !text.is_empty() {
        state.handle_command(ProseCommand::InsertText {
            block_id: id,
            pos: Pos::<DocChar>::ZERO,
            text: text.to_owned(),
        });
    }
    id
}

fn heading(state: &mut ProseState, level: u8, text: &str) -> BlockId {
    let level = HeadingLevel::new(level).expect("a level of one to six");
    append(state, BlockInit::Heading { level }, text)
}

/// A level-two heading is measured at one and a half times the body
/// size, the scale the cascade draws it at (`PROSE-UI-287`).
#[test]
fn a_heading_is_measured_at_the_size_of_its_level() {
    let mut state = fresh();
    let title = heading(&mut state, 2, "Meeting of 12 December");
    let body = append(&mut state, BlockInit::Paragraph, "Meeting of 12 December");
    let layout = state.paginate(&[]).clone();
    let height = |id: BlockId| {
        layout
            .blocks
            .iter()
            .find(|block| block.block_id == tree_id(id))
            .map(|block| block.height.get())
            .expect("the block is laid out")
    };
    let ratio = height(title) / height(body);
    assert!((ratio - 1.5).abs() < 0.1, "a heading of level 2 at {ratio}");
}

/// A table of contents after the first block, answering its id and the
/// events the insert produced.
fn insert_toc(state: &mut ProseState, max_level: u8, numbered: TocNumbering) -> BlockId {
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertToc {
        parent_id: None,
        after_id: Some(first),
        max_level: HeadingLevel::new(max_level).expect("a depth of one to six"),
        numbered,
    });
    state
        .root_blocks()
        .into_iter()
        .find(|id| state.block_type_of(id) == Some(BlockType::Toc))
        .expect("a table of contents was inserted")
}

fn settled(state: &mut ProseState, toc: BlockId) -> TableOfContents {
    state
        .settle_toc()
        .into_iter()
        .find_map(|event| match event {
            ProseEvent::TocUpdated {
                block_id,
                toc: built,
            } if block_id == toc => Some(built),
            _ => None,
        })
        .expect("the settled layout lists the block")
}

fn texts(toc: &TableOfContents) -> Vec<&str> {
    toc.entries
        .iter()
        .map(|entry| entry.text.as_str())
        .collect()
}

/// The metadata a block carries, as a plain value.
fn meta_of(state: &ProseState, id: BlockId) -> LoroValue {
    let tree = document::blocks(state.document());
    tree.get_meta(tree_id(id))
        .map(|meta| meta.get_deep_value())
        .unwrap_or(LoroValue::Null)
}

// -- the table of contents ---------------------------------------------

#[test]
fn the_entries_are_the_headings_in_order_reading_their_own_text() {
    let mut state = fresh();
    let toc = insert_toc(&mut state, 6, TocNumbering::Plain);
    heading(&mut state, 1, "Alpha");
    append(&mut state, BlockInit::Paragraph, "Body text.");
    heading(&mut state, 2, "Beta");
    let built = settled(&mut state, toc);
    assert_eq!(texts(&built), ["Alpha", "Beta"]);
    let levels: Vec<HeadingLevel> = built.entries.iter().map(|entry| entry.level).collect();
    assert_eq!(levels, [HeadingLevel::H1, HeadingLevel::H2]);
}

#[test]
fn an_entry_reads_the_page_its_heading_starts_on() {
    let mut state = fresh();
    let toc = insert_toc(&mut state, 6, TocNumbering::Plain);
    heading(&mut state, 1, "First");
    append(&mut state, BlockInit::PageBreak, "");
    heading(&mut state, 1, "Second");
    let built = settled(&mut state, toc);
    let pages: Vec<Option<u32>> = built
        .entries
        .iter()
        .map(|entry| entry.page.map(|page| page.get()))
        .collect();
    assert_eq!(pages, [Some(1), Some(2)]);
}

/// A heading the layout places on no page draws no page number. It once
/// drew page zero, which no reader's page is.
#[test]
fn a_heading_no_layout_places_draws_no_page_number() {
    let mut state = fresh();
    let toc = insert_toc(&mut state, 6, TocNumbering::Plain);
    heading(&mut state, 1, "Lost");
    let tree = document::blocks(state.document());
    let built = crate::logic::document::toc::build(
        state.document(),
        &tree,
        &tree_id(toc),
        &std::collections::HashMap::new(),
    )
    .expect("a live table of contents");
    assert_eq!(crate::logic::document::toc::lines(&built), "Lost");
}

/// `PROSE-UI-680`: each entry is one line, set in by its level. Its page ends
/// at the right edge of the text, behind a row of dots.
#[test]
fn each_entry_is_set_in_and_dots_lead_to_its_page() {
    use crate::message::TabLeader;
    let mut state = fresh();
    let toc = insert_toc(&mut state, 6, TocNumbering::Plain);
    heading(&mut state, 1, "Alpha");
    heading(&mut state, 2, "Two\tparts\nhere");
    let built = settled(&mut state, toc);
    let lines = crate::logic::document::toc::lines(&built);
    assert_eq!(lines, "Alpha\t1\n\u{a0}\u{a0}\u{a0}\u{a0}Two parts here\t1");
    let shaped = state.shaped_layout();
    let run = shaped.blocks.get(&tree_id(toc)).expect("a drawn table");
    let marks = run.data().tab_leaders();
    assert_eq!(marks.len(), 2, "a row of dots for each entry");
    assert!(marks.iter().all(|mark| mark.leader == TabLeader::Dotted));
    let width = shaped.layout.first_part.sheet.content_width.get();
    let ends = |text: &str| {
        let end = ambre_core::char_len(text).as_axis::<crate::logic::layout::run::RunChar>();
        run.data().caret_box(end.as_end()).x0
    };
    for end in [ends("Alpha\t1"), ends(&lines)] {
        assert!((end - f64::from(width)).abs() < 1.5, "{end}, not {width}");
    }
}

/// `PROSE-UI-680`: a right-to-left heading takes no tab, which the page would
/// draw as a missing glyph.
#[test]
fn a_right_to_left_entry_keeps_a_space_before_its_page() {
    let mut state = fresh();
    let toc = insert_toc(&mut state, 6, TocNumbering::Plain);
    heading(&mut state, 1, "\u{5d0}\u{5d1}");
    let built = settled(&mut state, toc);
    assert_eq!(
        crate::logic::document::toc::lines(&built),
        "\u{5d0}\u{5d1} 1"
    );
}

#[test]
fn the_block_holds_its_two_settings_and_no_entry() {
    let mut state = fresh();
    let toc = insert_toc(&mut state, 3, TocNumbering::Numbered);
    heading(&mut state, 1, "A heading");
    let _ = settled(&mut state, toc);
    let tree = document::blocks(state.document());
    let attrs = document::attrs_read(&tree, &tree_id(toc)).expect("the settings");
    let mut keys: Vec<String> = attrs.map().keys().map(|key| key.to_string()).collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            document::AttrKey::MaxLevel.as_str(),
            document::AttrKey::Numbered.as_str()
        ]
    );
    assert!(document::children_of(&tree, Some(tree_id(toc))).is_empty());
    assert_eq!(state.text_of(&toc), None);
}

#[test]
fn a_heading_deeper_than_the_depth_is_left_out() {
    let mut state = fresh();
    let toc = insert_toc(&mut state, 2, TocNumbering::Plain);
    heading(&mut state, 1, "One");
    heading(&mut state, 3, "Three");
    heading(&mut state, 2, "Two");
    assert_eq!(texts(&settled(&mut state, toc)), ["One", "Two"]);
}

#[test]
fn a_heading_number_shows_only_while_numbered() {
    let mut state = fresh();
    let toc = insert_toc(&mut state, 6, TocNumbering::Plain);
    heading(&mut state, 1, "One");
    heading(&mut state, 2, "One point one");
    let plain = settled(&mut state, toc);
    assert!(
        plain
            .entries
            .iter()
            .all(|entry| entry.heading_number.is_none())
    );
    state.handle_command(ProseCommand::UpdateTocConfig {
        block_id: toc,
        max_level: Some(HeadingLevel::H6),
        numbered: Some(TocNumbering::Numbered),
    });
    let numbered = settled(&mut state, toc);
    let numbers: Vec<Option<Vec<u32>>> = numbered
        .entries
        .iter()
        .map(|entry| entry.heading_number.as_ref().map(|n| n.parts().to_vec()))
        .collect();
    assert_eq!(numbers, [Some(vec![1]), Some(vec![1, 1])]);
}

#[test]
fn two_converged_peers_list_the_same_entries() {
    let mut alice = fresh();
    let toc = insert_toc(&mut alice, 6, TocNumbering::Plain);
    heading(&mut alice, 1, "One");
    heading(&mut alice, 2, "Two");
    heading(&mut alice, 3, "Three");
    let seed = alice.export_snapshot();
    let mut bob = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document is built");
    bob.load_faces(&crate::logic::layout::fonts::shipped_faces());
    bob.import_snapshot(&seed).expect("the seed imports");
    let from_bob = bob
        .handle_command(ProseCommand::UpdateTocConfig {
            block_id: toc,
            max_level: Some(HeadingLevel::H2),
            numbered: Some(TocNumbering::Numbered),
        })
        .update
        .expect("a delta");
    alice.apply_remote(&from_bob);
    let (seen_by_alice, seen_by_bob) = (settled(&mut alice, toc), settled(&mut bob, toc));
    assert_eq!(seen_by_alice, seen_by_bob);
    assert_eq!(texts(&seen_by_alice), ["One", "Two"]);
}

#[test]
fn an_insert_lands_where_it_was_named_carrying_its_settings() {
    let mut state = fresh();
    let first = state.root_blocks()[0];
    let toc = insert_toc(&mut state, 3, TocNumbering::Numbered);
    assert_eq!(state.root_blocks().get(1), Some(&toc));
    assert_eq!(state.root_blocks().first(), Some(&first));
    let tree = document::blocks(state.document());
    assert_eq!(
        document::toc_settings(&tree, &tree_id(toc)),
        Some(settings(HeadingLevel::H3, TocNumbering::Numbered))
    );
}

#[test]
fn inserting_one_touches_no_heading() {
    let mut state = fresh();
    let kept = heading(&mut state, 2, "Kept as it was");
    let before = meta_of(&state, kept);
    let toc = insert_toc(&mut state, 6, TocNumbering::Numbered);
    let _ = settled(&mut state, toc);
    assert_eq!(meta_of(&state, kept), before);
    assert_eq!(state.text_of(&kept).as_deref(), Some("Kept as it was"));
}

#[test]
fn a_settings_change_lands_on_the_block() {
    let mut state = fresh();
    let toc = insert_toc(&mut state, 6, TocNumbering::Plain);
    state.handle_command(ProseCommand::UpdateTocConfig {
        block_id: toc,
        max_level: Some(HeadingLevel::H4),
        numbered: Some(TocNumbering::Numbered),
    });
    let tree = document::blocks(state.document());
    assert_eq!(
        document::toc_settings(&tree, &tree_id(toc)),
        Some(settings(HeadingLevel::H4, TocNumbering::Numbered))
    );
}

/// `PROSE-FEAT-501`: two presses in a row name one setting each, and keep both.
#[test]
fn a_command_that_names_one_setting_keeps_the_other() {
    let mut state = fresh();
    let toc = insert_toc(&mut state, 6, TocNumbering::Plain);
    for (max_level, numbered) in [
        (Some(HeadingLevel::H2), None),
        (None, Some(TocNumbering::Numbered)),
    ] {
        state.handle_command(ProseCommand::UpdateTocConfig {
            block_id: toc,
            max_level,
            numbered,
        });
    }
    let tree = document::blocks(state.document());
    assert_eq!(
        document::toc_settings(&tree, &tree_id(toc)),
        Some(settings(HeadingLevel::H2, TocNumbering::Numbered))
    );
}

#[test]
fn the_next_layout_lists_by_the_settings_just_written() {
    let mut state = fresh();
    let toc = insert_toc(&mut state, 6, TocNumbering::Plain);
    heading(&mut state, 1, "One");
    heading(&mut state, 2, "Two");
    let outcome = state.handle_command(ProseCommand::UpdateTocConfig {
        block_id: toc,
        max_level: Some(HeadingLevel::H1),
        numbered: Some(TocNumbering::Numbered),
    });
    let listed = outcome.display.into_iter().find_map(|event| match event {
        ProseEvent::TocUpdated { toc: built, .. } => Some(built),
        _ => None,
    });
    let listed = listed.expect("the command answers the entries");
    assert_eq!(texts(&listed), ["One"]);
    assert_eq!(
        (listed.max_level, listed.numbered),
        (HeadingLevel::H1, TocNumbering::Numbered)
    );
}

#[test]
fn changing_one_block_leaves_another_and_the_headings_alone() {
    let mut state = fresh();
    let kept = heading(&mut state, 1, "A heading");
    let first = insert_toc(&mut state, 6, TocNumbering::Plain);
    let second = append(&mut state, BlockInit::Paragraph, "");
    state.handle_command(ProseCommand::InsertToc {
        parent_id: None,
        after_id: Some(second),
        max_level: HeadingLevel::H2,
        numbered: TocNumbering::Numbered,
    });
    let other = *state.root_blocks().get(4).expect("the second block");
    let (heading_before, other_before) = (meta_of(&state, kept), meta_of(&state, other));
    state.handle_command(ProseCommand::UpdateTocConfig {
        block_id: first,
        max_level: Some(HeadingLevel::H3),
        numbered: Some(TocNumbering::Numbered),
    });
    assert_eq!(meta_of(&state, kept), heading_before);
    assert_eq!(meta_of(&state, other), other_before);
}

fn settings(max_level: HeadingLevel, numbered: TocNumbering) -> document::TocSettings {
    document::TocSettings {
        max_level,
        numbered,
    }
}

/// A command carries one of the six levels, so a depth outside them
/// reaches a block only from a client that wrote one. It reads as the
/// nearer end (`PROSE-FEAT-292`).
#[test]
fn a_stored_depth_outside_one_to_six_reads_as_the_nearer_end() {
    let mut state = fresh();
    let toc = insert_toc(&mut state, 3, TocNumbering::Plain);
    for (stored, read) in [(0, HeadingLevel::H1), (200, HeadingLevel::H6)] {
        let tree = document::blocks(state.document());
        let node = document::node_of(&tree, &tree_id(toc)).expect("a live block");
        document::attrs_at(&node)
            .expect("the attribute map")
            .insert(document::AttrKey::MaxLevel, LoroValue::I64(stored))
            .expect("the depth is stored");
        state.document().commit();
        let tree = document::blocks(state.document());
        assert_eq!(
            document::toc_settings(&tree, &tree_id(toc)),
            Some(settings(read, TocNumbering::Plain))
        );
    }
}

// -- the word count ----------------------------------------------------

/// Feed every display event of a command to the view.
fn show(view: &mut ProseUiState, events: &[ProseEvent]) {
    for event in events {
        view.apply_event(event);
    }
}

#[test]
fn the_counts_shown_are_those_of_the_text_once_settled() {
    let mut state = fresh();
    let mut view = ProseUiState::default();
    let block = state.root_blocks()[0];
    for (at, word) in ["one ", "two ", "three"].iter().enumerate() {
        let outcome = state.handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::from_usize(at * 4),
            text: (*word).to_owned(),
        });
        show(&mut view, &outcome.display);
        assert_eq!(view.tick(Instant::<PageLoad>::new(0.0)), None);
    }
    let command = view
        .tick(Instant::<PageLoad>::new(RECOUNT_DELAY.get()))
        .expect("the recount is due");
    let outcome = state.handle_command(command);
    show(&mut view, &outcome.display);
    let text = compute_word_count(state.document(), state.roots());
    assert_eq!(view.word_count.words, text.words);
    assert_eq!(view.word_count.words.get(), 3);
    assert_eq!(view.word_count.characters, text.characters);
    assert_eq!(
        view.word_count.characters_with_spaces,
        text.characters_with_spaces
    );
    assert_eq!(view.word_count.paragraphs, text.paragraphs);
}

/// An empty document lays out one blank page, so it counts one page,
/// before any layout and after one.
#[test]
fn an_empty_document_counts_one_page() {
    let mut state = fresh();
    assert_eq!(state.word_count().pages.get(), 1, "before any layout");
    assert_eq!(state.paginate(&[]).page_count.get(), 1, "the layout");
    assert_eq!(state.word_count().pages.get(), 1, "after the layout");
    let outcome = state.handle_command(ProseCommand::CountWords);
    let reported = outcome.display.iter().find_map(|event| match event {
        ProseEvent::WordCountUpdated { count } => Some(count.pages.get()),
        _ => None,
    });
    assert_eq!(reported, Some(1));
}

#[test]
fn the_page_count_is_the_one_of_the_layout_taken() {
    let mut state = fresh();
    append(&mut state, BlockInit::Paragraph, "one");
    append(&mut state, BlockInit::PageBreak, "");
    append(&mut state, BlockInit::Paragraph, "two");
    let pages = state.paginate(&[]).page_count;
    assert!(pages.get() >= 2);
    assert_eq!(state.word_count().pages, pages);
    let outcome = state.handle_command(ProseCommand::CountWords);
    let reported = outcome.display.iter().find_map(|event| match event {
        ProseEvent::WordCountUpdated { count } => Some(count.pages),
        _ => None,
    });
    assert_eq!(reported, Some(pages));
}

#[test]
fn a_recount_writes_nothing_and_keeps_the_page_count() {
    let mut state = fresh();
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "words".to_owned(),
    });
    let pages = state.paginate(&[]).page_count;
    // An edit that adds a page, and no layout taken since.
    append(&mut state, BlockInit::PageBreak, "");
    append(&mut state, BlockInit::Paragraph, "more");
    let before = state.document().oplog_vv();
    let outcome = state.handle_command(ProseCommand::CountWords);
    assert!(outcome.update.is_none());
    assert_eq!(state.document().oplog_vv(), before);
    assert_eq!(state.word_count().pages, pages);
}

#[test]
fn a_new_layout_leaves_the_four_counts_alone() {
    let mut state = fresh();
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "two words".to_owned(),
    });
    state.handle_command(ProseCommand::CountWords);
    let counted = state.word_count();
    append(&mut state, BlockInit::Paragraph, "and three more");
    let _ = state.paginate(&[]);
    let after = state.word_count();
    assert_eq!(
        (after.words, after.characters, after.paragraphs),
        (counted.words, counted.characters, counted.paragraphs)
    );
    assert_eq!(after.characters_with_spaces, counted.characters_with_spaces);
}

#[test]
fn the_document_holds_none_of_the_five_figures() {
    let mut state = fresh();
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "Some words to count.".to_owned(),
    });
    let before = state.document().get_deep_value();
    let _ = state.paginate(&[]);
    state.handle_command(ProseCommand::CountWords);
    assert_eq!(state.document().get_deep_value(), before);
}

/// `PROSE-FEAT-447`: a pause settles the tables of contents. The document is
/// opened again, a heading moves to the next page, then it is deleted. Each
/// reaches the entries, and the layout with the new pages is handed over.
#[test]
fn a_pause_lists_the_headings_as_they_stand() {
    let mut state = fresh();
    insert_toc(&mut state, 3, TocNumbering::Plain);
    let title = heading(&mut state, 1, "Title");
    let entries = |out: &crate::logic::outcome::ProseOutcome| {
        out.display.iter().find_map(|event| match event {
            ProseEvent::TocUpdated { toc, .. } => Some(
                toc.entries
                    .iter()
                    .map(|entry| (entry.text.clone(), entry.page.map(ambre_core::Rank::get)))
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
    };
    let mut opened = fresh();
    opened
        .import_snapshot(&state.export_snapshot())
        .expect("the document opens");
    let _ = opened.layout_event();
    let out = opened.handle_view_command(ProseCommand::CountWords);
    assert_eq!(entries(&out), Some(vec![("Title".to_owned(), Some(1))]));
    assert!(
        opened.layout_event().is_some(),
        "the table prints its pages, so the view gets the layout"
    );
    assert!(
        opened.layout_event().is_none(),
        "a layout is handed over once"
    );
    opened.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(opened.root_blocks()[0]),
        init: BlockInit::PageBreak,
        style_id: None,
    });
    let _ = opened.layout_event();
    let out = opened.handle_view_command(ProseCommand::CountWords);
    assert_eq!(entries(&out), Some(vec![("Title".to_owned(), Some(2))]));
    opened.handle_command(ProseCommand::DeleteBlock { block_id: title });
    let out = opened.handle_view_command(ProseCommand::CountWords);
    assert_eq!(entries(&out), Some(Vec::new()));
}

/// `PROSE-FEAT-447`: a document with no table of contents lays nothing out
/// at a pause.
#[test]
fn a_pause_with_no_table_of_contents_settles_nothing() {
    let mut state = fresh();
    heading(&mut state, 1, "Title");
    let _ = state.layout_event();
    let shaped = state.shaped_count();
    let out = state.handle_view_command(ProseCommand::CountWords);
    assert_eq!(state.shaped_count(), shaped);
    assert!(
        !out.display
            .iter()
            .any(|event| matches!(event, ProseEvent::TocUpdated { .. }))
    );
}

fn at(block: BlockId, offset: u32) -> (BlockId, Pos<DocChar>) {
    (block, Pos::<DocChar>::new(offset))
}

fn figures(count: crate::message::SelectionCount) -> (u32, u32) {
    (count.words.get(), count.characters.get())
}

/// `PROSE-FEAT-508`: the count holds the text between the two ends, in
/// either order, and the break between two paragraphs.
#[test]
fn a_selection_of_text_counts_what_stands_between_its_ends() {
    let mut state = fresh();
    let first = append(&mut state, BlockInit::Paragraph, "hello big world");
    let last = append(&mut state, BlockInit::Paragraph, "and more");
    let count = |a, b| figures(state.count_text(a, b));
    assert_eq!(count(at(first, 6), at(first, 15)), (2, 9), "big world");
    let across = (2, 9);
    assert_eq!(count(at(first, 10), at(last, 3)), across, "world, and");
    assert_eq!(count(at(last, 3), at(first, 10)), across, "drawn upward");
    assert_eq!(count(at(first, 4), at(first, 4)), (0, 0), "a caret");
}

/// `PROSE-FEAT-510`: a selection that holds the whole document counts what
/// the document counts, table included, however long the text is.
#[test]
fn a_selection_of_the_whole_document_counts_the_document() {
    use crate::logic::tables::tests::{cell_at, document_with_table, type_in};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    let cell = cell_at(&state, table, 1, 0);
    type_in(&mut state, cell, "in a cell");
    for line in 0..400 {
        append(
            &mut state,
            BlockInit::Paragraph,
            &format!("line {line}, more"),
        );
    }
    let first = state.root_blocks()[0];
    let last = *state.root_blocks().last().expect("a last line");
    let whole = compute_word_count(state.document(), state.roots());
    assert_eq!(whole.words.get(), 3 + 400 * 3);
    assert_eq!(
        state.count_text(at(first, 0), at(last, 14)),
        crate::message::SelectionCount::from(whole)
    );
}

/// `PROSE-FEAT-509`: a selection of cells counts the text of its rectangle.
/// A merged region counts once, and the cells around count nothing.
#[test]
fn a_selection_of_cells_counts_the_rectangle_and_no_other_cell() {
    use crate::logic::outcome::block_id;
    use crate::logic::tables::tests::{cell_at, document_with_table, pos, type_in};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 3);
    for (row, col, text) in [
        (0, 0, "one two"),
        (0, 1, "three"),
        (0, 2, "out"),
        (1, 0, "four"),
    ] {
        let cell = cell_at(&state, table, row, col);
        type_in(&mut state, cell, text);
    }
    let id = block_id(table);
    // One break between two cells that hold text, as between two paragraphs.
    let left = state.count_cells(id, pos((0, 0)), pos((1, 0)));
    assert_eq!(figures(left), (3, 12), "a column, and not the cell beside");
    state.handle_command(ProseCommand::MergeTableCells {
        table_id: id,
        start: pos((0, 0)),
        end: pos((0, 1)),
        mode: crate::message::MergeMode::All,
    });
    let grown = state.count_cells(id, pos((0, 1)), pos((1, 1)));
    assert_eq!(figures(grown), (4, 18), "the merged region, whole and once");
    let outside = state.count_cells(id, pos((0, 0)), pos((9, 9)));
    assert_eq!(figures(outside), (0, 0));
}

/// `PROSE-FEAT-018`, `PROSE-FEAT-125`: counting a selection writes nothing.
#[test]
fn counting_a_selection_writes_nothing() {
    let mut state = fresh();
    let block = append(&mut state, BlockInit::Paragraph, "hello");
    let before = state.document().oplog_vv();
    let _ = state.count_text(at(block, 0), at(block, 5));
    assert_eq!(state.document().oplog_vv(), before);
}
