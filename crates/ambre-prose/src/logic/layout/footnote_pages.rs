//! Where the footnotes land on the page
//! (`features/ambre-spec-prose-pagination.md section 2`).
//!
//! Driven through the engine: a note is written by its command, and the
//! layout read back is the one the view is handed.

use crate::logic::ProseState;
use crate::logic::document::note;
use crate::logic::layout::measure::BlockLine;
use crate::logic::layout::pass::PageLayout;
use crate::logic::layout::reflow::shipped_paginator;
use crate::logic::outcome::tree_id;
use crate::message::DocChar;
use crate::message::{BlockId, BlockInit, ProseCommand};
use ambre_core::id::{Footnote, Id};
use ambre_core::index::Pos;
use ambre_core::{Doc, Px};
use loro::TreeID;

/// A paragraph long enough to cross a page.
fn long_text() -> String {
    "The quick brown fox jumps over the lazy dog. ".repeat(160)
}

/// A document of `texts`, one paragraph each, measured on the shipped faces.
fn document(texts: &[String]) -> (ProseState, Vec<BlockId>) {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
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
            text: text.clone(),
        });
    }
    (state, ids)
}

fn add(state: &mut ProseState, block: BlockId, pos: Pos<DocChar>, text: &str) -> Id<Footnote> {
    let before: Vec<Id<Footnote>> = note::ordinals(state.document(), state.roots())
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    state.handle_command(ProseCommand::InsertFootnote {
        block_id: block,
        pos,
        note_text: text.to_owned(),
    });
    note::all(state.document(), state.roots())
        .into_iter()
        .find(|id| !before.contains(id))
        .expect("a new note")
}

/// The page a line of a block was placed on.
fn page_of_line(layout: &PageLayout, block: &TreeID, line: Pos<BlockLine>) -> Option<u32> {
    let entry = layout
        .blocks
        .iter()
        .find(|entry| entry.block_id == *block)?;
    let carried = entry
        .split_points
        .iter()
        .filter(|point| **point <= line)
        .count();
    Some(entry.page_start.get() + u32::try_from(carried).ok()?)
}

/// Every note the layout placed, by identity: its ordinal and its page.
fn placed(layout: &PageLayout) -> Vec<(Id<Footnote>, u32, u32)> {
    let mut out: Vec<(Id<Footnote>, u32, u32)> = layout
        .page_count
        .span()
        .into_iter()
        .flat_map(|page| layout.footnotes_on_page(page))
        .map(|note| (note.footnote_id, note.ordinal.get(), note.page.get()))
        .collect();
    out.sort_by_key(|(_, ordinal, _)| *ordinal);
    out
}

/// No page's body text runs into the notes at its foot.
fn nothing_runs_into_the_notes(layout: &PageLayout) {
    let body = layout.first_part.body_height();
    for page in layout.page_count.span() {
        let foot: Px<Doc> = layout
            .footnotes_on_page(page)
            .iter()
            .map(|note| note.height)
            .sum();
        if foot <= Px::<Doc>::ZERO {
            continue;
        }
        let foot = foot + crate::logic::layout::place::NOTE_SEPARATOR;
        for entry in layout.blocks_on_page(page) {
            let bottom = if entry.page_start == page {
                entry.y_in_page + entry.height
            } else {
                let index = page.len_from(entry.page_start).to_usize() - 1;
                entry
                    .continuation_heights
                    .get(index)
                    .copied()
                    .unwrap_or(Px::<Doc>::new(0.0))
            };
            assert!(
                bottom <= body - foot + Px::<Doc>::new(0.01),
                "page {page:?}: text reaches {bottom:?}, the notes start at {:?}",
                body - foot
            );
        }
    }
}

