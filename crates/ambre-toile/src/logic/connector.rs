//! Connector geometry. A connector references a source and target [`Id<Element>`]
//! plus an [`Anchor`] on each. Its path is **pure client compute**, recomputed
//! at derivation from the current element bounds, never a CRDT mutation on
//! element move. This keeps drags to a single register write and makes
//! connectors free of merge conflicts.

use ambre_core::hash::HashMap;

use kurbo::{BezPath, Point, Rect, Vec2};

use ambre_core::id::{self, Element, Id};

use crate::logic::document::values::{Anchor, EndCaps, PathType};
use crate::message::Outline;

/// A resolved connector, materialized from its CRDT `LoroMap` for routing.
#[derive(Clone, Debug, PartialEq)]
pub struct Connector {
    pub id: Id<id::Connector>,
    pub from: Id<Element>,
    pub from_anch: Anchor,
    pub to: Id<Element>,
    pub to_anch: Anchor,
    pub path_type: PathType,
    pub arrows: EndCaps,
}

/// Where the elements of a board stand: the box of each, and the outline of
/// each whose sides are not the sides of that box.
#[derive(Clone, Copy)]
pub struct Standing<'a> {
    pub bounds: &'a HashMap<Id<Element>, Rect>,
    pub outlines: &'a HashMap<Id<Element>, Outline>,
}

impl Connector {
    /// The two points this connector joins, each on the outline of its element
    /// (`TOILE-370`). `None` when an endpoint element was deleted. The
    /// connector is then dropped from the `DisplayViewport` and, if the
    /// deletion was local, garbage-collected.
    pub fn ends(&self, at: Standing<'_>) -> Option<[Point; 2]> {
        let end = |id: &Id<Element>, anchor: Anchor| {
            Some(anchor.point(*at.bounds.get(id)?, at.outlines.get(id)))
        };
        Some([
            end(&self.from, self.from_anch)?,
            end(&self.to, self.to_anch)?,
        ])
    }

    /// Route between the two points of [`ends`](Self::ends).
    pub fn route(&self, [a, b]: [Point; 2]) -> BezPath {
        route_between(
            self.path_type,
            self.from_anch.leaves(a, b),
            self.to_anch.leaves(b, a),
        )
    }

    /// A box the routed path never leaves, without routing it: the endpoints,
    /// and for a curve its two control points too.
    pub fn hull(&self, [a, b]: [Point; 2]) -> Rect {
        let ends = Rect::from_points(a, b);
        match self.path_type {
            // The elbow's two breaks sit on the endpoints' own coordinates.
            PathType::Straight | PathType::Elbow => ends,
            PathType::Curved => {
                let [c1, c2] =
                    control_points(self.from_anch.leaves(a, b), self.to_anch.leaves(b, a));
                ends.union_pt(c1).union_pt(c2)
            }
        }
    }
}

/// Whether a routed outline enters `r`. The box of a diagonal arrow can meet a
/// frame its line never crosses, so the cull asks this once the box has.
pub fn outline_meets(path: &BezPath, r: Rect) -> bool {
    let mut from: Option<Point> = None;
    let mut hit = false;
    // A quarter of a world unit: a curve flattened that finely strays from
    // its outline by less than any stroke paints.
    kurbo::flatten(path.iter(), 0.25, |el| {
        if hit {
            return;
        }
        match el {
            kurbo::PathEl::MoveTo(p) => {
                hit = r.contains(p);
                from = Some(p);
            }
            kurbo::PathEl::LineTo(p) => {
                if let Some(a) = from {
                    hit = segment_meets(a, p, r);
                }
                from = Some(p);
            }
            _ => {}
        }
    });
    hit
}

/// Whether the segment `a`-`b` enters `r`: Liang-Barsky clipping, which keeps
/// the part of the segment inside each of the four half-planes in turn.
fn segment_meets(a: Point, b: Point, r: Rect) -> bool {
    let d = b - a;
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [
        (-d.x, a.x - r.x0),
        (d.x, r.x1 - a.x),
        (-d.y, a.y - r.y0),
        (d.y, r.y1 - a.y),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return false; // parallel to this edge, and outside it
            }
            continue;
        }
        let t = q / p;
        if p < 0.0 {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
        if t0 > t1 {
            return false;
        }
    }
    true
}

/// One end of a line: where it stands, and the way the line leaves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaving {
    /// The end, on the board.
    pub at: Point,
    /// The way out of the element, along one axis.
    pub way: Vec2,
}

/// The line of kind `kind` between two ends. A preview calls it too, so the
/// line a drag shows is the one the release writes.
#[must_use]
pub fn route_between(kind: PathType, from: Leaving, to: Leaving) -> BezPath {
    let mut path = BezPath::new();
    path.move_to(from.at);
    match kind {
        PathType::Straight => path.line_to(to.at),
        PathType::Elbow => {
            for bend in bends(from, to) {
                path.line_to(bend);
            }
            path.line_to(to.at);
        }
        PathType::Curved => {
            let [c1, c2] = control_points(from, to);
            path.curve_to(c1, c2, to.at);
        }
    }
    path
}

/// The two bends of an elbow. The line leaves each end along its own axis. Two
/// ends on one axis meet half-way, and two ends on crossed axes meet at one
/// corner, which is then both bends.
fn bends(from: Leaving, to: Leaving) -> [Point; 2] {
    let (a, b) = (from.at, to.at);
    match (from.way.y == 0.0, to.way.y == 0.0) {
        (true, true) => {
            let x = (a.x + b.x) / 2.0;
            [Point::new(x, a.y), Point::new(x, b.y)]
        }
        (false, false) => {
            let y = (a.y + b.y) / 2.0;
            [Point::new(a.x, y), Point::new(b.x, y)]
        }
        (true, false) => [Point::new(b.x, a.y); 2],
        (false, true) => [Point::new(a.x, b.y); 2],
    }
}

/// The curve's two control points: each end pushed out along its way by a
/// third of the distance between them. A cubic stays inside the hull of its
/// ends and these.
fn control_points(from: Leaving, to: Leaving) -> [Point; 2] {
    let reach = ((to.at - from.at).hypot() / 3.0).max(1.0);
    [from.at + from.way * reach, to.at + to.way * reach]
}

impl Anchor {
    /// The end of a line at this anchor, which stands `at` and runs `toward`
    /// the other end. A side points out of itself, and a free point out of the
    /// side it is nearest. The centre has no side, so it takes the axis on
    /// which the other end is farther.
    #[must_use]
    pub fn leaves(self, at: Point, toward: Point) -> Leaving {
        let (up, down) = (Vec2::new(0.0, -1.0), Vec2::new(0.0, 1.0));
        let (left, right) = (Vec2::new(-1.0, 0.0), Vec2::new(1.0, 0.0));
        let way = match self {
            Self::Top => up,
            Self::Bottom => down,
            Self::Left => left,
            Self::Right => right,
            Self::Center => {
                let to = toward - at;
                match (to.x.abs() >= to.y.abs(), to.x < 0.0, to.y < 0.0) {
                    (true, true, _) => left,
                    (true, false, _) => right,
                    (false, _, true) => up,
                    (false, _, false) => down,
                }
            }
            Self::Free { u, v } => {
                let (u, v) = (f64::from(u.get()), f64::from(v.get()));
                [(u, left), (1.0 - u, right), (v, up), (1.0 - v, down)]
                    .into_iter()
                    .min_by(|(a, _), (b, _)| a.total_cmp(b))
                    .map_or(right, |(_, way)| way)
            }
        };
        Leaving { at, way }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "connector_tests.rs"]
mod tests;
