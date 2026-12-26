//! Vector boolean-operation solver (`toile-vector-paths`).
//!
//! Combine the geometry of selected shape / path elements with a boolean rule
//! (union / subtract / intersect / exclude), producing one result path. kurbo
//! (0.13) has **no** path-vs-path boolean ops -- only `PathSeg::intersect_line`
//! -- so this cannot "reuse kurbo booleans" as the spec once claimed. Instead
//! each input `BezPath` is flattened to closed polygon contours and combined via
//! [`i_overlay`], and the polygon result is rebuilt as a line-segment `BezPath`.
//! Curves are lost (the result is a polyline); that is the accepted trade-off of
//! the flatten approach for a whiteboard.
//!
//! This module is **pure and deterministic**: given the same input paths,
//! rule and tolerance it returns a byte-identical result. It runs client-side,
//! off the render frame, within the < 5 ms typical-pair budget.
//!
//! ## Multi-input semantics (pinned; the spec leaves the fold to the solver)
//!
//! Inputs fold **left to right** in the given order, so the accumulator combines
//! with each successive path:
//! - [`BoolOp::Union`] / [`BoolOp::Intersect`] / [`BoolOp::Exclude`]: associative,
//!   so the fold is the natural n-ary union / intersection / symmetric difference.
//! - [`BoolOp::Subtract`]: the first element is the subject; every later element is
//!   removed from it. `((a - b) - c)` equals `a - (b union c)`, so folding difference
//!   left to right matches "subject minus the union of the rest".
//!
//! Fills use the non-zero rule, matching how shapes are painted.

use ambre_core::{Board, Px};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use kurbo::{BezPath, PathEl, Point};

use crate::logic::command::BoolOp;

/// One flattened polygon contour: a closed ring of points.
type Contour = Vec<[f64; 2]>;
/// A shape is a list of contours (outer boundary plus any holes).
type Shape = Vec<Contour>;

/// How far a flattened polyline may stray from the curve it replaces. Finite
/// and positive: kurbo derives the segment count from it, so a zero, negative
/// or NaN tolerance asks for an unbounded number of points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlattenTol(Px<Board>);

impl FlattenTol {
    /// `None` unless `tol` is finite and positive.
    pub fn new(tol: Px<Board>) -> Option<Self> {
        (tol.is_finite() && tol > Px::<Board>::ZERO).then_some(Self(tol))
    }

    /// The tolerance, a board length.
    pub fn get(self) -> Px<Board> {
        self.0
    }
}

/// Flatten tolerance for turning curves into polylines before the boolean
/// runs. Sub-pixel at typical board zoom, and small enough that the result
/// tracks the source outline. It is large enough to keep the contour point
/// count, and so the solve cost, bounded.
pub const FLATTEN_TOL: FlattenTol = FlattenTol(Px::<Board>::new(0.25));

/// Combine world-space `paths` with a boolean `op`. Each path is flattened to
/// closed contours at `tol`, then the paths fold left to right via [`i_overlay`].
/// The result is rebuilt as a line-segment [`BezPath`]. Returns an empty path
/// when fewer than two paths are given or the geometry fully cancels (the caller
/// treats an empty result as a no-op). Deterministic.
pub fn boolean_op(op: BoolOp, paths: &[BezPath], tol: FlattenTol) -> BezPath {
    let Some((first, rest)) = paths.split_first().filter(|(_, rest)| !rest.is_empty()) else {
        return BezPath::new();
    };
    let rule = overlay_rule(op);

    // Seed the accumulator with the first path's contours, then fold each
    // remaining path into it. `overlay` returns `Shapes` (a `Vec<Shape>`), which
    // is itself a valid subject for the next step.
    let mut acc: Vec<Shape> = vec![flatten_to_contours(first, tol)];
    for path in rest {
        let clip = flatten_to_contours(path, tol);
        acc = acc.overlay(&clip, rule, FillRule::NonZero);
    }

    shapes_to_bezpath(&acc)
}

/// Whether `path` bounds an area: each of its subpaths ends where it starts.
/// A line and an unfinished pen path do not, so no combinator takes one
/// (`TOILE-FEAT-035`).
pub fn is_closed(path: &BezPath) -> bool {
    let mut start = None;
    let mut at = None;
    for el in path.iter() {
        match el {
            PathEl::MoveTo(p) => {
                if start != at {
                    return false;
                }
                (start, at) = (Some(p), Some(p));
            }
            PathEl::ClosePath => at = start,
            _ => at = el.end_point(),
        }
    }
    start.is_some() && start == at
}

fn overlay_rule(op: BoolOp) -> OverlayRule {
    match op {
        BoolOp::Union => OverlayRule::Union,
        BoolOp::Subtract => OverlayRule::Difference,
        BoolOp::Intersect => OverlayRule::Intersect,
        BoolOp::Exclude => OverlayRule::Xor,
    }
}

/// Flatten a `BezPath` into closed polygon contours. Curves become line segments
/// at `tol`; each subpath becomes one contour. i_overlay auto-closes contours, so
/// open subpaths are combined as if closed (a whiteboard boolean over an open
/// path treats it as its filled region,).
fn flatten_to_contours(path: &BezPath, tol: FlattenTol) -> Shape {
    let mut contours: Shape = Vec::new();
    let mut current: Contour = Vec::new();
    let push = |current: &mut Contour, contours: &mut Shape| {
        if current.len() >= 3 {
            contours.push(std::mem::take(current));
        } else {
            current.clear();
        }
    };
    kurbo::flatten(path.iter(), tol.get().get(), |el| match el {
        PathEl::MoveTo(p) => {
            push(&mut current, &mut contours);
            current.push([p.x, p.y]);
        }
        PathEl::LineTo(p) => current.push([p.x, p.y]),
        PathEl::ClosePath => push(&mut current, &mut contours),
        // `flatten` only yields MoveTo / LineTo / ClosePath.
        _ => {}
    });
    push(&mut current, &mut contours);
    contours
}

/// Rebuild an i_overlay result (`Vec<Shape>`) into a single [`BezPath`]: one
/// closed subpath per contour, across every shape. Deterministic in the order
/// i_overlay returns.
fn shapes_to_bezpath(shapes: &[Shape]) -> BezPath {
    let mut out = BezPath::new();
    for shape in shapes {
        for contour in shape {
            let mut pts = contour.iter();
            let Some(first) = pts.next() else {
                continue;
            };
            out.move_to(Point::new(first[0], first[1]));
            for p in pts {
                out.line_to(Point::new(p[0], p[1]));
            }
            out.close_path();
        }
    }
    out
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "boolean_tests.rs"]
mod tests;
