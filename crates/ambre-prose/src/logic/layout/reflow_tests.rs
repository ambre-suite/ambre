use crate::message::BlockType;

use super::*;

/// A document of `count` paragraphs, each one short line.
fn document_of(count: usize) -> (LoroDoc, Vec<TreeID>) {
    let document = LoroDoc::new();
    let mut ids = Vec::new();
    for index in 0..count {
        let Some(id) = crate::logic::document::create_block(&document, None, BlockType::Paragraph)
        else {
            break;
        };
        let body = crate::logic::document::get_block_text(&document, &id);
        let _ = body.insert(0, &format!("paragraph number {index}"));
        ids.push(id);
    }
    (document, ids)
}

fn grow(document: &LoroDoc, id: &TreeID, times: usize) {
    let body = crate::logic::document::get_block_text(document, id);
    for _ in 0..times {
        let at = body.len_unicode();
        let _ = body.insert(at, " and a good deal more text than it carried before");
    }
}

fn full_layout(document: &LoroDoc) -> PageLayout {
    let mut fresh = super::shipped_paginator();
    let roots = crate::logic::Roots::watch(document);
    fresh.full(document, &roots).clone()
}

#[test]
fn a_reflow_of_an_untouched_document_moves_nothing() {
    let (document, _) = document_of(8);
    let mut paginator = super::shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let before = paginator.full(&document, &roots).clone();
    let after = paginator.reflow(&document, &roots, &[]);
    assert_eq!(after.blocks, before.blocks);
    // Nothing moved, so there is no page to repaint (`PROSE-067`).
    assert_eq!(after.first_dirty_page, None);
}

#[test]
fn a_reflow_produces_what_a_full_recomputation_would_have() {
    let (document, ids) = document_of(40);
    let mut paginator = super::shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let _ = paginator.full(&document, &roots);
    let Some(edited) = ids.get(12) else {
        return;
    };
    grow(&document, edited, 30);
    let reflowed = paginator
        .reflow(&document, &roots, std::slice::from_ref(edited))
        .clone();
    let full = full_layout(&document);
    // `PROSE-080`: the incremental path and the full one agree, entry for
    // entry and page for page.
    assert_eq!(reflowed.blocks, full.blocks);
    assert_eq!(reflowed.page_count, full.page_count);
}

#[test]
fn a_reflow_does_not_shape_a_block_it_was_not_told_about() {
    let (document, ids) = document_of(20);
    let mut paginator = super::shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let _ = paginator.full(&document, &roots);
    let after_full = paginator.shaped();
    let Some(edited) = ids.get(5) else {
        return;
    };
    grow(&document, edited, 2);
    let _ = paginator.reflow(&document, &roots, std::slice::from_ref(edited));
    // `PROSE-083`: one block was named, so one run was shaped.
    assert_eq!(paginator.shaped(), after_full.incremented());
}

#[test]
fn a_document_default_change_forces_a_full_recomputation() {
    let (document, ids) = document_of(10);
    let mut paginator = super::shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let _ = paginator.full(&document, &roots);
    let after_full = paginator.shaped();
    let meta = crate::logic::document::meta(&document);
    let Some(defaults) =
        crate::logic::document::map_at(&meta, crate::logic::document::MetaKey::Defaults)
    else {
        return;
    };
    let _ = crate::logic::document::Fields::new(defaults)
        .insert(crate::logic::document::DefaultsKey::FontSizePt, 24.0);
    // Roots learns of a root at a commit, as the Logic thread commits
    // each write (`PROSE-142`).
    document.commit();
    let _ = paginator.reflow(&document, &roots, &[]);
    // `PROSE-082`: the inherited size moved, so every block is re-styled
    // and shaped again, even though no block was named dirty.
    assert_eq!(
        paginator.shaped(),
        after_full.plus(Count::<ShapedRuns>::of(ids.len()))
    );
}

