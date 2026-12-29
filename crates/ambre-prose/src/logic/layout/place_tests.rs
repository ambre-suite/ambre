use super::*;

/// A page body ten lines of twenty pixels tall.
const BODY: f32 = 200.0;
const LINE: f32 = 20.0;

pub(super) fn id(n: i32) -> TreeID {
    TreeID::new(n.unsigned_abs().into(), n)
}

/// Line tops for a run of `lines` lines, each [`LINE`] tall.
fn metrics(lines: u32) -> TextMetrics {
    let mut line_tops: Vec<Px<Doc>> = (0..lines)
        .map(|n| Px::<Doc>::new(n as f32 * LINE))
        .collect();
    line_tops.push(Px::<Doc>::new(lines as f32 * LINE));
    TextMetrics {
        text_height: Px::<Doc>::new(lines as f32 * LINE),
        line_count: Len::<BlockLine>::new(lines),
        line_tops,
        cut_foot: Px::<Doc>::ZERO,
    }
}

pub(in crate::logic::layout) fn text(n: i32, lines: u32) -> MeasuredBlock {
    MeasuredBlock {
        block_id: id(n),
        block_type: BlockType::Paragraph,
        height: Px::<Doc>::new(lines as f32 * LINE),
        space_before: Px::<Doc>::new(0.0),
        space_after: Px::<Doc>::new(0.0),
        keep_together: KeepTogether::Splittable,
        keep_with_next: KeepWithNext::Free,
        lone_lines: crate::message::LoneLines::Guarded,
        same_style_gap: Default::default(),
        same_style: Default::default(),
        overhang: Px::<Doc>::ZERO,
        metrics: Some(metrics(lines)),
        notes: Vec::new(),
        run: None,
        text_len: None,
        table: None,
        picture: None,
        code: None,
        list: None,
        beside: None,
        column: Px::<Doc>::ZERO,
        next_body: None,
    }
}

pub(in crate::logic::layout) fn of_type(n: i32, kind: BlockType, height_px: f32) -> MeasuredBlock {
    MeasuredBlock {
        block_id: id(n),
        block_type: kind,
        height: Px::<Doc>::new(height_px),
        space_before: Px::<Doc>::new(0.0),
        space_after: Px::<Doc>::new(0.0),
        keep_together: KeepTogether::Splittable,
        keep_with_next: KeepWithNext::Free,
        lone_lines: crate::message::LoneLines::Guarded,
        same_style_gap: Default::default(),
        same_style: Default::default(),
        overhang: Px::<Doc>::ZERO,
        metrics: None,
        notes: Vec::new(),
        run: None,
        text_len: None,
        table: None,
        picture: None,
        code: None,
        list: None,
        beside: None,
        column: Px::<Doc>::ZERO,
        next_body: None,
    }
}

/// No fragment of any block reaches past the body it was placed in.
pub(super) fn nothing_overflows(placement: &Placement, body: f32) {
    for block in &placement.blocks {
        assert!(
            block.y_in_page + block.height <= Px::<Doc>::new(body + 0.01),
            "{:?} runs off its page",
            block.block_id
        );
        for height in &block.continuation_heights {
            assert!(
                *height <= Px::<Doc>::new(body + 0.01),
                "a continuation runs off its page"
            );
        }
    }
}

#[test]
fn blocks_that_fit_share_one_page() {
    let placement = place(&[text(1, 3), text(2, 3), text(3, 3)], Px::<Doc>::new(BODY));
    assert_eq!(placement.page_count, Len::<crate::message::Page>::new(1));
    assert!(
        placement
            .blocks
            .iter()
            .all(|block| block.page_start == Pos::<crate::message::Page>::new(0))
    );
    assert_eq!(placement.blocks[0].y_in_page, Px::<Doc>::new(0.0));
    assert_eq!(placement.blocks[1].y_in_page, Px::<Doc>::new(3.0 * LINE));
    nothing_overflows(&placement, BODY);
}

