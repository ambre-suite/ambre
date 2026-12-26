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

use crate::message::{
    Cap, DisplayConnector, DisplayNode, DisplayViewport, End, NodeId, PathType, ToileCommand,
    WireEdit, ZTarget,
};
use ambre_core::id::{Connector, Element, Id};
use ambre_core::{Board, Flag as _, Px, View};
use ambre_core::{Commands, StaticKey};
use ambre_draw::{BezPath, Point};
use kurbo::ParamCurve;

/// Draw the selected arrows straight.
pub const LINE_STRAIGHT: StaticKey<Commands> = StaticKey::new("toile.arrow.straight");
/// Draw the selected arrows with square bends.
pub const LINE_ELBOW: StaticKey<Commands> = StaticKey::new("toile.arrow.elbow");
/// Draw the selected arrows as curves.
pub const LINE_CURVED: StaticKey<Commands> = StaticKey::new("toile.arrow.curved");
/// Add or take off the arrowhead where the selected arrows start.
pub const HEAD_START: StaticKey<Commands> = StaticKey::new("toile.arrow.head_start");
/// Add or take off the arrowhead where the selected arrows end.
pub const HEAD_END: StaticKey<Commands> = StaticKey::new("toile.arrow.head_end");

/// The three kinds of line, in the order each surface shows them.
pub const LINES: [StaticKey<Commands>; 3] = [LINE_STRAIGHT, LINE_ELBOW, LINE_CURVED];
/// The arrowhead of each end, the start first.
pub const HEADS: [StaticKey<Commands>; 2] = [HEAD_START, HEAD_END];

/// What the lines of the selected arrows share, which each control shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WireLook {
    /// The kind of line, `None` when two arrows differ.
    pub route: Option<PathType>,
    /// An arrowhead when every arrow draws one at its start.
    pub start: Cap,
    /// An arrowhead when every arrow draws one at its end.
    pub end: Cap,
}

impl WireLook {
    /// What the arrows `ids` share, or `None` when the display holds none.
    #[must_use]
    pub fn of(ids: &[Id<Connector>], display: &DisplayViewport) -> Option<Self> {
        ids.iter()
            .filter_map(|id| shown(display, id))
            .map(|c| Self {
                route: Some(c.path_type),
                start: c.arrows.start,
                end: c.arrows.end,
            })
            .reduce(|a, b| Self {
                route: a.route.filter(|_| a.route == b.route),
                start: Cap::from_bool(a.start.as_bool() && b.start.as_bool()),
                end: Cap::from_bool(a.end.as_bool() && b.end.as_bool()),
            })
    }

    /// What the command `id` writes on arrows of this look, or `None` when it
    /// changes no line. A second press on an arrowhead takes it off.
    #[must_use]
    pub fn edit(self, id: StaticKey<Commands>) -> Option<WireEdit> {
        let flip = |cap: Cap| Cap::from_bool(!cap.as_bool());
        Some(match id {
            LINE_STRAIGHT => WireEdit::Route(PathType::Straight),
            LINE_ELBOW => WireEdit::Route(PathType::Elbow),
            LINE_CURVED => WireEdit::Route(PathType::Curved),
            HEAD_START => WireEdit::Cap(End::From, flip(self.start)),
            HEAD_END => WireEdit::Cap(End::To, flip(self.end)),
            _ => return None,
        })
    }

    /// Whether the control of `id` reads pressed over these arrows.
    #[must_use]
    pub fn holds(self, id: StaticKey<Commands>) -> bool {
        match id {
            HEAD_START => self.start == Cap::Arrow,
            HEAD_END => self.end == Cap::Arrow,
            _ => match self.edit(id) {
                Some(WireEdit::Route(route)) => self.route == Some(route),
                _ => false,
            },
        }
    }
}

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
/// element under the pointer, at the place it aims at. `None`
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
    let aim = super::tool::aim(display, world, pick)?;
    Some(ToileCommand::RetargetConnector {
        id: id.clone(),
        endpoint,
        to: aim.to,
        anch: aim.anchor,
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
    shown(display, id).map(|c| &c.path)
}

/// One connector of the current display, if it is there.
pub fn shown<'a>(display: &'a DisplayViewport, id: &Id<Connector>) -> Option<&'a DisplayConnector> {
    display.nodes.iter().find_map(|n| match n {
        DisplayNode::Connector(c) if &c.id == id => Some(c),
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