#[test]
fn every_note_is_numbered_from_its_call_before_any_block_is_placed() {
    let (mut state, ids) = document(&["first".to_owned(), "second".to_owned()]);
    let later = add(&mut state, ids[1], Pos::<DocChar>::new(6), "later");
    let earlier = add(&mut state, ids[0], Pos::<DocChar>::new(5), "earlier");
    let layout = shipped_paginator()
        .full(state.document(), state.roots())
        .clone();
    let ordinals: Vec<(Id<Footnote>, u32)> =
        placed(&layout).iter().map(|(id, n, _)| (*id, *n)).collect();
    assert_eq!(ordinals, vec![(earlier, 1), (later, 2)]);
    let counted: Vec<(Id<Footnote>, u32)> = note::ordinals(state.document(), state.roots())
        .into_iter()
        .map(|(id, n)| (id, n.get()))
        .collect();
    assert_eq!(ordinals, counted);
}

#[test]
fn a_note_moved_to_another_page_keeps_its_ordinal() {
    let (mut state, ids) = document(&["intro".to_owned(), "body".to_owned()]);
    let first = add(&mut state, ids[0], Pos::<DocChar>::new(5), "one");
    let second = add(&mut state, ids[1], Pos::<DocChar>::new(4), "two");
    let before = placed(
        &shipped_paginator()
            .full(state.document(), state.roots())
            .clone(),
    );
    assert_eq!(before, vec![(first, 1, 0), (second, 2, 0)]);
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(ids[0]),
        init: BlockInit::PageBreak,
        style_id: None,
    });
    let after = placed(
        &shipped_paginator()
            .full(state.document(), state.roots())
            .clone(),
    );
    assert_eq!(after, vec![(first, 1, 0), (second, 2, 1)]);
}

#[test]
fn a_note_sits_on_the_page_of_the_line_that_calls_it() {
    let text = long_text();
    let end = u32::try_from(text.chars().count()).expect("a short text");
    let (mut state, ids) = document(&[text]);
    let early = add(&mut state, ids[0], Pos::<DocChar>::new(3), "early");
    let late = add(&mut state, ids[0], Pos::<DocChar>::new(end), "late");
    let block = tree_id(ids[0]);
    let check = |state: &mut ProseState| {
        let layout = state.paginate(&[block]).clone();
        let entry = layout
            .blocks
            .iter()
            .find(|e| e.block_id == block)
            .expect("placed");
        assert!(entry.is_split(), "the paragraph crosses a page");
        for (id, _, page) in placed(&layout) {
            let call = entry
                .notes
                .iter()
                .find(|n| n.footnote_id == id)
                .expect("the call's block carries the note");
            assert_eq!(Some(page), Some(call.page.get()));
        }
        let pages: Vec<u32> = placed(&layout).iter().map(|(_, _, page)| *page).collect();
        let last_line = entry
            .split_points
            .last()
            .copied()
            .unwrap_or(Pos::<BlockLine>::ZERO);
        assert_eq!(
            pages[0],
            page_of_line(&layout, &block, Pos::<BlockLine>::ZERO).expect("line 0")
        );
        assert_eq!(
            pages[1],
            page_of_line(&layout, &block, last_line).expect("a line")
        );
        assert!(pages[1] > pages[0]);
        nothing_runs_into_the_notes(&layout);
    };
    check(&mut state);
    assert_eq!(placed(state.paginate(&[]))[0].0, early);
    assert_eq!(placed(state.paginate(&[]))[1].0, late);
    // The calling paragraph moves down a page, and its notes follow it.
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(ids[0]),
        init: BlockInit::PageBreak,
        style_id: None,
    });
    let pause = state.root_blocks()[1];
    state.handle_command(ProseCommand::MoveBlock {
        block_id: ids[0],
        new_parent: None,
        after_id: Some(pause),
    });
    let moved = state.paginate(&[]).clone();
    let start = moved
        .blocks
        .iter()
        .find(|e| e.block_id == block)
        .map(|e| e.page_start);
    assert_eq!(
        start,
        Some(Pos::<crate::message::Page>::new(1)),
        "the paragraph now starts on the second page"
    );
    check(&mut state);
}