#[test]
fn a_manual_break_opens_a_page_and_leaves_a_zero_height_entry() {
    let blocks = [
        text(1, 2),
        of_type(2, BlockType::PageBreak, 0.0),
        text(3, 2),
    ];
    let placement = place(&blocks, Px::<Doc>::new(BODY));
    assert_eq!(placement.page_count, Len::<crate::message::Page>::new(2));
    assert_eq!(placement.blocks[1].height, Px::<Doc>::new(0.0));
    assert_eq!(
        placement.blocks[1].page_start,
        Pos::<crate::message::Page>::new(0)
    );
    assert_eq!(
        placement.blocks[2].page_start,
        Pos::<crate::message::Page>::new(1)
    );
    assert_eq!(placement.blocks[2].y_in_page, Px::<Doc>::new(0.0));
}

#[test]
fn a_break_is_honoured_even_where_the_page_had_room_to_spare() {
    let blocks = [
        of_type(1, BlockType::PageBreak, 0.0),
        of_type(2, BlockType::PageBreak, 0.0),
        of_type(3, BlockType::PageBreak, 0.0),
    ];
    let placement = place(&blocks, Px::<Doc>::new(BODY));
    assert_eq!(placement.page_count, Len::<crate::message::Page>::new(4));
}

#[test]
fn a_block_that_asks_nothing_breaks_where_the_page_ends() {
    // Eight lines on a page with six left. The block asks nothing, so it
    // breaks where the page ends, as Word breaks it (`PROSE-075`). Six lines
    // stay here and two go on the next.
    let placement = place(&[text(1, 4), text(2, 8)], Px::<Doc>::new(BODY));
    let second = &placement.blocks[1];
    assert!(second.is_split());
    assert_eq!(second.page_start, Pos::<crate::message::Page>::new(0));
    assert_eq!(second.y_in_page, Px::<Doc>::new(4.0 * LINE));
    assert_eq!(placement.page_count, Len::<crate::message::Page>::new(2));
    nothing_overflows(&placement, BODY);
}

/// `PROSE-IO-171`: a table cut before its end holds the bottom edge of the
/// row above the cut on its page. It does so on its first page as on each
/// after. Ten
/// rows of twenty fill a page to the pixel, so nine stay with their edge.
#[test]
fn a_table_cut_holds_its_bottom_edge_on_each_page() {
    let mut table = text(1, 20);
    table.block_type = BlockType::Table;
    table.lone_lines = crate::message::LoneLines::Allowed;
    if let Some(metrics) = table.metrics.as_mut() {
        metrics.cut_foot = Px::<Doc>::new(2.0);
    }
    let placement = place(&[table], Px::<Doc>::new(BODY));
    let block = &placement.blocks[0];
    let cuts: Vec<usize> = block.split_points.iter().map(|p| p.to_usize()).collect();
    assert_eq!(cuts, vec![9, 18], "nine rows and their edge on each page");
    nothing_overflows(&placement, BODY);
}

#[test]
fn a_block_taller_than_a_page_splits_and_its_continuation_starts_at_the_top() {
    let placement = place(&[text(1, 25)], Px::<Doc>::new(BODY));
    let block = &placement.blocks[0];
    assert!(block.is_split());
    assert_eq!(block.page_start, Pos::<crate::message::Page>::new(0));
    assert_eq!(placement.page_count, Len::<crate::message::Page>::new(3));
    assert_eq!(block.split_points.len(), block.continuation_heights.len());
    // Every continuation sits at the top of its page (`PROSE-018`), which
    // is what a fragment index of the page span says.
    assert_eq!(block.page_span().into_iter().count(), 3);
    nothing_overflows(&placement, BODY);
}

#[test]
fn a_split_never_leaves_fewer_than_two_lines_on_either_side() {
    // Eleven lines with nine of room left: a naive cut would carry two
    // lines over, and taking ten would leave one (`PROSE-072`,
    // `PROSE-073`).
    for room_lines in 1..=9 {
        let filler = text(1, room_lines);
        let placement = place(&[filler, text(2, 11)], Px::<Doc>::new(BODY));
        let block = &placement.blocks[1];
        if !block.is_split() {
            continue;
        }
        let first = block.split_points[0].len_from(Pos::ZERO);
        assert!(
            first >= MIN_LINES_AT_BREAK,
            "only {} lines left behind",
            first.get()
        );
        let carried = Len::<BlockLine>::new(11).saturating_sub(first);
        assert!(
            carried >= MIN_LINES_AT_BREAK,
            "only {} lines carried",
            carried.get()
        );
    }
}

