use super::*;
use ambre_core::{Board, Px};

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect::new(x, y, x + w, y + h)
}

fn size(w: f64, h: f64) -> Item {
    Size::new(w, h).into()
}

/// A frame with no padding, gap g, given direction/align/sizing.
fn layout(direction: Direction, gap: f64, align: Align, sizing: Sizing) -> AutoLayout {
    AutoLayout {
        direction,
        gap: Px::<Board>::new(gap),
        padding: Padding::ZERO,
        align,
        sizing,
        cross: CrossAlign::Start,
    }
}

#[test]
fn horizontal_start_fixed_with_gap() {
    let frame = rect(0.0, 0.0, 200.0, 100.0);
    let l = layout(Direction::Horizontal, 5.0, Align::Start, Sizing::Fixed);
    let children = [size(20.0, 10.0), size(30.0, 40.0)];
    let out = solve_layout(frame, &l, &children);
    // First at x=0, second after 20 + gap 5 = 25; cross size preserved, y at top.
    assert_eq!(
        out,
        vec![rect(0.0, 0.0, 20.0, 10.0), rect(25.0, 0.0, 30.0, 40.0)]
    );
}

#[test]
fn vertical_start_fixed_with_gap() {
    let frame = rect(0.0, 0.0, 100.0, 200.0);
    let l = layout(Direction::Vertical, 8.0, Align::Start, Sizing::Fixed);
    let children = [size(10.0, 20.0), size(40.0, 30.0)];
    let out = solve_layout(frame, &l, &children);
    // First at y=0, second after 20 + gap 8 = 28; cross size preserved, x at left.
    assert_eq!(
        out,
        vec![rect(0.0, 0.0, 10.0, 20.0), rect(0.0, 28.0, 40.0, 30.0)]
    );
}

#[test]
fn padding_offsets_origin() {
    let frame = rect(0.0, 0.0, 200.0, 100.0);
    let l = AutoLayout {
        direction: Direction::Horizontal,
        gap: Px::<Board>::ZERO,
        padding: Padding {
            top: Px::<Board>::new(5.0),
            right: Px::<Board>::new(10.0),
            bottom: Px::<Board>::new(15.0),
            left: Px::<Board>::new(20.0),
        },
        align: Align::Start,
        sizing: Sizing::Fixed,
        cross: CrossAlign::Start,
    };
    let children = [size(30.0, 40.0)];
    let out = solve_layout(frame, &l, &children);
    // Content origin at (left=20, top=5).
    assert_eq!(out, vec![rect(20.0, 5.0, 30.0, 40.0)]);
}

#[test]
fn align_center() {
    let frame = rect(0.0, 0.0, 100.0, 50.0);
    let l = layout(Direction::Horizontal, 0.0, Align::Center, Sizing::Fixed);
    let children = [size(20.0, 10.0), size(20.0, 10.0)];
    // Used = 40, free = 60, half = 30 offset.
    let out = solve_layout(frame, &l, &children);
    assert_eq!(
        out,
        vec![rect(30.0, 0.0, 20.0, 10.0), rect(50.0, 0.0, 20.0, 10.0)]
    );
}

#[test]
fn align_end() {
    let frame = rect(0.0, 0.0, 100.0, 50.0);
    let l = layout(Direction::Horizontal, 0.0, Align::End, Sizing::Fixed);
    let children = [size(20.0, 10.0), size(30.0, 10.0)];
    // Used = 50, free = 50 -> block flush right.
    let out = solve_layout(frame, &l, &children);
    assert_eq!(
        out,
        vec![rect(50.0, 0.0, 20.0, 10.0), rect(70.0, 0.0, 30.0, 10.0)]
    );
}

#[test]
fn align_space_between() {
    let frame = rect(0.0, 0.0, 100.0, 50.0);
    let l = layout(
        Direction::Horizontal,
        0.0,
        Align::SpaceBetween,
        Sizing::Fixed,
    );
    let children = [size(20.0, 10.0), size(20.0, 10.0), size(20.0, 10.0)];
    // Used = 60, free = 40, split over 2 interior gaps = 20 each.
    let out = solve_layout(frame, &l, &children);
    assert_eq!(
        out,
        vec![
            rect(0.0, 0.0, 20.0, 10.0),
            rect(40.0, 0.0, 20.0, 10.0),
            rect(80.0, 0.0, 20.0, 10.0),
        ]
    );
}

