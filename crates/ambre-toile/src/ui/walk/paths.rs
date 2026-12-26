//! The paths the board strokes and fills for each shape.

use super::*;
use crate::message::{DrawnArea, DrawnShape, ROUNDED_CORNER};
use ambre_core::{Board, Px};
use kurbo::{PathSeg, Vec2};

/// A closed rectangle as a path (so it maps through the active transform and
/// honors element rotation, unlike the axis-aligned `fill_rect` fast path).
pub(crate) fn rect_path(b: Rect) -> BezPath {
    let mut p = BezPath::with_capacity(5);
    p.move_to((b.x0, b.y0));
    p.line_to((b.x1, b.y0));
    p.line_to((b.x1, b.y1));
    p.line_to((b.x0, b.y1));
    p.close_path();
    p
}

/// The control-point distance of a cubic quarter circle, as a share of r.
pub(super) const KAPPA: f64 = 0.552_284_749_830_793_4;

/// The widest radius four cubics draw within 0.1 of the true ellipse. Their
/// error is 0.027 % of the radius.
pub(super) const ELLIPSE_FOUR_CUBICS_MAX_R: f64 = 370.0;

/// The outline of a shape the user draws, as the board will paint it.
pub(crate) fn drawn_path(shape: DrawnShape, area: DrawnArea) -> BezPath {
    let b = area.rect;
    let mut path = match shape {
        DrawnShape::Rectangle => rect_path(b),
        DrawnShape::Rounded => roundrect_path(b, f64::from(ROUNDED_CORNER.get())),
        DrawnShape::Ellipse => ellipse_path(b),
        DrawnShape::Triangle => super::triangle_path(b),
        DrawnShape::Flow(flow) => flow.drawing(b),
        DrawnShape::Line => {
            let mut p = BezPath::with_capacity(2);
            p.move_to((b.x0, b.y0));
            p.line_to((b.x1, b.y1));
            p
        }
    };
    if area.turn != ambre_core::Radians::ZERO {
        path.apply_affine(kurbo::Affine::rotate_about(area.turn.get(), b.center()));
    }
    path
}

/// An axis-aligned ellipse inscribed in `b`, as a path.
///
/// Up to `ELLIPSE_FOUR_CUBICS_MAX_R`, four cubics are written directly. kurbo
/// pays a `sincos` per arc, the largest cost of a busy board (`CANVAS-005`).
pub(crate) fn ellipse_path(b: Rect) -> BezPath {
    let c = b.center();
    let (rx, ry) = (b.width().abs() / 2.0, b.height().abs() / 2.0);
    if rx.max(ry) > ELLIPSE_FOUR_CUBICS_MAX_R {
        let ell = kurbo::Ellipse::new(c, (rx, ry), 0.0);
        let mut p = BezPath::new();
        p.extend(kurbo::Shape::path_elements(&ell, 0.1));
        return p;
    }
    let (kx, ky) = (rx * KAPPA, ry * KAPPA);
    let mut p = BezPath::with_capacity(6);
    p.move_to((c.x + rx, c.y));
    p.curve_to((c.x + rx, c.y + ky), (c.x + kx, c.y + ry), (c.x, c.y + ry));
    p.curve_to((c.x - kx, c.y + ry), (c.x - rx, c.y + ky), (c.x - rx, c.y));
    p.curve_to((c.x - rx, c.y - ky), (c.x - kx, c.y - ry), (c.x, c.y - ry));
    p.curve_to((c.x + kx, c.y - ry), (c.x + rx, c.y - ky), (c.x + rx, c.y));
    p.close_path();
    p
}

/// A rounded rectangle inscribed in `b`, as a path. Used for the
/// sticky-note card and its shadow; with `radius = 0` (the sticky default) it is
/// a plain rectangle. The radius is clamped to half the shorter side so a tiny
/// card stays a valid shape.
///
/// Each corner is one cubic quarter-arc, written directly. kurbo's arcs cost a
/// `sincos` per corner even at radius zero, which was half of a busy board's
/// frame (`CANVAS-005`).
pub(crate) fn roundrect_path(b: Rect, radius: f64) -> BezPath {
    let mut p = BezPath::with_capacity(10);
    roundrect_into(&mut p, b, radius);
    p
}

/// [`roundrect_path`] written into `p` in place of what it held. A walk that draws many such
/// paths in a row so reuses one allocation: the six layers of a note shadow.
pub(crate) fn roundrect_into(p: &mut BezPath, b: Rect, radius: f64) {
    p.truncate(0);
    let r = radius.min(b.width() / 2.0).min(b.height() / 2.0).max(0.0);
    let (x0, y0, x1, y1) = (b.x0, b.y0, b.x1, b.y1);
    if r <= 0.0 {
        p.move_to((x0, y0));
        p.line_to((x1, y0));
        p.line_to((x1, y1));
        p.line_to((x0, y1));
        p.close_path();
        return;
    }
    let k = r * (1.0 - KAPPA);
    p.move_to((x0 + r, y0));
    p.line_to((x1 - r, y0));
    p.curve_to((x1 - k, y0), (x1, y0 + k), (x1, y0 + r));
    p.line_to((x1, y1 - r));
    p.curve_to((x1, y1 - k), (x1 - k, y1), (x1 - r, y1));
    p.line_to((x0 + r, y1));
    p.curve_to((x0 + k, y1), (x0, y1 - k), (x0, y1 - r));
    p.line_to((x0, y0 + r));
    p.curve_to((x0, y0 + k), (x0 + k, y0), (x0 + r, y0));
    p.close_path();
}

/// A freehand-stroke polyline as an open path.
pub(crate) fn polyline_path(pts: &[Point]) -> BezPath {
    let mut p = BezPath::new();
    let mut it = pts.iter();
    if let Some(first) = it.next() {
        p.move_to(*first);
        for pt in it {
            p.line_to(*pt);
        }
    }
    p
}

/// The length and the base width of an arrow head, in stroke widths: the
/// marker of the mockup.
const HEAD_SPAN: f64 = 7.0;

/// The part of an arrow head that runs past the end it marks. The tip of the
/// mockup's marker sits a fifth of the head past the end of the line. So the
/// line ends inside the head, where the head is wider than the line.
const HEAD_OVERRUN: f64 = 0.2;

/// The head at the end of `seg`, for a line `width` wide: a triangle that
/// points along the segment as it arrives. `None` for a segment of no length,
/// which points nowhere.
pub(crate) fn arrow_head(seg: PathSeg, width: Px<Board>) -> Option<BezPath> {
    let width = width.get();
    let (end, back) = match seg {
        PathSeg::Line(l) => (l.p1, [l.p0, l.p0, l.p0]),
        PathSeg::Quad(q) => (q.p2, [q.p1, q.p0, q.p0]),
        PathSeg::Cubic(c) => (c.p3, [c.p2, c.p1, c.p0]),
    };
    // The direction of arrival: from the nearest control point apart from
    // the end, as a curve may sit its last control point on its end.
    let from = back.into_iter().find(|p| *p != end)?;
    let along = (end - from).normalize();
    let across = Vec2::new(-along.y, along.x) * (HEAD_SPAN * width / 2.0);
    let tip = end + along * (HEAD_SPAN * width * HEAD_OVERRUN);
    let base = tip - along * (HEAD_SPAN * width);
    let mut head = BezPath::with_capacity(4);
    head.move_to(tip);
    head.line_to(base + across);
    head.line_to(base - across);
    head.close_path();
    Some(head)
}