#[test]
fn a_three_line_block_that_overflows_gives_up_the_two_line_rule() {
    // Nine lines placed, three to go, and only one fits. The block still
    // splits rather than losing a line (`PROSE-072` relaxed).
    let placement = place(&[text(1, 9), text(2, 3)], Px::<Doc>::new(BODY));
    let block = &placement.blocks[1];
    assert!(block.is_split() || block.page_start == Pos::<crate::message::Page>::new(1));
    nothing_overflows(&placement, BODY);
}

#[test]
fn a_heading_moves_rather_than_standing_alone_at_a_page_bottom() {
    let mut heading = of_type(2, BlockType::Heading, LINE);
    heading.block_type = BlockType::Heading;
    let blocks = [text(1, 9), heading, text(3, 4)];
    let placement = place(&blocks, Px::<Doc>::new(BODY));
    let placed_heading = &placement.blocks[1];
    assert_eq!(
        placed_heading.page_start,
        Pos::<crate::message::Page>::new(1)
    );
    assert_eq!(placed_heading.y_in_page, Px::<Doc>::new(0.0));
    assert_eq!(
        placement.blocks[2].page_start,
        Pos::<crate::message::Page>::new(1)
    );
}

#[test]
fn a_heading_with_room_under_it_stays_where_it_is() {
    let heading = of_type(2, BlockType::Heading, LINE);
    let placement = place(&[text(1, 4), heading, text(3, 4)], Px::<Doc>::new(BODY));
    assert_eq!(
        placement.blocks[1].page_start,
        Pos::<crate::message::Page>::new(0)
    );
    assert_eq!(placement.page_count, Len::<crate::message::Page>::new(1));
}

#[test]
fn a_heading_is_never_cut_however_tall_it_is() {
    let tall = of_type(1, BlockType::Heading, BODY * 3.0);
    let placement = place(&[tall], Px::<Doc>::new(BODY));
    assert!(!placement.blocks[0].is_split());
    assert!(placement.blocks[0].split_points.is_empty());
}

#[test]
fn an_image_is_never_cut_and_moves_to_a_page_of_its_own() {
    let blocks = [text(1, 5), of_type(2, BlockType::Image, 8.0 * LINE)];
    let placement = place(&blocks, Px::<Doc>::new(BODY));
    assert!(!placement.blocks[1].is_split());
    assert_eq!(
        placement.blocks[1].page_start,
        Pos::<crate::message::Page>::new(1)
    );
}

#[test]
fn a_block_kept_together_moves_whole_where_a_page_can_hold_it() {
    let mut kept = text(2, 8);
    kept.keep_together = KeepTogether::Together;
    let placement = place(&[text(1, 5), kept], Px::<Doc>::new(BODY));
    assert!(!placement.blocks[1].is_split());
    assert_eq!(
        placement.blocks[1].page_start,
        Pos::<crate::message::Page>::new(1)
    );
}

#[test]
fn a_block_kept_together_and_taller_than_a_page_splits_all_the_same() {
    let mut kept = text(1, 30);
    kept.keep_together = KeepTogether::Together;
    let placement = place(&[kept], Px::<Doc>::new(BODY));
    assert!(placement.blocks[0].is_split());
    nothing_overflows(&placement, BODY);
}

#[test]
fn a_leading_margin_collapses_against_the_trailing_one_before_it() {
    let mut first = text(1, 2);
    first.space_after = Px::<Doc>::new(30.0);
    let mut second = text(2, 2);
    second.space_before = Px::<Doc>::new(10.0);
    let placement = place(&[first, second], Px::<Doc>::new(BODY));
    // The larger of the two, never their sum (`PROSE-069`).
    assert_eq!(
        placement.blocks[1].y_in_page,
        Px::<Doc>::new(2.0 * LINE + 30.0)
    );
}

#[test]
fn a_leading_margin_is_dropped_at_a_page_top() {
    let mut second = text(2, 4);
    second.space_before = Px::<Doc>::new(50.0);
    let placement = place(&[text(1, 9), second], Px::<Doc>::new(BODY));
    assert_eq!(
        placement.blocks[1].page_start,
        Pos::<crate::message::Page>::new(1)
    );
    assert_eq!(placement.blocks[1].y_in_page, Px::<Doc>::new(0.0));
}

