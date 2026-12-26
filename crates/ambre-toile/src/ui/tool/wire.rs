//! Where the end of an arrow lands under the pointer, and what the board shows
//! while the drag lasts (`toile-connectors` section 4). The connector tool and
//! the handle of an arrow share it, so both land on the same place.

use ambre_core::id::{Element, Id};
use ambre_core::{Board, Bounded, Px, UnitFraction, View};
use ambre_draw::{BezPath, Point, Rect};
use kurbo::{ParamCurve as _, ParamCurveNearest as _};

use super::geometry::{element_bounds, element_outline, nearest_anchor};
use crate::logic::connector::{Leaving, route_between};
use crate::message::{Anchor, DisplayViewport, End, Outline, PathType};
use crate::ui::hit::{PICK_REACH, hit_topmost};

/// How far a dot reaches on screen: a release this near lands on it.
const DOT_REACH: Px<View> = Px::<View>::new(14.0);
/// How far the edge between two dots reaches on screen.
const EDGE_REACH: Px<View> = Px::<View>::new(9.0);

/// The dots an arrow holds on to, in the order the board draws them.
const DOTS: [Anchor; 5] = [
    Anchor::Top,
    Anchor::Right,
    Anchor::Bottom,
    Anchor::Left,
    Anchor::Center,
];

/// The kind of arrow a press arms.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ArrowPick {
    /// The kind last picked, as the key of the tool arms it.
    #[default]
    LastUsed,
    /// This kind, which the next arrows take too.
    Kind(PathType),
}

/// What the board shows while an end of an arrow is dragged.
#[derive(Clone, Debug, PartialEq)]
pub struct WireShown {
    /// The line the release would write.
    pub line: BezPath,
    /// The element under the pointer, `None` over empty board.
    pub over: Option<Dots>,
}

/// The element that would take the end: its edge and its dots.
#[derive(Clone, Debug, PartialEq)]
pub struct Dots {
    /// The edge of the element.
    pub edge: BezPath,
    /// The four sides and the centre.
    pub at: [Point; 5],
    /// Where the end lands, which is not a dot on the edge between two.
    pub lands: Point,
}

/// The end of an arrow over an element.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Aim {
    pub(crate) to: Id<Element>,
    pub(crate) anchor: Anchor,
}

/// The element under `world`, and the place on it an end would hold. `pick` is
/// the reach of the pointer at this zoom.
pub(crate) fn aim(display: &DisplayViewport, world: Point, pick: Px<Board>) -> Option<Aim> {
    let to = hit_topmost(&display.nodes, world, pick)?;
    let bounds = element_bounds(display, &to)?;
    let anchor = anchor_under(bounds, element_outline(display, &to).as_ref(), world, pick);
    Some(Aim { to, anchor })
}

/// The place on an element that `p` aims at (`TOILE-UI-557`). A dot within
/// reach comes first, then the exact point of the edge. Elsewhere inside it is
/// the nearest side.
pub(crate) fn anchor_under(
    bounds: Rect,
    outline: Option<&Outline>,
    p: Point,
    pick: Px<Board>,
) -> Anchor {
    let reach = |on_screen: Px<View>| pick.get() * f64::from(on_screen.get() / PICK_REACH.get());
    let near = DOTS
        .into_iter()
        .map(|dot| (dot, dot.point(bounds, outline).distance(p)))
        .min_by(|(_, a), (_, b)| a.total_cmp(b));
    if let Some((dot, distance)) = near
        && distance <= reach(DOT_REACH)
    {
        return dot;
    }
    let on_edge = edge_of(bounds, outline)
        .segments()
        .map(|side| {
            let hit = side.nearest(p, 1e-3);
            (side.eval(hit.t), hit.distance_sq)
        })
        .min_by(|(_, a), (_, b)| a.total_cmp(b));
    let share = |at: f64, from: f64, size: f64| {
        let share = ((at - from) / size).clamp(0.0, 1.0) as f32;
        Bounded::<UnitFraction>::new(share).unwrap_or(Bounded::<UnitFraction>::MIN)
    };
    match on_edge {
        Some((at, distance_sq))
            if distance_sq.sqrt() <= reach(EDGE_REACH)
                && bounds.width() > 0.0
                && bounds.height() > 0.0 =>
        {
            Anchor::Free {
                u: share(at.x, bounds.x0, bounds.width()),
                v: share(at.y, bounds.y0, bounds.height()),
            }
        }
        _ => nearest_anchor(bounds, p),
    }
}

/// The edge of an element: its outline, or its box.
fn edge_of(bounds: Rect, outline: Option<&Outline>) -> BezPath {
    outline.map_or_else(|| kurbo::Shape::to_path(&bounds, 0.1), Outline::edge)
}

/// What the board shows with one end held at `held` and the other at `world`.
/// `not` is an element that takes no end: the source of a new arrow.
pub(crate) fn wire_shown(
    display: &DisplayViewport,
    kind: PathType,
    held: impl Fn(Point) -> Leaving,
    world: Point,
    pick: Px<Board>,
    not: Option<&Id<Element>>,
) -> WireShown {
    let aimed = aim(display, world, pick).filter(|aim| not != Some(&aim.to));
    let over = aimed.as_ref().and_then(|aim| {
        let bounds = element_bounds(display, &aim.to)?;
        let outline = element_outline(display, &aim.to);
        Some(Dots {
            edge: edge_of(bounds, outline.as_ref()),
            at: DOTS.map(|dot| dot.point(bounds, outline.as_ref())),
            lands: aim.anchor.point(bounds, outline.as_ref()),
        })
    });
    let end = over.as_ref().map_or(world, |dots| dots.lands);
    let from = held(end);
    let to = aimed
        .map_or(Anchor::Center, |aim| aim.anchor)
        .leaves(end, from.at);
    WireShown {
        line: route_between(kind, from, to),
        over,
    }
}

/// The end `end` of a drawn line, and the way the line leaves it.
pub(crate) fn leaving(line: &BezPath, end: End) -> Option<Leaving> {
    // A little way along the line from the end, past a bend of no length.
    let along = |seg: kurbo::PathSeg| match end {
        End::From => (seg.eval(0.0), seg.eval(0.01)),
        End::To => (seg.eval(1.0), seg.eval(0.99)),
    };
    let long = |&(at, next): &(Point, Point)| at != next;
    let (at, next) = match end {
        End::From => line.segments().map(along).find(long),
        End::To => line.segments().map(along).filter(long).last(),
    }?;
    Some(Anchor::Center.leaves(at, next))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