#[test]
fn a_call_added_or_removed_lays_out_what_a_full_recomputation_would() {
    let (mut state, ids) = document(&["alpha".to_owned(), "beta".to_owned(), "gamma".to_owned()]);
    let _ = add(&mut state, ids[2], Pos::<DocChar>::new(5), "last");
    let _ = state.paginate(&[]);
    let first = add(&mut state, ids[0], Pos::<DocChar>::new(5), "first");
    let reflowed = state.paginate(&[tree_id(ids[0])]).clone();
    let full = shipped_paginator()
        .full(state.document(), state.roots())
        .clone();
    assert_eq!(placed(&reflowed), placed(&full));
    assert_eq!(reflowed.blocks, full.blocks);
    state.handle_command(ProseCommand::DeleteFootnote { footnote_id: first });
    let reflowed = state.paginate(&[tree_id(ids[0])]).clone();
    let full = shipped_paginator()
        .full(state.document(), state.roots())
        .clone();
    assert_eq!(placed(&reflowed), placed(&full));
    assert_eq!(placed(&reflowed)[0].1, 1, "the last note is note one again");
}

#[test]
fn text_typed_anywhere_lays_out_what_a_full_recomputation_would() {
    let (mut state, ids) = document(&[long_text(), "beta".to_owned(), long_text()]);
    let call = add(&mut state, ids[1], Pos::<DocChar>::new(2), "a note");
    let _ = state.paginate(&[]);
    let body = note::block(state.document(), state.roots(), &call).expect("a note block");
    let typed_in = [
        ids[0],
        ids[1],
        crate::logic::outcome::block_id(body),
        ids[2],
    ];
    for block in typed_in {
        state.handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: "Typed at the head, long enough to push a line further on. ".repeat(3),
        });
        let reflowed = state.paginate(&[]).clone();
        let full = shipped_paginator()
            .full(state.document(), state.roots())
            .clone();
        assert_eq!(placed(&reflowed), placed(&full), "{block:?}");
        assert_eq!(reflowed.blocks, full.blocks, "{block:?}");
    }
}

/// `PROSE-166`: a note is laid out in the format of its own paragraph, as
/// Word lays out a note. It keeps the line spacing of that paragraph. The
/// number opens its first line, with no hang under it.
#[test]
fn a_note_takes_the_format_of_its_paragraph_and_hangs_nothing_under_its_number() {
    let (mut state, ids) = document(&["body".to_owned()]);
    let id = add(&mut state, ids[0], Pos::<DocChar>::new(4), "a note");
    let height = |state: &ProseState| {
        placed_notes(
            &shipped_paginator()
                .full(state.document(), state.roots())
                .clone(),
        )
        .into_iter()
        .find(|(note, _)| *note == id)
        .map(|(_, height)| height)
        .expect("the note is placed")
    };
    let block = note::block(state.document(), state.roots(), &id).expect("the note's block");
    let spaced = |state: &ProseState, multiple: f32| {
        let node = crate::logic::document::node_of(
            &crate::logic::document::blocks(state.document()),
            &block,
        )
        .expect("the note's node");
        crate::logic::document::write_paragraph_style(
            &node,
            &crate::message::ParagraphStyle {
                line_height: Some(crate::message::LineHeight::Multiple(
                    crate::message::LineSpacingMultiple::new(multiple).expect("a multiple"),
                )),
                ..crate::message::ParagraphStyle::default()
            },
        )
        .expect("the style writes");
        state.document().commit();
    };
    spaced(&state, 1.0);
    let single = height(&state);
    spaced(&state, 2.0);
    let double = height(&state);
    assert!(
        (double.get() - 2.0 * single.get()).abs() < 1.0,
        "a note spaced double stands {double:?}, once {single:?}"
    );
    let mut paginator = shipped_paginator();
    let _ = paginator.full(state.document(), state.roots());
    let text = paginator
        .note_text(&block)
        .expect("the note's text is shaped");
    assert_eq!(
        text.data().indent(),
        Px::<Doc>::ZERO,
        "no line hangs under the number"
    );
}

