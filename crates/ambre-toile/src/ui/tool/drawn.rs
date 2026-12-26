//! The box a drag of the shape tool or of the frame tool lands on.

use crate::message::{DrawnArea, DrawnShape};
use crate::ui::grid::{snap_rect, snap_world};
use ambre_core::{Board, Px};
use ambre_draw::{Point, Rect, Size};

/// The size of a shape a click places, in world units.
pub(super) const CLICK_SHAPE_SIZE: Size = Size::new(120.0, 80.0);

/// The box a drag spans, or `None` while the drag is shorter than `tremble` on
/// either axis: the release then places a default box.
fn dragged_box(start: Point, current: Point, tremble: Px<Board>) -> Option<Rect> {
    let rect = Rect::from_points(start, current).abs();
    (rect.width() >= tremble.get() && rect.height() >= tremble.get()).then_some(rect)
}

/// The box a drag lands on: [`dragged_box`], on the grid when `step` says so.
pub(super) fn landing_box(
    start: Point,
    current: Point,
    step: Option<Px<Board>>,
    tremble: Px<Board>,
) -> Option<Rect> {
    let rect = dragged_box(start, current, tremble)?;
    Some(step.map_or(rect, |step| snap_rect(rect, step)))
}

/// Where a drag lands `shape`, or `None` when it is as short as a click. A line
/// may lie along an axis, so its length alone counts.
pub(super) fn dragged_shape(
    shape: DrawnShape,
    start: Point,
    current: Point,
    step: Option<Px<Board>>,
    tremble: Px<Board>,
) -> Option<DrawnArea> {
    if shape != DrawnShape::Line {
        return landing_box(start, current, step, tremble).map(DrawnArea::upright);
    }
    let [a, b] = [start, current].map(|p| step.map_or(p, |step| snap_world(p, step)));
    (start.distance(current) >= tremble.get() && a != b).then(|| DrawnArea::line(a, b))
}

/// Where a click lands `shape`: a default box from the press, and a level line.
pub(super) fn clicked_shape(shape: DrawnShape, start: Point, step: Option<Px<Board>>) -> DrawnArea {
    let rect = Rect::from_origin_size(start, CLICK_SHAPE_SIZE);
    let rect = step.map_or(rect, |step| snap_rect(rect, step));
    if shape == DrawnShape::Line {
        DrawnArea::line(rect.origin(), Point::new(rect.x1, rect.y0))
    } else {
        DrawnArea::upright(rect)
    }
}

/// What a press shows before it is a drag: the few pixels it travelled.
pub(super) fn pressed_shape(shape: DrawnShape, start: Point, current: Point) -> DrawnArea {
    if shape == DrawnShape::Line {
        DrawnArea::line(start, current)
    } else {
        DrawnArea::upright(Rect::from_points(start, current).abs())
    }
}