#[test]
fn space_between_single_child_falls_back_to_start() {
    let frame = rect(0.0, 0.0, 100.0, 50.0);
    let l = layout(
        Direction::Horizontal,
        0.0,
        Align::SpaceBetween,
        Sizing::Fixed,
    );
    let children = [size(20.0, 10.0)];
    let out = solve_layout(frame, &l, &children);
    assert_eq!(out, vec![rect(0.0, 0.0, 20.0, 10.0)]);
}

#[test]
fn sizing_fill_shares_leftover() {
    let frame = rect(0.0, 0.0, 100.0, 50.0);
    let l = layout(Direction::Horizontal, 10.0, Align::Start, Sizing::Fill);
    let children = [size(10.0, 5.0), size(10.0, 5.0)];
    // Intrinsic 20, gap 10, leftover 70 -> +35 each => widths 45. The height
    // stays the child's own (`TOILE-FEAT-103`).
    let out = solve_layout(frame, &l, &children);
    assert_eq!(
        out,
        vec![rect(0.0, 0.0, 45.0, 5.0), rect(55.0, 0.0, 45.0, 5.0)]
    );
    // Sum of mains + gap fills the main axis exactly.
    assert!((out[0].width() + out[1].width() + 10.0 - 100.0).abs() < 1e-9);
}

#[test]
fn sizing_hug_equals_fixed() {
    let frame = rect(0.0, 0.0, 200.0, 100.0);
    let children = [size(20.0, 10.0), size(30.0, 40.0)];
    let hug = solve_layout(
        frame,
        &layout(Direction::Horizontal, 5.0, Align::Start, Sizing::Hug),
        &children,
    );
    let fixed = solve_layout(
        frame,
        &layout(Direction::Horizontal, 5.0, Align::Start, Sizing::Fixed),
        &children,
    );
    assert_eq!(hug, fixed);
}

#[test]
fn wrap_breaks_rows() {
    let frame = rect(0.0, 0.0, 100.0, 200.0);
    let l = layout(Direction::Wrap, 10.0, Align::Start, Sizing::Fixed);
    // Row 1: 60 + 10 + 30 = 100 fits; adding 40 -> 140 > 100 wraps.
    let children = [size(60.0, 20.0), size(30.0, 25.0), size(40.0, 15.0)];
    let out = solve_layout(frame, &l, &children);
    // Row 1 height = max(20, 25) = 25; row 2 starts at y = 25 + gap 10 = 35.
    assert_eq!(out[0], rect(0.0, 0.0, 60.0, 20.0));
    assert_eq!(out[1], rect(70.0, 0.0, 30.0, 25.0));
    assert_eq!(out[2], rect(0.0, 35.0, 40.0, 15.0));
}

#[test]
fn wrap_align_per_row() {
    let frame = rect(0.0, 0.0, 100.0, 200.0);
    let l = layout(Direction::Wrap, 0.0, Align::End, Sizing::Fixed);
    // Row 1: 60 + 50 = 110 > 100 -> each child on its own row here (60 then wrap).
    // Use widths that pack two-per-row deterministically: 40 + 40 = 80 fits, +40 wraps.
    let children = [size(40.0, 10.0), size(40.0, 10.0), size(40.0, 10.0)];
    let out = solve_layout(frame, &l, &children);
    // Row 1 = [c0, c1] (80 <= 100), End: free = 20 -> flush right.
    assert_eq!(out[0], rect(20.0, 0.0, 40.0, 10.0));
    assert_eq!(out[1], rect(60.0, 0.0, 40.0, 10.0));
    // Row 2 = [c2] alone, End: free = 60 -> flush right, y = 10.
    assert_eq!(out[2], rect(60.0, 10.0, 40.0, 10.0));
}

#[test]
fn empty_children_is_empty() {
    let frame = rect(0.0, 0.0, 100.0, 100.0);
    let l = layout(Direction::Horizontal, 5.0, Align::Center, Sizing::Fill);
    assert!(solve_layout(frame, &l, &[]).is_empty());
}

