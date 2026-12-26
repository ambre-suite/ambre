// ambre-toile/src/ui/arrow.rs
// ============================================================================
// Selecting an arrow (toile-connectors, toile-selection). An arrow is not an
// element: it has no box, no rotation and no body. So the selected arrows are a
// list of their own, beside the selected elements.
//
// What lives here is the geometry a selected arrow needs. That is where its two
// endpoint handles sit, which one a press grabs, and what a release over a shape
// means. It is kept pure so the host tier can run it.
// ============================================================================

use crate::message::{DisplayNode, DisplayViewport, End, NodeId, ToileCommand, ZTarget};
use ambre_core::id::{Connector, Element, Id};
use ambre_core::{Board, Px, View};
use ambre_core::{Commands, StaticKey};
use ambre_draw::{BezPath, Point};
use kurbo::ParamCurve;

/// Endpoint handle radius in screen pixels. The grab tolerance is this radius
/// taken back into world units, so a handle stays equally easy to hit at every
/// zoom.
pub const HANDLE_R: Px<View> = Px::<View>::new(5.0);

/// The two ends of a routed arrow in world space: where it starts, where it
/// ends. `None` for an empty path.
pub fn endpoints(path: &BezPath) -> Option<(Point, Point)> {
    let mut segs = path.segments();
    let first = segs.next()?;
    let last = path.segments().last().unwrap_or(first);
    Some((first.eval(0.0), last.eval(1.0)))
}

/// Which endpoint handle `world` grabs, within `tol` world units. The nearer
/// handle wins when both are in range, so a zero-length arrow still answers.
pub fn handle_at(path: &BezPath, world: Point, tol: Px<Board>) -> Option<End> {
    let (from, to) = endpoints(path)?;
    let (df, dt) = (from.distance(world), to.distance(world));
    if Px::<Board>::new(df.min(dt)) > tol {
        return None;
    }
    Some(if df <= dt { End::From } else { End::To })
}

/// The command a re-aim release produces: the dragged endpoint moves to the
/// element under the pointer, anchored on that element's nearest side. `None`
/// when the release lands on empty board or on an element the display has
/// dropped. A re-aim needs somewhere to land, and a dropped endpoint would
/// dangle the arrow the user was repairing.
pub fn retarget_on_release(
    id: &Id<Connector>,
    endpoint: End,
    display: &DisplayViewport,
    world: Point,
    pick: Px<Board>,
) -> Option<ToileCommand> {
    let to = super::hit::hit_topmost(&display.nodes, world, pick)?;
    let bounds = super::tool::element_bounds(display, &to)?;
    Some(ToileCommand::RetargetConnector {
        id: id.clone(),
        endpoint,
        to,
        anch: super::tool::nearest_anchor(bounds, world),
    })
}

/// What a board command means when the selection holds arrows alone. An arrow
/// is not an element, so most entries mean nothing on it. It cannot be grouped,
/// locked, reacted to, put in a frame, or copied (its two endpoints would not
/// travel with it). What is left is the four the story names, minus the restyle
/// the inspector drives through its own path.
pub fn arrow_command_for(id: StaticKey<Commands>, arrows: &[Id<Connector>]) -> Vec<ToileCommand> {
    use super::menu::{BACKWARD, BRING_FRONT, DELETE, FORWARD, SEND_BACK};
    let nodes = || nodes_of(&[], arrows);
    let reorder = |to| vec![ToileCommand::ReorderAll { nodes: nodes(), to }];
    match id {
        DELETE => vec![ToileCommand::DeleteNodes { nodes: nodes() }],
        BRING_FRONT => reorder(ZTarget::Front),
        SEND_BACK => reorder(ZTarget::Back),
        FORWARD => reorder(ZTarget::Forward),
        BACKWARD => reorder(ZTarget::Backward),
        _ => Vec::new(),
    }
}

/// The arrow a selection holds with nothing else: it alone wears its end
/// handles and re-aims (`TOILE-UI-351`).
pub fn lone<'a>(
    selection: &[Id<Element>],
    arrows: &'a [Id<Connector>],
) -> Option<&'a Id<Connector>> {
    match (selection, arrows) {
        ([], [only]) => Some(only),
        _ => None,
    }
}

/// A selection as nodes, its elements before its arrows.
pub fn nodes_of(elements: &[Id<Element>], arrows: &[Id<Connector>]) -> Vec<NodeId> {
    let mut nodes = Vec::new();
    for id in elements {
        nodes.push(NodeId::Element(id.clone()));
    }
    for id in arrows {
        nodes.push(NodeId::Connector(id.clone()));
    }
    nodes
}

/// Put the selected arrows in a delete or a paint-order move resolved for the
/// selected elements, so the two go in one undo item. Any other command speaks
/// of elements alone (`TOILE-UI-525`).
pub fn with_arrows(cmd: ToileCommand, arrows: &[Id<Connector>]) -> ToileCommand {
    match cmd {
        ToileCommand::DeleteElements { ids } if !arrows.is_empty() => ToileCommand::DeleteNodes {
            nodes: nodes_of(&ids, arrows),
        },
        ToileCommand::ReorderAll { mut nodes, to } => {
            nodes.extend(nodes_of(&[], arrows));
            ToileCommand::ReorderAll { nodes, to }
        }
        other => other,
    }
}

/// The routed path of one connector in the current display, if it is there.
pub fn path_of<'a>(display: &'a DisplayViewport, id: &Id<Connector>) -> Option<&'a BezPath> {
    display.nodes.iter().find_map(|n| match n {
        DisplayNode::Connector(c) if &c.id == id => Some(&c.path),
        _ => None,
    })
}

/// Whether an element id is still in the culled display. A selected arrow whose
/// endpoint left the board is answered by [`path_of`] instead: the deriver drops
/// the whole connector.
pub fn holds_element(display: &DisplayViewport, id: &Id<Element>) -> bool {
    display
        .nodes
        .iter()
        .any(|n| matches!(n, DisplayNode::Element(e) if &e.id == id))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "arrow_tests.rs"]
mod tests;
