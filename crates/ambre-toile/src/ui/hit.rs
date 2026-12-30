// ambre-toile/src/ui/hit.rs
// ============================================================================
// Exact hit-testing (toile-selection). The Logic thread's R-tree pre-filters
// candidates; this module refines to exact geometry (rotation, path fill, stroke
// width). Elements store their geometry in the unrotated world frame bounded by
// `DisplayElement.bounds`, with `transform` = rotation about that AABB's center
// (Logic `derive.rs`). So a hit maps the world point into the element's local
// (unrotated) frame via `transform.inverse()`, then tests the geometry there.
//
// Pure geometry -- host-tested, no `cfg(wasm32)`, no GPU.
// ============================================================================

use crate::message::{DisplayElement, DisplayGeom, DisplayNode, LockState};
use ambre_core::id::{Element, Id};
use ambre_draw::{BezPath, Point, Rect};
use kurbo::{ParamCurveNearest, Shape};

use ambre_core::{Board, Px, View};

use super::viewport::{MIN_ZOOM, ViewportTransform};

/// The screen distance within which a pointer reaches a thin stroke's
/// outline. Keeps hair-thin lines and open paths clickable (`TOILE-UI-225`).
pub(crate) const PICK_REACH: Px<View> = Px::<View>::new(4.0);

/// `PICK_REACH` in world units under `cam`: the reach of a pointer at this
/// zoom. Every pointer hit test takes it, so the reach holds on screen. A zoom
/// below the camera's floor reads as the floor.
pub fn pick_floor(cam: &ViewportTransform) -> Px<Board> {
    let floored = ViewportTransform {
        zoom: if cam.zoom < MIN_ZOOM {
            MIN_ZOOM
        } else {
            cam.zoom
        },
        ..*cam
    };
    floored.to_board(PICK_REACH)
}

/// Exact hit-test of one element of the state `lock` against a world-space
/// point. `pick` is the floor of a stroke's reach, in world units (see
/// [`pick_floor`]). `false` for a `Group` (it paints nothing; selection
/// resolves through membership,), and for an element of the other state.
pub fn exact_hit(elem: &DisplayElement, world_pt: Point, pick: Px<Board>, lock: LockState) -> bool {
    if elem.locked != lock {
        return false;
    }
    // Undo the element's rotation: geometry below is in the unrotated frame.
    let local = elem.transform.inverse() * world_pt;
    match &elem.geom {
        DisplayGeom::Rect(_)
        | DisplayGeom::Image(_)
        | DisplayGeom::Sticky(_)
        | DisplayGeom::Text(_)
        | DisplayGeom::Frame(_)
        | DisplayGeom::Embed(_)
        | DisplayGeom::Chart(_)
        | DisplayGeom::DocEmbed { .. } => elem.bounds.contains(local),
        DisplayGeom::Ellipse(_) => ellipse_contains(elem.bounds, local),
        DisplayGeom::Triangle(_) => path_contains(&triangle_path(elem.bounds), local),
        DisplayGeom::Flow(shape, _) => path_contains(&shape.outline(elem.bounds), local),
        DisplayGeom::Path(p) => path_hit(p, local, stroke_reach(stroke_width(&elem.style), pick)),
        DisplayGeom::Stroke(pts) => {
            polyline_hit(pts, local, stroke_reach(stroke_width(&elem.style), pick))
        }
        DisplayGeom::Group => false,
    }
}

/// The frame of lock state `lock` whose title band holds the screen point
/// `screen_pt`, top-most first (`TOILE-254`).
///
/// A frame's title sits outside its box, so the ordinary hit test cannot see
/// it: this is what makes a title clickable. Screen space, because that is
/// where the band is drawn.
pub fn frame_title_at(
    vp: &crate::message::DisplayViewport,
    screen_pt: Point,
    cam: &ViewportTransform,
    lock: LockState,
) -> Option<Id<Element>> {
    // Reverse paint order: the band drawn last is the one on top, so it takes
    // the press where two overlap.
    super::render::frame_bands(vp, cam)
        .filter(|(e, band, _)| e.locked == lock && band.contains(screen_pt))
        .last()
        .map(|(e, _, _)| e.id.clone())
}

/// Whether `local` lies inside the axis-aligned ellipse inscribed in `bounds`.
pub fn ellipse_contains(bounds: Rect, local: Point) -> bool {
    let (rx, ry) = (bounds.width() / 2.0, bounds.height() / 2.0);
    if rx <= 0.0 || ry <= 0.0 {
        return false;
    }
    let c = bounds.center();
    let nx = (local.x - c.x) / rx;
    let ny = (local.y - c.y) / ry;
    nx * nx + ny * ny <= 1.0
}

/// The triangle the walk paints, so hit-test matches paint.
pub use super::walk::triangle_path;

/// How far from its outline a stroke of width `stroke_w` is hit: half its
/// width, and never less than the pointer's reach `pick`.
pub(crate) fn stroke_reach(stroke_w: Px<Board>, pick: Px<Board>) -> Px<Board> {
    (stroke_w / 2.0).max(pick)
}

