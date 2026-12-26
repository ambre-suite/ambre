use super::*;
use ambre_core::{Board, Px};

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect::new(x, y, x + w, y + h)
}

fn size(w: f64, h: f64) -> Size {
    Size::new(w, h)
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
    // Intrinsic 20, gap 10, leftover 70 -> +35 each => widths 45.
    // Cross stretched to content height 50.
    let out = solve_layout(frame, &l, &children);
    assert_eq!(
        out,
        vec![rect(0.0, 0.0, 45.0, 50.0), rect(55.0, 0.0, 45.0, 50.0)]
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
    let sizes = [
        Size::new(30.0, 10.0),
        Size::new(30.0, 40.0),
        Size::new(30.0, 90.0),
    ];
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