#[test]
fn a_page_box_change_forces_a_full_recomputation() {
    let (document, ids) = document_of(10);
    let mut paginator = super::shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let _ = paginator.full(&document, &roots);
    let after_full = paginator.shaped();
    let meta = crate::logic::document::meta(&document);
    let Some(page) = crate::logic::document::map_at(&meta, crate::logic::document::MetaKey::Page)
    else {
        return;
    };
    let _ = crate::logic::document::Fields::new(page)
        .insert(crate::logic::document::PageKey::WidthMm, 100.0);
    // Roots learns of a root at a commit, as the Logic thread commits
    // each write (`PROSE-142`).
    document.commit();
    let _ = paginator.reflow(&document, &roots, &[]);
    // `PROSE-082`: the width moved, so every block is shaped again.
    assert_eq!(
        paginator.shaped(),
        after_full.plus(Count::<ShapedRuns>::of(ids.len()))
    );
}

#[test]
fn the_layout_names_the_first_page_it_changed() {
    let (document, ids) = document_of(60);
    let mut paginator = super::shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let before = paginator.full(&document, &roots).clone();
    assert!(before.page_count.get() > 1);
    let Some(edited) = ids.last() else {
        return;
    };
    grow(&document, edited, 40);
    let after = paginator.reflow(&document, &roots, std::slice::from_ref(edited));
    let Some(dirty) = after.first_dirty_page else {
        panic!("a layout that replaced another names a page");
    };
    // `PROSE-067`: the edit is at the end, so the early pages are clean.
    assert!(dirty > Pos::<Page>::ZERO);
}

#[test]
fn a_block_inserted_in_the_middle_reflows_the_whole_tail() {
    let (document, ids) = document_of(12);
    let mut paginator = super::shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let _ = paginator.full(&document, &roots);
    let Some(anchor) = ids.get(4) else {
        return;
    };
    let Some(added) =
        crate::logic::document::create_block(&document, Some(*anchor), BlockType::Paragraph)
    else {
        return;
    };
    let body = crate::logic::document::get_block_text(&document, &added);
    let _ = body.insert(0, "a paragraph that was not there before");
    let reflowed = paginator.reflow(&document, &roots, &[added]).clone();
    assert_eq!(reflowed.blocks, full_layout(&document).blocks);
}

/// A document opening on a table of contents, then `headings` headings,
/// each followed by a paragraph long enough to fill part of a page.
fn outline(headings: usize) -> (LoroDoc, Vec<TreeID>) {
    let document = LoroDoc::new();
    let mut ids = Vec::new();
    let Some(toc) = crate::logic::document::create_block(&document, None, BlockType::Toc) else {
        return (document, ids);
    };
    let mut last = toc;
    for index in 0..headings {
        let Some(heading) =
            crate::logic::document::create_block(&document, None, BlockType::Heading)
        else {
            break;
        };
        let tree = crate::logic::document::blocks(&document);
        let _ = tree.mov_after(heading, last);
        let attrs = crate::logic::document::node_of(&tree, &heading)
            .and_then(|node| crate::logic::document::attrs_at(&node));
        if let Some(attrs) = attrs {
            let _ = attrs.insert(crate::logic::document::AttrKey::Level, 1_i64);
        }
        let body = crate::logic::document::get_block_text(&document, &heading);
        let _ = body.insert(0, &format!("Heading {index}"));
        let Some(paragraph) =
            crate::logic::document::create_block(&document, None, BlockType::Paragraph)
        else {
            break;
        };
        let _ = crate::logic::document::blocks(&document).mov_after(paragraph, heading);
        grow(&document, &paragraph, 12);
        ids.push(heading);
        last = paragraph;
    }
    (document, ids)
}

#[test]
fn settling_stops_once_the_pages_hold_and_never_runs_past_its_bound() {
    let (document, headings) = outline(40);
    let mut paginator = super::shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let _ = paginator.full(&document, &roots);
    let passes = paginator.settle_toc(&document, &roots);
    // `PROSE-019`: at least one pass, since the first layout measured the
    // entries on no page at all, and never more than the bound.
    assert!(
        passes > Count::<Passes>::ZERO && passes <= TOC_SETTLE_PASSES,
        "{passes}"
    );
    let tree = crate::logic::document::blocks(&document);
    let pages = crate::logic::document::toc::heading_pages(&tree, &paginator.layout().blocks);
    assert_eq!(&pages, paginator.toc_pages());
    assert_eq!(pages.len(), headings.len());
    // Settled, a second call finds nothing to move.
    assert_eq!(
        paginator.settle_toc(&document, &roots),
        Count::<Passes>::ZERO
    );
}