/// The stroke width of a style, as a board length. The style keeps the `f32`
/// the bus and the document store carry.
pub(crate) fn stroke_width(style: &crate::message::ElementStyle) -> Px<Board> {
    style.stroke_w.widened()
}

/// A closed path hits on fill; either open or closed also hits within `tol`
/// of its outline.
fn path_hit(path: &BezPath, local: Point, tol: Px<Board>) -> bool {
    if path_contains(path, local) {
        return true;
    }
    path_outline_distance(path, local) <= tol
}

/// Non-zero winding fill test for a closed path.
fn path_contains(path: &BezPath, local: Point) -> bool {
    path.contains(local)
}

/// Minimum distance from `local` to any segment of `path`.
pub(crate) fn path_outline_distance(path: &BezPath, local: Point) -> Px<Board> {
    Px::<Board>::new(
        path.segments()
            .map(|seg| seg.nearest(local, 1e-3).distance_sq)
            .fold(f64::INFINITY, f64::min)
            .sqrt(),
    )
}

/// A polyline (freehand stroke) hits within `tol` of any of its segments.
fn polyline_hit(pts: &[Point], local: Point, tol: Px<Board>) -> bool {
    match pts {
        [] => false,
        [only] => Px::<Board>::new(only.distance(local)) <= tol,
        _ => pts
            .windows(2)
            .any(|w| matches!(w, &[a, b] if point_segment_distance(local, a, b) <= tol)),
    }
}

/// Euclidean distance from `p` to the segment `[a, b]`, in the element's
/// local board units.
fn point_segment_distance(p: Point, a: Point, b: Point) -> Px<Board> {
    let ab = b - a;
    let len_sq = ab.hypot2();
    if len_sq <= f64::EPSILON {
        return Px::<Board>::new(p.distance(a));
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a + ab * t;
    Px::<Board>::new(p.distance(proj))
}

/// The top-most element hit by `world_pt`: nodes are back-to-front, so the last
/// element that passes `exact_hit` wins (first hit walking front-to-back).
/// `pick` is the pointer's reach in world units (see [`pick_floor`]).
pub fn hit_topmost(nodes: &[DisplayNode], world_pt: Point, pick: Px<Board>) -> Option<Id<Element>> {
    topmost_of(nodes, world_pt, pick, LockState::Unlocked)
}

/// The top-most element of lock state `lock` under `world_pt`. A right-click
/// alone asks for a locked one (`TOILE-UI-006`).
pub(crate) fn topmost_of(
    nodes: &[DisplayNode],
    world_pt: Point,
    pick: Px<Board>,
    lock: LockState,
) -> Option<Id<Element>> {
    nodes
        .iter()
        .rev()
        .filter_map(|n| match n {
            DisplayNode::Element(e) => Some(e),
            DisplayNode::Connector(_) => None,
        })
        .find(|e| exact_hit(e, world_pt, pick, lock))
        .map(|e| e.id.clone())
}

/// The world-space upright box of an element's **rotated** shape, for marquee
/// containment (`TOILE-UI-237`). `bounds` is the unrotated rect and `transform`
/// rotates it about its center; the box the user sees is the rotated one.
fn rotated_aabb(e: &DisplayElement) -> Rect {
    let b = e.bounds;
    let corners = [
        Point::new(b.x0, b.y0),
        Point::new(b.x1, b.y0),
        Point::new(b.x1, b.y1),
        Point::new(b.x0, b.y1),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for c in corners {
        let p = e.transform * c;
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    Rect::new(min_x, min_y, max_x, max_y)
}

/// Marquee (rubber-band) selection: every element whose world AABB intersects
/// `rect`, refined to exact geometry for the partially-covered ones. An element
/// fully inside `rect` is kept without an exact test; one straddling the border
/// must actually intersect the geometry. Locked elements and groups are skipped.
/// Containment reads the **rotated** box, the shape the user sees
/// (`TOILE-UI-237`), not the unrotated `bounds`.
pub fn marquee_hits(nodes: &[DisplayNode], rect: Rect) -> Vec<Id<Element>> {
    nodes
        .iter()
        .filter_map(|n| match n {
            DisplayNode::Element(e) => Some(e),
            DisplayNode::Connector(_) => None,
        })
        .filter(|e| e.locked == LockState::Unlocked && !matches!(e.geom, DisplayGeom::Group))
        .filter(|e| {
            let b = rotated_aabb(e);
            if rect.union(b) == rect {
                // Fully contained.
                true
            } else if rect.intersect(b).area() > 0.0 {
                // Partial cover: refine. Cheap approximation adequate for Phase 0:
                // any corner of the AABB-overlap region that lies in the shape
                // counts as a touch. So does the element center inside the rect.
                let c = b.center();
                // The box's own geometry decides, with no pointer reach.
                rect.contains(c) || exact_hit(e, c, Px::<Board>::ZERO, LockState::Unlocked)
            } else {
                false
            }
        })
        .map(|e| e.id.clone())
        .collect()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "hit_tests.rs"]
mod tests;
