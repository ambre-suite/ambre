//! The universal rules placement holds over any document it is handed.

use ambre_core::Flag as _;
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Px};

use crate::message::DocChar;
use proptest::prelude::*;

use super::tests::{nothing_overflows, of_type, text};
use super::{
    BlockLayout, BlockLine, BlockType, Cursor, Footnote, FootnoteCall, Id, KeepTogether,
    KeepWithNext, MIN_LINES_AT_BREAK, MeasuredBlock, NOTE_SEPARATOR, NoteCall, Ordinal, Page,
    cursor_after, place, place_tail,
};

/// One block of any shape placement has to take.
fn any_block(n: i32) -> impl Strategy<Value = MeasuredBlock> {
    prop_oneof![
        (1u32..40).prop_map(move |lines| text(n, lines)),
        (1u32..40, 0.0f32..80.0, 0.0f32..80.0).prop_map(move |(lines, before, after)| {
            let mut block = text(n, lines);
            block.space_before = Px::<Doc>::new(before);
            block.space_after = Px::<Doc>::new(after);
            block
        }),
        (1u32..40, any::<bool>(), any::<bool>()).prop_map(move |(lines, together, with)| {
            let mut block = text(n, lines);
            block.keep_together = KeepTogether::from_bool(together);
            block.keep_with_next = KeepWithNext::from_bool(with);
            block
        }),
        (0.0f32..700.0).prop_map(move |h| of_type(n, BlockType::Image, h)),
        (0.0f32..700.0).prop_map(move |h| of_type(n, BlockType::Heading, h)),
        Just(of_type(n, BlockType::PageBreak, 0.0)),
    ]
}

/// A call to a note `height` tall, on the first line of its block.
fn note_call(height: f32) -> NoteCall {
    NoteCall {
        footnote_id: Id::<Footnote>::mint(),
        block_id: super::tests::id(-1),
        ordinal: Ordinal::<FootnoteCall>::FIRST,
        at: (super::tests::id(-2), Pos::<DocChar>::ZERO),
        line: Pos::<BlockLine>::ZERO,
        height: Px::<Doc>::new(height),
        lead: crate::logic::layout::place::NOTE_SEPARATOR,
    }
}

fn any_document() -> impl Strategy<Value = Vec<MeasuredBlock>> {
    (0usize..12).prop_flat_map(|count| {
        let blocks: Vec<_> = (0..count)
            .map(|n| any_block(i32::try_from(n).unwrap_or(0) + 1).boxed())
            .collect();
        blocks
    })
}

proptest! {
    /// Every block is placed, and placement ends (`PROSE-017`).
    #[test]
    fn every_block_reaches_a_page(blocks in any_document(), body in 1.0f32..600.0) {
        let placement = place(&blocks, Px::<Doc>::new(body));
        prop_assert_eq!(placement.blocks.len(), blocks.len());
        prop_assert!(placement.page_count.get() >= 1);
    }

    /// Placement never revisits a page it has emitted (`PROSE-078`).
    #[test]
    fn pages_only_ever_move_forward(blocks in any_document(), body in 1.0f32..600.0) {
        let placement = place(&blocks, Px::<Doc>::new(body));
        let mut highest = Pos::<Page>::ZERO;
        for block in &placement.blocks {
            prop_assert!(block.page_start >= highest);
            highest = block.last_page();
        }
    }

    /// Every page a block claims is a page the layout has (`PROSE-011`).
    #[test]
    fn no_block_claims_a_page_out_of_range(blocks in any_document(), body in 1.0f32..600.0) {
        let placement = place(&blocks, Px::<Doc>::new(body));
        for block in &placement.blocks {
            prop_assert!(placement.page_count.span().contains(block.last_page()));
        }
    }

    /// A cut is only ever taken at a line, and never at the same one twice
    /// (`PROSE-071`).
    #[test]
    fn a_split_cuts_at_rising_line_indices(blocks in any_document(), body in 40.0f32..600.0) {
        let placement = place(&blocks, Px::<Doc>::new(body));
        for block in &placement.blocks {
            prop_assert_eq!(block.split_points.len(), block.continuation_heights.len());
            for pair in block.split_points.windows(2) {
                let [first, second] = pair else { continue };
                prop_assert!(second > first);
            }
            if let Some(first) = block.split_points.first() {
                prop_assert!(*first >= Pos::<BlockLine>::new(1));
            }
        }
    }

    /// A heading and an image are never cut (`PROSE-013`, `PROSE-014`).
    #[test]
    fn a_heading_or_an_image_is_never_split(blocks in any_document(), body in 1.0f32..600.0) {
        let placement = place(&blocks, Px::<Doc>::new(body));
        for block in &placement.blocks {
            if matches!(block.block_type, BlockType::Heading | BlockType::Image) {
                prop_assert!(!block.is_split());
            }
        }
    }

    /// Nothing placed runs off the page it was placed on, wherever the
    /// body is tall enough to hold two lines of it.
    #[test]
    fn no_fragment_runs_off_a_page_that_could_hold_it(
        blocks in any_document(),
        body in 600.0f32..900.0,
    ) {
        let placement = place(&blocks, Px::<Doc>::new(body));
        let tall = blocks.iter().any(|block| block.height > Px::<Doc>::new(body));
        if !tall {
            nothing_overflows(&placement, body);
        }
    }

    /// Placement resumed from any block is placement run from the first
    /// one (`PROSE-080`, `PROSE-081`).
    ///
    /// The cursor read back off a placed entry is the whole of what a
    /// reflow carries forward. Restarting the walk there has to land the
    /// rest of the document where the full run did.
    #[test]
    fn a_resumed_walk_lands_where_the_full_one_did(
        blocks in any_document(),
        body in 1.0f32..600.0,
        pick in 0usize..12,
    ) {
        let full = place(&blocks, Px::<Doc>::new(body));
        if blocks.is_empty() {
            return Ok(());
        }
        let from = pick % blocks.len();
        if from == 0 {
            return Ok(());
        }
        let (Some(entry), Some(previous)) =
            (full.blocks.get(from - 1), blocks.get(from - 1)) else {
            return Ok(());
        };
        let mut cursor: Cursor = cursor_after(entry, previous, Px::<Doc>::new(body.max(0.0)));
        let mut placed: Vec<BlockLayout> = match full.blocks.get(..from) {
            Some(head) => head.to_vec(),
            None => return Ok(()),
        };
        place_tail(&blocks, Pos::<crate::logic::layout::measure::Block>::from_usize(from), &mut cursor, &mut placed);
        prop_assert_eq!(placed, full.blocks);
        prop_assert_eq!(Len::<Page>::through(cursor.page), full.page_count);
    }

    /// A cut never leaves a single line on either side of it, unless the
    /// block has too few lines to give (`PROSE-072`, `PROSE-073`).
    #[test]
    fn a_cut_leaves_two_lines_on_each_side(lines in 4u32..40, filler in 0u32..9) {
        let body = 200.0;
        let document = vec![text(1, filler.max(1)), text(2, lines)];
        let placement = place(&document, Px::<Doc>::new(body));
        let block = &placement.blocks[1];
        if !block.is_split() {
            return Ok(());
        }
        let mut previous = Pos::<BlockLine>::ZERO;
        for point in &block.split_points {
            prop_assert!(point.len_from(previous) >= MIN_LINES_AT_BREAK);
            previous = *point;
        }
        prop_assert!(
            Len::<BlockLine>::new(lines).saturating_sub(previous.len_from(Pos::ZERO))
                >= MIN_LINES_AT_BREAK
        );
    }
}

