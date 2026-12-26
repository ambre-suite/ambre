// ambre-toile/src/ui/label.rs
// ============================================================================
// Connector captions (toile-connectors): where a caption sits on a routed
// arrow, how big its box is, and which arrow a click lands on.
//
// A caption is not stored with a position. It rides the arrow's mid-arc point,
// recomputed from the routed path like the path itself is recomputed from the
// endpoints. So moving either shape carries the caption along and writes
// nothing (`TOILE-006`).
//
// Pure geometry -- host-tested, no `cfg(wasm32)`, no GPU.
// ============================================================================

use crate::message::DisplayNode;
use ambre_core::id::{Connector, Id};
use ambre_core::{Board, Px};
use ambre_draw::{BezPath, Point, Rect};
use kurbo::{ParamCurve, ParamCurveArclen, PathSeg};

/// Arc-length accuracy for the mid-point search, in world units. A caption that
/// sits a tenth of a pixel off centre is a caption in the right place.
const ARCLEN_ACCURACY: Px<Board> = Px::<Board>::new(0.1);

/// The caption box, in world units. Fixed rather than text-derived: the box is
/// the wrap width and the click target. Both must be knowable before the font
/// context exists (the editor opens outside the paint pass).
pub const LABEL_W: Px<Board> = Px::<Board>::new(160.0);
/// The height of the caption box, in world units.
pub const LABEL_H: Px<Board> = Px::<Board>::new(24.0);

/// Caption font size in world units, scaled by the camera at paint time like
/// every other body on the board.
pub const LABEL_FONT_SIZE: ambre_core::Px<ambre_core::Doc> =
    ambre_core::Px::<ambre_core::Doc>::new(14.0);

/// The point half-way along `path` by arc length: the caption's anchor. `None`
/// for an empty path. A straight arrow puts it at the midpoint; an elbow or a
/// curve puts it half-way round the bend, which is where a reader looks.
pub fn label_anchor(path: &BezPath) -> Option<Point> {
    let segs: Vec<PathSeg> = path.segments().collect();
    let (first, last) = (segs.first()?, segs.last()?);
    let lens: Vec<f64> = segs
        .iter()
        .map(|s| s.arclen(ARCLEN_ACCURACY.get()))
        .collect();
    let total: f64 = lens.iter().sum();
    if total <= 0.0 || !total.is_finite() {
        // A zero-length path: both endpoints resolved to one point.
        return Some(first.eval(0.0));
    }
    let mut want = total / 2.0;
    for (seg, len) in segs.iter().zip(&lens) {
        if want <= *len {
            return Some(seg.eval(seg.inv_arclen(want, ARCLEN_ACCURACY.get())));
        }
        want -= len;
    }
    Some(last.eval(1.0))
}

/// The caption's world box: the fixed label box centred on the anchor.
pub fn label_rect(path: &BezPath) -> Option<Rect> {
    let c = label_anchor(path)?;
    let (half_w, half_h) = ((LABEL_W / 2.0).get(), (LABEL_H / 2.0).get());
    Some(Rect::new(
        c.x - half_w,
        c.y - half_h,
        c.x + half_w,
        c.y + half_h,
    ))
}

/// The top-most connector `world_pt` lands on: its outline within the pick
/// tolerance, or anywhere inside the caption box of an arrow that carries one.
/// `pick` is the world reach of the screen pick floor (`hit::pick_floor`).
/// Nodes are back-to-front, so the walk runs in reverse.
pub fn connector_at(
    nodes: &[DisplayNode],
    world_pt: Point,
    pick: Px<Board>,
) -> Option<Id<Connector>> {
    nodes
        .iter()
        .rev()
        .filter_map(|n| match n {
            DisplayNode::Connector(c) => Some(c),
            DisplayNode::Element(_) => None,
        })
        .find(|c| {
            let tol = super::hit::stroke_reach(super::hit::stroke_width(&c.style), pick);
            if super::hit::path_outline_distance(&c.path, world_pt) <= tol {
                return true;
            }
            !c.label.is_empty() && label_rect(&c.path).is_some_and(|r| r.contains(world_pt))
        })
        .map(|c| c.id.clone())
}

/// The arrows a marquee covers: those whose half-way point it holds, as it
/// judges an element across its border by the centre (`TOILE-UI-524`).
pub fn connectors_in(nodes: &[DisplayNode], rect: Rect) -> Vec<Id<Connector>> {
    nodes
        .iter()
        .filter_map(|n| match n {
            DisplayNode::Connector(c) => label_anchor(&c.path)
                .is_some_and(|at| rect.contains(at))
                .then(|| c.id.clone()),
            DisplayNode::Element(_) => None,
        })
        .collect()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "label_tests.rs"]
mod tests;
