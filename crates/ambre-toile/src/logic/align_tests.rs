use super::*;

fn r(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect::new(x, y, x + w, y + h)
}

/// Applying the answer to the input, the way the handler does.
fn moved(boxes: &[Rect], op: AlignOp) -> Vec<Rect> {
    align_deltas(boxes, op)
        .iter()
        .zip(boxes)
        .map(|(d, b)| *b + *d)
        .collect()
}

/// `TOILE-277`: aligning left puts every box on the left edge of the union.
#[test]
fn aligning_left_puts_every_box_on_the_union_edge() {
    let boxes = [r(10.0, 0.0, 20.0, 10.0), r(50.0, 40.0, 5.0, 10.0)];
    let out = moved(&boxes, AlignOp::Left);
    assert_eq!(out[0].x0, 10.0);
    assert_eq!(out[1].x0, 10.0);
    // The other axis is untouched.
    assert_eq!(out[1].y0, 40.0);
}

/// `TOILE-277`: aligning on the horizontal centre puts every box on one
/// centre line, and keeps each width.
#[test]
fn aligning_centers_shares_one_axis_and_keeps_the_widths() {
    let boxes = [r(0.0, 0.0, 100.0, 10.0), r(0.0, 20.0, 10.0, 10.0)];
    let out = moved(&boxes, AlignOp::HCenter);
    assert_eq!(out[0].center().x, out[1].center().x);
    assert_eq!(out[1].width(), 10.0);
}

/// `TOILE-278`: an alignment run a second time leaves every box where the
/// first run put it.
#[test]
fn aligning_is_idempotent() {
    let boxes = [r(10.0, 0.0, 20.0, 10.0), r(50.0, 40.0, 5.0, 10.0)];
    let alignments = [
        AlignOp::Left,
        AlignOp::HCenter,
        AlignOp::Right,
        AlignOp::Top,
        AlignOp::VCenter,
        AlignOp::Bottom,
    ];
    for op in alignments {
        let once = moved(&boxes, op);
        assert_eq!(moved(&once, op), once, "{op:?} moved a box twice");
        // And the pass that changes nothing says so.
        assert!(
            align_deltas(&once, op).iter().all(|d| *d == Vec2::ZERO),
            "{op:?} answered a translation on its second run"
        );
    }
}

/// `TOILE-279`: a distribution equalizes the gaps, and the two extreme boxes
/// keep their place.
#[test]
fn distributing_equalizes_the_gaps_and_pins_the_extremes() {
    // Widths 10, 30, 10 over a span of 100 leaves 50 for two gaps.
    let boxes = [
        r(0.0, 0.0, 10.0, 5.0),
        r(20.0, 0.0, 30.0, 5.0),
        r(90.0, 0.0, 10.0, 5.0),
    ];
    let out = moved(&boxes, AlignOp::DistributeH);
    assert_eq!(out[0].x0, 0.0);
    assert_eq!(out[2].x1, 100.0);
    assert_eq!(out[1].x0 - out[0].x1, out[2].x0 - out[1].x1);
    assert_eq!(out[1].x0, 35.0);
}

/// `TOILE-280`: a distribution orders the boxes by their place on the axis,
/// never by selection order.
#[test]
fn distributing_reads_screen_order_not_selection_order() {
    let boxes = [
        r(90.0, 0.0, 10.0, 5.0),
        r(0.0, 0.0, 10.0, 5.0),
        r(20.0, 0.0, 30.0, 5.0),
    ];
    let out = moved(&boxes, AlignOp::DistributeH);
    // The extremes are the leftmost and rightmost box, whatever the order
    // the selection was built in.
    assert_eq!(out[1].x0, 0.0);
    assert_eq!(out[0].x1, 100.0);
    assert_eq!(out[2].x0, 35.0);
}

/// `TOILE-204`: a vertical distribution leaves every box where it was on the
/// horizontal axis.
#[test]
fn distributing_on_the_vertical_axis_leaves_x_alone() {
    let boxes = [
        r(0.0, 0.0, 10.0, 10.0),
        r(7.0, 20.0, 10.0, 10.0),
        r(3.0, 90.0, 10.0, 10.0),
    ];
    let out = moved(&boxes, AlignOp::DistributeV);
    assert_eq!([out[0].x0, out[1].x0, out[2].x0], [0.0, 7.0, 3.0]);
    assert_eq!(out[1].y0 - out[0].y1, out[2].y0 - out[1].y1);
}

#[test]
fn a_pair_has_nothing_to_distribute() {
    let boxes = [r(0.0, 0.0, 10.0, 10.0), r(90.0, 0.0, 10.0, 10.0)];
    assert!(
        align_deltas(&boxes, AlignOp::DistributeH)
            .iter()
            .all(|d| *d == Vec2::ZERO)
    );
}

#[test]
fn a_lone_box_is_already_aligned() {
    let boxes = [r(4.0, 9.0, 10.0, 10.0)];
    assert_eq!(align_deltas(&boxes, AlignOp::Right), vec![Vec2::ZERO]);
    assert_eq!(align_deltas(&[], AlignOp::Top), Vec::<Vec2>::new());
}

/// `TOILE-279`: boxes that overlap get an even overlap, and the two extreme
/// boxes keep their place.
#[test]
fn overlapping_boxes_get_an_even_overlap_rather_than_a_pushed_extreme() {
    // Three 50-wide boxes over a 60-wide span: the gap is negative.
    let boxes = [
        r(0.0, 0.0, 50.0, 5.0),
        r(5.0, 0.0, 50.0, 5.0),
        r(10.0, 0.0, 50.0, 5.0),
    ];
    let out = moved(&boxes, AlignOp::DistributeH);
    assert_eq!(out[0].x0, 0.0);
    assert_eq!(out[2].x1, 60.0);
    assert_eq!(out[1].x0 - out[0].x1, out[2].x0 - out[1].x1);
}