/// Each placed note and its height.
fn placed_notes(layout: &PageLayout) -> Vec<(Id<Footnote>, Px<Doc>)> {
    layout
        .page_count
        .span()
        .into_iter()
        .flat_map(|page| layout.footnotes_on_page(page))
        .map(|note| (note.footnote_id, note.height))
        .collect()
}

/// `PROSE-167`: the notes of a page stand below one line of the document's
/// text set single. That line is the paragraph that holds Word's separator.
/// A note stands with the room its paragraph leaves below it.
#[test]
fn the_notes_stand_below_a_line_of_text_set_single() {
    let (mut state, ids) = document(&["body".to_owned(), "x".to_owned()]);
    let id = add(&mut state, ids[0], Pos::<DocChar>::new(4), "a note");
    let single = crate::message::ParagraphStyle {
        line_height: Some(crate::message::LineHeight::Multiple(
            crate::message::LineSpacingMultiple::new(1.0).expect("a multiple"),
        )),
        space_before: Some(ambre_core::PrintLength::ZERO),
        space_after: Some(ambre_core::PrintLength::ZERO),
        ..crate::message::ParagraphStyle::default()
    };
    let tree = crate::logic::document::blocks(state.document());
    let line_block = tree_id(ids[1]);
    crate::logic::document::write_paragraph_style(
        &crate::logic::document::node_of(&tree, &line_block).expect("the line's node"),
        &single,
    )
    .expect("the style writes");
    let note_block = note::block(state.document(), state.roots(), &id).expect("the note's block");
    crate::logic::document::write_paragraph_style(
        &crate::logic::document::node_of(&tree, &note_block).expect("the note's node"),
        &crate::message::ParagraphStyle {
            space_after: Some(ambre_core::PrintLength::new(6.0)),
            ..single
        },
    )
    .expect("the style writes");
    state.document().commit();
    let layout = shipped_paginator()
        .full(state.document(), state.roots())
        .clone();
    let line = layout
        .blocks
        .iter()
        .find(|entry| entry.block_id == line_block)
        .expect("the line is placed")
        .height;
    let note = placed_notes(&layout)
        .into_iter()
        .find(|(placed, _)| *placed == id)
        .map(|(_, height)| height)
        .expect("the note is placed");
    let foot = layout
        .blocks
        .iter()
        .map(|entry| entry.foot_height)
        .fold(Px::<Doc>::ZERO, Px::max);
    assert!(
        (note.get() - line.get() - 8.0).abs() < 0.5,
        "the note stands {note:?}: a line of {line:?} and 6 pt below it"
    );
    assert!(
        (foot.get() - note.get() - line.get()).abs() < 0.5,
        "the foot stands {foot:?}: the note {note:?} below a line of {line:?}"
    );
}

/// `PROSE-015`: a call that moves into another paragraph takes its note
/// along, though no number changes. Two paragraphs are joined, then an undo
/// parts them.
#[test]
fn a_call_that_joins_another_paragraph_keeps_its_note() {
    let (mut state, ids) = document(&["alpha".to_owned(), "beta".to_owned()]);
    add(&mut state, ids[1], Pos::<DocChar>::new(4), "a note");
    let _ = state.paginate(&[]);
    let steps = [
        ProseCommand::DeleteRange {
            anchor: (ids[0], Pos::<DocChar>::new(3)),
            focus: (ids[1], Pos::<DocChar>::new(2)),
        },
        ProseCommand::Undo,
    ];
    for command in steps {
        state.handle_command(command);
        let reflowed = state.paginate(&[]).clone();
        let full = shipped_paginator()
            .full(state.document(), state.roots())
            .clone();
        assert_eq!(placed(&reflowed).len(), 1, "the note stays on the page");
        assert_eq!(reflowed.blocks, full.blocks);
    }
}
