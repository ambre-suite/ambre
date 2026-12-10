//! The universal rules placement holds over any document it is handed.

use ambre_core::Flag as _;
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Px};
use proptest::prelude::*;

use super::tests::{nothing_overflows, of_type, text};
use super::{
    BlockLayout, BlockLine, BlockType, Cursor, KeepTogether, KeepWithNext, MIN_LINES_AT_BREAK,
    MeasuredBlock, Page, cursor_after, place, place_tail,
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
        place_tail(&blocks, Pos::<crate::layout::measure::Block>::from_usize(from), &mut cursor, &mut placed);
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