proptest! {
    /// `PROSE-UI-355`, `PROSE-UI-362`: a flow lays each block under the
    /// notes of the one before it, or under that block when it calls
    /// none. The gap is the collapse of their margins, whatever slice it
    /// crosses. Its fragments add up to its height and its notes. Each
    /// continuation starts at the edge of its slice, and no block moves
    /// to a later slice. Each note sits under the one before it, the
    /// first a separator below the text of its block.
    #[test]
    fn a_flow_lays_each_block_under_the_one_before_it(
        blocks in prop::collection::vec(
            (any_block(0), prop::collection::vec(1.0f32..120.0, 0..3)),
            1..60,
        ),
        slice in 40.0f32..900.0,
    ) {
        let blocks: Vec<MeasuredBlock> = blocks
            .into_iter()
            .enumerate()
            .map(|(n, (mut block, notes))| {
                block.block_id = super::tests::id(n as i32 + 1);
                if block.block_type != BlockType::PageBreak {
                    block.notes = notes.into_iter().map(note_call).collect();
                }
                block
            })
            .collect();
        let pad = 34.0;
        let placement = super::flow(&blocks, Px::<Doc>::new(slice), Px::<Doc>::new(pad));
        prop_assert_eq!(placement.blocks.len(), blocks.len());
        let top_of = |entry: &BlockLayout| entry.page_start.get() as f32 * slice + entry.y_in_page.get();
        let mut expected = pad;
        let mut pending: Option<f32> = None;
        for (entry, block) in placement.blocks.iter().zip(&blocks) {
            let height = if block.block_type == BlockType::PageBreak {
                0.0
            } else {
                block.height.get()
            };
            let gap = pending.map_or(0.0, |after| after.max(block.space_before.get()));
            expected += gap;
            prop_assert!((top_of(entry) - expected).abs() < 0.05, "{} against {}", top_of(entry), expected);
            // The division that names the slice and the product that gives its
            // top round apart, by a thousandth of a pixel far down a flow.
            prop_assert!(entry.y_in_page.get() > -0.01 && entry.y_in_page.get() < slice + 0.01);
            prop_assert_eq!(entry.notes.len(), block.notes.len());
            let mut note_top = top_of(entry) + height + NOTE_SEPARATOR.get();
            for (placed, call) in entry.notes.iter().zip(&block.notes) {
                let top = placed.page.get() as f32 * slice
                    + placed.flow_top.map_or(f32::NAN, |top| top.get());
                prop_assert!((top - note_top).abs() < 0.05, "{} against {}", top, note_top);
                prop_assert!(placed.flow_top.is_some_and(|top| top.get() < slice + 0.01));
                note_top += call.height.get();
            }
            let height = if block.notes.is_empty() {
                height
            } else {
                note_top - top_of(entry)
            };
            let whole: f32 = entry.height.get()
                + entry.continuation_heights.iter().map(|h| h.get()).sum::<f32>();
            prop_assert!((whole - height).abs() < 0.05, "{} against {}", whole, height);
            prop_assert_eq!(entry.run_cuts.len(), entry.continuation_heights.len());
            prop_assert_eq!(entry.split_points.len(), entry.continuation_heights.len());
            for (k, cut) in entry.run_cuts.iter().enumerate() {
                let edge = (entry.page_start.get() as f32 + k as f32 + 1.0) * slice;
                prop_assert!((top_of(entry) + cut.get() - edge).abs() < 0.05);
            }
            expected += height;
            if block.block_type != BlockType::PageBreak {
                pending = Some(block.space_after.get());
            }
        }
        let last = placement.page_count.last().map_or(0, |page| page.get());
        prop_assert!((last as f32) * slice < expected + pad);
        prop_assert!(expected + pad <= (last as f32 + 1.0) * slice + 0.5);
    }
}