#[test]
fn overflow_does_not_produce_negative_spacing() {
    let frame = rect(0.0, 0.0, 40.0, 50.0);
    let l = layout(
        Direction::Horizontal,
        0.0,
        Align::SpaceBetween,
        Sizing::Fixed,
    );
    // Children wider than the box: no negative free space, packed from start.
    let children = [size(30.0, 10.0), size(30.0, 10.0)];
    let out = solve_layout(frame, &l, &children);
    assert_eq!(
        out,
        vec![rect(0.0, 0.0, 30.0, 10.0), rect(30.0, 0.0, 30.0, 10.0)]
    );
}
/// `TOILE-FEAT-040`: the far padding bounds the room too. A run packed far
/// stops at the inner right edge, and a wrap breaks where the padded row
/// ends rather than at the frame.
#[test]
fn the_far_padding_bounds_the_room() {
    let frame = rect(0.0, 0.0, 200.0, 100.0);
    let mut l = layout(Direction::Horizontal, 0.0, Align::End, Sizing::Fixed);
    l.padding = Padding {
        top: Px::<Board>::new(10.0),
        right: Px::<Board>::new(20.0),
        bottom: Px::<Board>::new(10.0),
        left: Px::<Board>::new(30.0),
    };
    let out = solve_layout(frame, &l, &[size(40.0, 10.0), size(40.0, 10.0)]);
    assert_eq!(out[1].x1, 180.0, "the run stops at the inner edge");
    assert_eq!(out[0].x0, 100.0);
    l.direction = Direction::Wrap;
    l.align = Align::Start;
    // The padded row is 150 wide: two 80-wide children do not share it.
    let out = solve_layout(frame, &l, &[size(80.0, 10.0), size(80.0, 10.0)]);
    assert_eq!(out[0], rect(30.0, 10.0, 80.0, 10.0));
    assert_eq!(out[1], rect(30.0, 20.0, 80.0, 10.0), "the second wraps");
}

/// `TOILE-FEAT-045`: a filled frame too small for its children shrinks
/// none of them. Each keeps its own size on both axes and overflows.
#[test]
fn a_filled_frame_shrinks_no_child() {
    let frame = rect(0.0, 0.0, 50.0, 40.0);
    let l = layout(Direction::Horizontal, 5.0, Align::Start, Sizing::Fill);
    let out = solve_layout(frame, &l, &[size(40.0, 60.0), size(40.0, 60.0)]);
    assert_eq!(
        out,
        vec![rect(0.0, 0.0, 40.0, 60.0), rect(45.0, 0.0, 40.0, 60.0)]
    );
}

/// `TOILE-FEAT-102`, `TOILE-FEAT-047`: the alignment across places each child
/// in the box, and in its own row for a wrap. A child larger than the box
/// starts at its near edge.
#[test]
fn a_child_sits_where_the_cross_alignment_says() {
    let sizes = [size(30.0, 10.0), size(30.0, 40.0), size(30.0, 90.0)];
    let tops = |direction, cross, box_width: f64| -> Vec<f64> {
        let mut l = layout(direction, 0.0, Align::Start, Sizing::Fixed);
        l.cross = cross;
        let frame = Rect::new(0.0, 0.0, box_width, 60.0);
        solve_layout(frame, &l, &sizes)
            .iter()
            .map(|r| r.y0)
            .collect()
    };
    let row = Direction::Horizontal;
    assert_eq!(tops(row, CrossAlign::Start, 200.0), [0.0, 0.0, 0.0]);
    assert_eq!(tops(row, CrossAlign::Center, 200.0), [25.0, 10.0, 0.0]);
    assert_eq!(tops(row, CrossAlign::End, 200.0), [50.0, 20.0, 0.0]);
    // Two in the first row, 40 high, and one in the second.
    assert_eq!(
        tops(Direction::Wrap, CrossAlign::End, 70.0),
        [30.0, 0.0, 40.0]
    );
}

/// `TOILE-FEAT-043`: a child that keeps its size takes no share, and the others
/// split the whole leftover.
#[test]
fn a_fill_grows_only_what_can_grow() {
    let l = layout(Direction::Vertical, 0.0, Align::Start, Sizing::Fill);
    let kept = Item {
        size: Size::new(10.0, 20.0),
        growth: Growth::Kept,
    };
    let out = solve_layout(
        rect(0.0, 0.0, 50.0, 100.0),
        &l,
        &[kept, size(10.0, 20.0), size(10.0, 20.0)],
    );
    let heights: Vec<f64> = out.iter().map(|r| r.height()).collect();
    assert_eq!(heights, [20.0, 40.0, 40.0]);
}

