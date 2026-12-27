//! The runs held near the pages the view shows (`PROSE-136`, `PROSE-137`,
//! `PROSE-138`).

use super::{HELD_MARGIN, Paginator, shipped_paginator};
use crate::logic::layout::measure::ShapedRuns;
use crate::logic::layout::run::{RunChar, ShapedRun};
use crate::message::{BlockType, Page};
use ambre_core::Count;
use ambre_core::index::{Pos, Span};
use ambre_draw::BoundingBox;
use loro::{LoroDoc, TreeID};

/// A document of `count` paragraphs of forty words, a few to a page.
fn novel(count: usize) -> (LoroDoc, Vec<TreeID>) {
    let document = LoroDoc::new();
    let text = vec!["word"; 40].join(" ");
    let mut ids = Vec::new();
    for _ in 0..count {
        let Some(id) = crate::logic::document::create_block(&document, None, BlockType::Paragraph)
        else {
            break;
        };
        let _ = crate::logic::document::get_block_text(&document, &id).insert(0, &text);
        ids.push(id);
    }
    (document, ids)
}

/// Three pages from `first`.
fn three_from(first: usize) -> Span<Page> {
    let first = Pos::<Page>::from_usize(first);
    first.through(first + ambre_core::index::Len::<Page>::new(2))
}

/// The pages at the start, in the middle and at the end of `paginator`.
fn start_middle_end(paginator: &Paginator) -> [Span<Page>; 3] {
    let pages = paginator.layout().page_count.to_usize();
    [three_from(0), three_from(pages / 2), three_from(pages - 3)]
}

/// What a run draws and where its caret goes, offset by offset.
fn picture(run: &ShapedRun) -> (String, Vec<BoundingBox>) {
    let data = run.data();
    let carets = (0..=data.len().to_usize())
        .map(|offset| data.caret_box(Pos::<RunChar>::from_usize(offset)))
        .collect();
    (data.text().to_owned(), carets)
}

/// `PROSE-136`: wherever the view stands, only a block near the pages it
/// shows holds a run. Each block it shows holds one.
#[test]
fn a_long_document_holds_the_runs_of_the_pages_shown_alone() {
    let (document, _) = novel(480);
    let mut paginator = shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let _ = paginator.full(&document, &roots);
    let pages = paginator.layout().page_count.to_usize();
    assert!(pages > 30, "{pages} pages");
    for shown in start_middle_end(&paginator) {
        let _ = paginator.hold((&document, &roots), shown);
        let shown = paginator.clamp(shown);
        let (first, last) = (shown.start, shown.last().expect("a page"));
        let (near_first, near_last) = (first - HELD_MARGIN, last + HELD_MARGIN);
        let blocks = &paginator.layout().blocks;
        for (placed, measured) in blocks.iter().zip(&paginator.measured) {
            let on = placed.last_page() >= first && placed.page_start <= last;
            let near = placed.last_page() >= near_first && placed.page_start <= near_last;
            assert!(measured.run.is_none() || near, "a far run is held");
            assert!(!on || measured.run.is_some(), "a page shown lacks a run");
        }
        let bound = blocks
            .iter()
            .filter(|placed| placed.last_page() >= near_first && placed.page_start <= near_last)
            .count();
        assert!(paginator.runs_held() <= Count::<ShapedRuns>::of(bound));
        assert!(paginator.runs_held() < Count::<ShapedRuns>::of(blocks.len() / 2));
    }
}

/// Every block holding its run lies between `first` and `last`.
fn runs_lie_between(paginator: &Paginator, first: Pos<Page>, last: Pos<Page>) {
    let blocks = &paginator.layout().blocks;
    for (placed, measured) in blocks.iter().zip(&paginator.measured) {
        let inside = placed.last_page() >= first && placed.page_start <= last;
        assert!(
            measured.run.is_none() || inside,
            "a run held on {:?}",
            placed.page_start
        );
    }
}

/// `PROSE-139`: a full recomputation ends holding the runs near the pages
/// the view shows alone, whether a layout stood before it or not.
#[test]
fn a_full_recomputation_keeps_the_runs_near_the_pages_shown_alone() {
    let (document, _) = novel(480);
    let mut paginator = shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let _ = paginator.full(&document, &roots);
    let floor = HELD_MARGIN + ambre_core::index::Len::<Page>::new(3);
    runs_lie_between(&paginator, Pos::<Page>::ZERO, Pos::<Page>::ZERO + floor);
    let [_, middle, _] = start_middle_end(&paginator);
    let _ = paginator.hold((&document, &roots), middle);
    let _ = paginator.full(&document, &roots);
    let middle = paginator.clamp(middle);
    let (first, last) = (middle.start, middle.last().expect("a page"));
    runs_lie_between(&paginator, first - HELD_MARGIN, last + floor);
    assert!(paginator.runs_held() > Count::<ShapedRuns>::ZERO);
}

/// `PROSE-137`: a run dropped and shaped again draws, breaks and places
/// its caret as the one it replaces.
#[test]
fn a_run_dropped_then_shaped_again_draws_as_the_one_it_replaces() {
    let (document, ids) = novel(480);
    let mut paginator = shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let _ = paginator.full(&document, &roots);
    let [start, _, end] = start_middle_end(&paginator);
    let first = ids.first().expect("a block");
    let index = |paginator: &Paginator| paginator.order[first].to_usize();
    let before = paginator.measured[index(&paginator)]
        .run
        .clone()
        .expect("measured with a run");
    let _ = paginator.hold((&document, &roots), end);
    assert!(paginator.measured[index(&paginator)].run.is_none());
    let _ = paginator.hold((&document, &roots), start);
    let window = paginator.window(start);
    let again = window
        .blocks
        .get(first)
        .expect("the view gets the run back");
    assert!(again != &before, "a new run, not the one kept");
    assert_eq!(picture(again), picture(&before));
    assert_eq!(again.data().line_tops(), before.data().line_tops());
}

/// `PROSE-138`: holding pages shapes the runs dropped on them, and a
/// page in the margin still holding its runs shapes nothing.
#[test]
fn holding_pages_shapes_again_only_the_runs_it_dropped() {
    let (document, _) = novel(480);
    let mut paginator = shipped_paginator();
    let roots = crate::logic::Roots::watch(&document);
    let _ = paginator.full(&document, &roots);
    let [start, _, end] = start_middle_end(&paginator);
    // The runs of the start were kept by the full pass: nothing to shape.
    assert_eq!(
        paginator.hold((&document, &roots), start),
        Count::<ShapedRuns>::ZERO
    );
    let shown = paginator.clamp(end);
    let (first, last) = (shown.start, shown.last().expect("a page"));
    let on_end = paginator
        .layout()
        .blocks
        .iter()
        .filter(|placed| placed.last_page() >= first && placed.page_start <= last)
        .count();
    assert_eq!(
        paginator.hold((&document, &roots), end),
        Count::<ShapedRuns>::of(on_end)
    );
    // Two pages back shapes the pages it adds. Each of the two windows
    // then lies in the margin of the other, so going to and fro shapes
    // nothing.
    let back = three_from(first.to_usize() - 2);
    assert!(paginator.hold((&document, &roots), back) > Count::<ShapedRuns>::ZERO);
    for _ in 0..2 {
        assert_eq!(
            paginator.hold((&document, &roots), end),
            Count::<ShapedRuns>::ZERO
        );
        assert_eq!(
            paginator.hold((&document, &roots), back),
            Count::<ShapedRuns>::ZERO
        );
    }
}