#[test]
fn an_empty_document_is_one_page() {
    let placement = place(&[], Px::<Doc>::new(BODY));
    assert_eq!(placement.page_count, Len::<crate::message::Page>::new(1));
    assert!(placement.blocks.is_empty());
}

#[test]
fn a_body_of_zero_places_every_block_and_terminates() {
    // A degenerate body must not loop. Each block lands somewhere, and the
    // walk ends (`PROSE-017`).
    let placement = place(&[text(1, 3), text(2, 3)], Px::<Doc>::new(0.0));
    assert_eq!(placement.blocks.len(), 2);
}

#[test]
fn every_page_index_a_layout_reports_is_one_it_has() {
    let blocks = [
        text(1, 12),
        of_type(2, BlockType::PageBreak, 0.0),
        text(3, 30),
    ];
    let placement = place(&blocks, Px::<Doc>::new(BODY));
    for block in &placement.blocks {
        for page in block.page_span() {
            assert!(
                placement.page_count.span().contains(page),
                "page {page:?} is out of range"
            );
        }
    }
    // Every page in range answers a list, empty or not (`PROSE-011`).
    for page in placement.page_count.span() {
        let _ = placement.blocks_on_page(page).count();
    }
}

#[test]
fn placement_never_goes_back_to_a_page_it_left() {
    let blocks = [
        text(1, 7),
        of_type(2, BlockType::Image, 9.0 * LINE),
        text(3, 22),
        of_type(4, BlockType::PageBreak, 0.0),
        text(5, 3),
    ];
    let placement = place(&blocks, Px::<Doc>::new(BODY));
    let mut highest = Pos::<Page>::ZERO;
    for block in &placement.blocks {
        assert!(
            block.page_start >= highest,
            "{:?} landed behind a page already emitted",
            block.block_id
        );
        highest = block.last_page();
    }
    nothing_overflows(&placement, BODY);
}

#[test]
fn a_block_that_lets_a_line_stand_alone_fills_the_page() {
    // Four lines with three of room. A block that lets a line stand alone
    // leaves three on the page and carries one, as Word with its widow
    // control off (`PROSE-164`).
    let mut alone = text(2, 4);
    alone.lone_lines = crate::message::LoneLines::Allowed;
    let placement = place(&[text(1, 7), alone], Px::<Doc>::new(BODY));
    let second = &placement.blocks[1];
    assert!(second.is_split());
    assert_eq!(second.page_start, Pos::<crate::message::Page>::new(0));
    assert_eq!(second.split_points, vec![Pos::<BlockLine>::new(3)]);
    // One line of room: it still breaks, leaving that one line.
    let mut alone = text(2, 4);
    alone.lone_lines = crate::message::LoneLines::Allowed;
    let placement = place(&[text(1, 9), alone], Px::<Doc>::new(BODY));
    assert_eq!(
        placement.blocks[1].page_start,
        Pos::<crate::message::Page>::new(0)
    );
    assert_eq!(
        placement.blocks[1].split_points,
        vec![Pos::<BlockLine>::new(1)]
    );
    nothing_overflows(&placement, BODY);
}

#[test]
fn a_last_line_reaches_past_the_body_by_the_room_its_spacing_adds() {
    // A body a tenth of a line short of ten lines, and ten lines whose
    // spacing adds a fifth of a line under each. The tenth line's text ends
    // inside the body, so it stays on the page, as Word sets it
    // (`PROSE-165`). The page stops there: an eleventh does not fit.
    let body = 10.0 * LINE - 0.1 * LINE;
    let spaced = |n, lines| {
        let mut block = text(n, lines);
        block.overhang = Px::<Doc>::new(0.2 * LINE);
        block
    };
    let placement = place(&[spaced(1, 9), spaced(2, 1)], Px::<Doc>::new(body));
    assert_eq!(placement.page_count, Len::<crate::message::Page>::new(1));
    let placement = place(&[spaced(1, 9), spaced(2, 2)], Px::<Doc>::new(body));
    assert_eq!(
        placement.blocks[1].page_start,
        Pos::<crate::message::Page>::new(1)
    );
    let placement = place(&[spaced(1, 12)], Px::<Doc>::new(body));
    assert_eq!(
        placement.blocks[0].split_points,
        vec![Pos::<BlockLine>::new(10)]
    );
}