/// `TOILE-FEAT-135`: a frame that fits takes the size of its run, its gaps and
/// its padding. A wrapping one keeps its width, and an empty one its own size.
#[test]
fn a_fitted_frame_closes_on_its_children() {
    let own = Size::new(100.0, 300.0);
    let of = |direction, children: &[Item]| {
        let mut l = layout(direction, 10.0, Align::Start, Sizing::Hug);
        l.padding = Padding {
            top: Px::<Board>::new(1.0),
            right: Px::<Board>::new(2.0),
            bottom: Px::<Board>::new(3.0),
            left: Px::<Board>::new(4.0),
        };
        fitted(own, &l, children)
    };
    let two = [size(40.0, 20.0), size(50.0, 30.0)];
    assert_eq!(of(Direction::Horizontal, &two), Size::new(106.0, 34.0));
    assert_eq!(of(Direction::Vertical, &two), Size::new(56.0, 64.0));
    assert_eq!(of(Direction::Wrap, &two), Size::new(100.0, 64.0));
    for direction in [Direction::Horizontal, Direction::Vertical, Direction::Wrap] {
        assert_eq!(of(direction, &[]), own);
    }
}

/// Three boxes in a row, then two in the row below.
fn two_rows() -> [Rect; 5] {
    [
        rect(0.0, 0.0, 20.0, 20.0),
        rect(30.0, 0.0, 20.0, 30.0),
        rect(60.0, 0.0, 20.0, 20.0),
        rect(0.0, 40.0, 20.0, 20.0),
        rect(30.0, 40.0, 20.0, 20.0),
    ]
}

/// `TOILE-FEAT-136`: along one direction the middles decide, and a wrap reads
/// row by row, a box a little lower than its neighbour included.
#[test]
fn the_reading_order_follows_the_direction() {
    let boxes = [
        rect(60.0, 0.0, 20.0, 20.0),
        rect(0.0, 45.0, 20.0, 20.0),
        rect(0.0, 5.0, 20.0, 20.0),
        rect(30.0, 40.0, 20.0, 20.0),
    ];
    assert_eq!(reading_order(Direction::Horizontal, &boxes), [1, 2, 3, 0]);
    assert_eq!(reading_order(Direction::Vertical, &boxes), [0, 2, 3, 1]);
    assert_eq!(reading_order(Direction::Wrap, &boxes), [2, 0, 1, 3]);
    assert_eq!(reading_order(Direction::Wrap, &[]), [0; 0]);
}

/// `TOILE-FEAT-137`: a drop goes before the first box whose middle it has not
/// passed, in the row it lies in.
#[test]
fn a_drop_takes_the_place_the_pointer_shows() {
    let rows = two_rows();
    let slot = |direction, x, y| slot_at(direction, &rows, Point::new(x, y));
    assert_eq!(slot(Direction::Wrap, 5.0, 10.0), 0);
    assert_eq!(slot(Direction::Wrap, 35.0, 10.0), 1);
    assert_eq!(slot(Direction::Wrap, 90.0, 10.0), 3, "past the first row");
    assert_eq!(slot(Direction::Wrap, 5.0, 50.0), 3, "before the second row");
    assert_eq!(slot(Direction::Wrap, 90.0, 500.0), 5);
    let row = &rows[..3];
    assert_eq!(
        slot_at(Direction::Horizontal, row, Point::new(45.0, 900.0)),
        2
    );
    assert_eq!(slot_at(Direction::Vertical, &[], Point::ZERO), 0);
}

/// `TOILE-UI-582`: the bar lies in the gap of the place, as long as its row.
#[test]
fn the_bar_marks_the_gap_of_the_place() {
    let rows = two_rows();
    let frame = rect(-10.0, -10.0, 100.0, 80.0);
    let mut l = layout(Direction::Wrap, 10.0, Align::Start, Sizing::Fixed);
    let bar = |l: &AutoLayout, boxes: &[Rect], slot| {
        let line = slot_bar(frame, l, boxes, slot);
        (line.p0.x, line.p0.y, line.p1.x, line.p1.y)
    };
    assert_eq!(bar(&l, &rows, 0), (-5.0, 0.0, -5.0, 30.0));
    assert_eq!(bar(&l, &rows, 1), (25.0, 0.0, 25.0, 30.0));
    assert_eq!(bar(&l, &rows, 3), (85.0, 0.0, 85.0, 30.0));
    assert_eq!(bar(&l, &rows, 4), (25.0, 40.0, 25.0, 60.0));
    assert_eq!(bar(&l, &[], 0), (-10.0, -10.0, -10.0, 70.0));
    l.direction = Direction::Vertical;
    let column = [rect(0.0, 0.0, 20.0, 20.0), rect(0.0, 30.0, 40.0, 20.0)];
    assert_eq!(bar(&l, &column, 1), (0.0, 25.0, 40.0, 25.0));
    assert_eq!(bar(&l, &column, 2), (0.0, 55.0, 40.0, 55.0));
}