#[test]
fn a_reflow_does_not_settle_the_table_of_contents() {
    let (document, headings) = outline(20);
    let mut paginator = super::shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let _ = paginator.full(&document, &roots);
    let _ = paginator.settle_toc(&document, &roots);
    let settled = paginator.toc_pages().clone();
    let Some(first) = headings.first() else {
        return;
    };
    // A page break ahead of the first heading moves every heading a page
    // down.
    let Some(page_break) =
        crate::logic::document::create_block(&document, None, BlockType::PageBreak)
    else {
        return;
    };
    let _ = crate::logic::document::blocks(&document).mov_before(page_break, *first);
    let _ = paginator.reflow(&document, &roots, &[page_break]);
    // `PROSE-084`: the keystroke path laid the document out and left the
    // entries on the pages they had.
    assert_eq!(paginator.toc_pages(), &settled);
    let tree = crate::logic::document::blocks(&document);
    let moved = crate::logic::document::toc::heading_pages(&tree, &paginator.layout().blocks);
    assert_ne!(&moved, paginator.toc_pages());
}

/// `PROSE-080`: the paragraphs of a document have one height, so the cursor
/// is where it was after each of them. A reflow lays every block that moved
/// out in its new place, and draws none twice.
#[test]
fn a_moved_block_is_laid_out_once_in_its_new_place() {
    let (document, ids) = document_of(6);
    let mut paginator = super::shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let _ = paginator.full(&document, &roots);
    let tree = crate::logic::document::blocks(&document);
    tree.mov_after(ids[1], ids[4]).expect("the block moves");
    let moved = paginator.reflow(&document, &roots, &ids[1..2]).clone();
    assert_eq!(moved.blocks, full_layout(&document).blocks);
}

/// `PROSE-080`: one change grows a block and shrinks the next by as much, so
/// the cursor is back where it was. A block the change grew further down is
/// still laid out again.
#[test]
fn a_block_changed_past_the_place_the_cursor_rejoins_is_laid_out_too() {
    let (document, ids) = document_of(12);
    grow(&document, &ids[3], 6);
    let mut paginator = super::shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let _ = paginator.full(&document, &roots);
    let short = crate::logic::document::get_block_text(&document, &ids[3]);
    let long = crate::logic::document::get_block_text(&document, &ids[2]);
    let (less, more) = (long.to_string(), short.to_string());
    short
        .update(&less, loro::UpdateOptions::default())
        .expect("it shrinks");
    long.update(&more, loro::UpdateOptions::default())
        .expect("it grows");
    grow(&document, &ids[8], 6);
    let dirty = [ids[2], ids[3], ids[8]];
    let laid = paginator.reflow(&document, &roots, &dirty).clone();
    assert_eq!(laid.blocks, full_layout(&document).blocks);
}

/// `PROSE-080`, `PROSE-074`: a heading that ends a page follows the block
/// after it to the next page, when that block alone changes.
#[test]
fn a_heading_follows_the_block_that_grows_after_it() {
    for count in 20..60 {
        let (document, _) = document_of(count);
        let add = |kind| crate::logic::document::create_block(&document, None, kind);
        let heading = add(BlockType::Heading).expect("a heading");
        crate::logic::document::get_block_text(&document, &heading)
            .insert(0, "A heading")
            .expect("its text");
        let last = add(BlockType::Paragraph).expect("a paragraph");
        crate::logic::document::get_block_text(&document, &last)
            .insert(0, "short")
            .expect("its text");
        let mut paginator = super::shipped_paginator();
        let roots = crate::logic::Roots::watch(&document);
        let _ = paginator.full(&document, &roots);
        grow(&document, &last, 8);
        let laid = paginator.reflow(&document, &roots, &[last]).clone();
        assert_eq!(laid.blocks, full_layout(&document).blocks, "{count} blocks");
    }
}
