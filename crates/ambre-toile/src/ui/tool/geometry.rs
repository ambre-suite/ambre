//! The geometry the tools share: selection bounds, handles, resize and
//! rotation maths, and the group a click targets.

use ambre_core::id::{Connector, Element, Id};
use ambre_core::{Board, Px, StoredBoard};
use ambre_draw::{Affine, BezPath, Point, Rect};

use super::{EDGE_GRAB, HANDLE_PICK, Handle, PenNode, ROTATE_OFFSET, SelectOutcome, ToolOutcome};
use crate::message::{
    Anchor, DisplayElement, DisplayGeom, DisplayNode, DisplayViewport, Placed, StrokePoint,
};
use crate::ui::hit::hit_topmost;
use crate::ui::viewport::ViewportTransform;

/// Map a `SelectOutcome` into the unified `ToolOutcome`. The marquee rectangle is
/// surfaced through [`ToolMachine::preview`], not as an outcome.
pub(super) fn map_select(out: SelectOutcome) -> ToolOutcome {
    match out {
        SelectOutcome::None | SelectOutcome::Marquee(_) => ToolOutcome::None,
        SelectOutcome::SelectionChanged(ids) => ToolOutcome::SelectionChanged(ids),
        SelectOutcome::Command(cmd) => ToolOutcome::Command(cmd),
    }
}

/// A world point as a full-pressure stroke sample.
pub(super) fn stroke_point(world: Point) -> StrokePoint {
    StrokePoint::full_pressure(
        Px::<StoredBoard>::new(world.x as f32),
        Px::<StoredBoard>::new(world.y as f32),
    )
}

/// Default freehand style: a solid line, no fill, and no colour of its own.
/// Each screen paints it in the ink of the ground it shows (`TOILE-UI-446`).
/// One board shows a theme ground in the theme of each viewer, so no stored
/// colour reads for all of them.
pub(super) fn draw_style() -> crate::message::ElementStyle {
    crate::message::ElementStyle {
        fill: None,
        stroke: None,
        stroke_w: Px::<StoredBoard>::new(2.0),
        ..Default::default()
    }
}

/// World AABB of a single element (`None` if not in the current viewport).
pub(crate) fn element_bounds(display: &DisplayViewport, id: &Id<Element>) -> Option<Rect> {
    selection_bounds(std::slice::from_ref(id), display)
}

/// Whether `id` names a group node in the current display (its geometry is the
/// derived member union; it paints nothing,).
pub(crate) fn is_group(id: &Id<Element>, display: &DisplayViewport) -> bool {
    display.nodes.iter().any(|n| {
        matches!(n, DisplayNode::Element(e) if &e.id == id
            && matches!(e.geom, DisplayGeom::Group))
    })
}

/// Resolve a raw hit element to the selection target under the current group
/// `scope`. Walk the enclosing-group chain from the hit upward:
/// - no scope -> the top-most enclosing group (the whole group selects/transforms
///   as one), or the element itself if it is ungrouped.
/// - inside a scope `s` -> the chain member one level below `s`, so a scoped
///   click selects a member or an immediate sub-group. A click outside the
///   scope falls back to the top-most group.
pub(crate) fn resolve_group_target(
    hit: Id<Element>,
    display: &DisplayViewport,
    scope: Option<&Id<Element>>,
) -> Id<Element> {
    let chain = group_chain(&hit, display);
    // `chain` starts with `hit`, so every lookup below finds an entry. The
    // fallback is never taken.
    let picked = match scope.and_then(|s| chain.iter().position(|c| c == s)) {
        Some(pos) => chain.get(pos.saturating_sub(1)),
        // Clicked outside the entered scope: select the whole top-most group.
        None => chain.last(),
    };
    picked.cloned().unwrap_or(hit)
}

/// What a right-click on the locked element `hit` selects: the outermost
/// locked element that holds it (`TOILE-UI-535`). An unlocked group around it
/// is left out, as its menu would offer no Unlock.
pub(crate) fn locked_target(hit: Id<Element>, display: &DisplayViewport) -> Id<Element> {
    let locked: ambre_core::hash::HashSet<&Id<Element>> = display
        .nodes
        .iter()
        .filter_map(|n| match n {
            DisplayNode::Element(e) if e.locked.is_locked() => Some(&e.id),
            _ => None,
        })
        .collect();
    let mut chain = group_chain(&hit, display);
    chain.retain(|id| locked.contains(id));
    chain.pop().unwrap_or(hit)
}

/// `hit`, then each group around it, the innermost first.
fn group_chain(hit: &Id<Element>, display: &DisplayViewport) -> Vec<Id<Element>> {
    // The group of each element, read once. A peer writes the nesting, and
    // nothing bounds its depth. So each step of the walk costs one lookup,
    // never a scan of the display or of the chain (`TOILE-306`).
    let group_of: ambre_core::hash::HashMap<&Id<Element>, &Id<Element>> = display
        .nodes
        .iter()
        .filter_map(|n| match n {
            DisplayNode::Element(e) => e.group.as_ref().map(|g| (&e.id, g)),
            _ => None,
        })
        .collect();
    let mut chain = vec![hit.clone()];
    let mut seen: ambre_core::hash::HashSet<Id<Element>> = ambre_core::hash::HashSet::default();
    seen.insert(hit.clone());
    let mut cur = hit.clone();
    // A peer can write a group into its own subtree. The walk stops at the
    // first group already in the chain, so a cycle ends it (`TOILE-UI-398`).
    while let Some(g) = group_of.get(&cur).map(|g| (*g).clone()) {
        if !seen.insert(g.clone()) {
            break;
        }
        chain.push(g.clone());
        cur = g;
    }
    chain
}

/// The world point of an anchor on an element's AABB.
pub(super) fn anchor_point(b: Rect, a: Anchor) -> Point {
    let c = b.center();
    match a {
        Anchor::Top => Point::new(c.x, b.y0),
        Anchor::Bottom => Point::new(c.x, b.y1),
        Anchor::Left => Point::new(b.x0, c.y),
        Anchor::Right => Point::new(b.x1, c.y),
        Anchor::Center => c,
        Anchor::Free { u, v } => Point::new(
            u.along(Px::<Board>::new(b.x0), Px::<Board>::new(b.x1))
                .get(),
            v.along(Px::<Board>::new(b.y0), Px::<Board>::new(b.y1))
                .get(),
        ),
    }
}

/// The cardinal anchor of `b` closest to world point `p`.
pub(crate) fn nearest_anchor(b: Rect, p: Point) -> Anchor {
    [Anchor::Top, Anchor::Bottom, Anchor::Left, Anchor::Right]
        .into_iter()
        .min_by(|a1, a2| {
            anchor_point(b, *a1)
                .distance(p)
                .total_cmp(&anchor_point(b, *a2).distance(p))
        })
        .unwrap_or(Anchor::Center)
}

/// Build a `BezPath` from pen nodes: a cubic segment when either endpoint has a
/// control handle, a straight line otherwise.
pub(super) fn pen_bezpath(nodes: &[PenNode]) -> BezPath {
    let mut p = BezPath::new();
    let Some(first) = nodes.first() else {
        return p;
    };
    p.move_to(first.pt);
    for (a, b) in nodes.iter().zip(nodes.iter().skip(1)) {
        if a.out.is_none() && b.out.is_none() {
            p.line_to(b.pt);
        } else {
            p.curve_to(a.out.unwrap_or(a.pt), b.in_handle(), b.pt);
        }
    }
    p
}

/// World union AABB of the selected elements (`None` if empty / unresolved).
/// A locked element is skipped, so it never wears the selection box
/// (`TOILE-UI-231`) even when select-all or a stale id put it in the list.
pub fn selection_bounds(selection: &[Id<Element>], display: &DisplayViewport) -> Option<Rect> {
    let mut acc: Option<Rect> = None;
    for node in &display.nodes {
        if let crate::message::DisplayNode::Element(e) = node
            && selection.contains(&e.id)
            && e.locked == crate::message::LockState::Unlocked
        {
            acc = Some(match acc {
                Some(r) => r.union(e.bounds),
                None => e.bounds,
            });
        }
    }
    acc
}

/// Map a world-space axis-aligned rectangle to screen space (translate+scale
/// camera, so the result is still axis-aligned).
pub fn world_rect_to_screen(r: Rect, cam: &ViewportTransform) -> Rect {
    let t = cam.world_to_screen();
    Rect::from_points(t * Point::new(r.x0, r.y0), t * Point::new(r.x1, r.y1))
}

/// The 4 corner resize-handle centers (screen space) for a selection's screen
/// bounds -- the only handles drawn as a **visual square**. The sides are still
/// grabbable / resizable (see `edge_handle_at`), they just show no square, which
/// keeps the box light (toile-selection).
pub fn resize_handle_points(b: Rect) -> [(Handle, Point); 4] {
    [
        (Handle::Nw, Point::new(b.x0, b.y0)),
        (Handle::Ne, Point::new(b.x1, b.y0)),
        (Handle::Se, Point::new(b.x1, b.y1)),
        (Handle::Sw, Point::new(b.x0, b.y1)),
    ]
}

/// The rotate-handle center (screen space): above the top-center edge.
pub fn rotate_handle_point(b: Rect) -> Point {
    Point::new(b.center().x, b.y0 - f64::from(ROTATE_OFFSET.get()))
}

/// Which handle (if any) a screen point targets on a selection's screen bounds.
/// The whole edge is grabbable (Miro). The rotate knob and the 4 corners test by
/// proximity to their point (`HANDLE_PICK`). The 4 sides test by a grab band
/// (`EDGE_GRAB`) along the full length of the side. So a side resizes (with a
/// directional cursor) even though only the corners draw a visual square
/// (toile-selection).
///
/// Corners win over sides (tested first), so a corner press always resizes
/// diagonally. Used by both `pointer_down` (start a resize/rotate) and
/// `hover_handle` (pick the cursor), so press and hover always agree.
pub(super) fn edge_handle_at(screen_b: Rect, screen: Point) -> Option<Handle> {
    if rotate_handle_point(screen_b).distance(screen) <= f64::from(HANDLE_PICK.get()) {
        return Some(Handle::Rotate);
    }
    // Corners first: a diagonal resize takes precedence over the two sides that
    // meet there.
    for (h, p) in [
        (Handle::Nw, Point::new(screen_b.x0, screen_b.y0)),
        (Handle::Ne, Point::new(screen_b.x1, screen_b.y0)),
        (Handle::Se, Point::new(screen_b.x1, screen_b.y1)),
        (Handle::Sw, Point::new(screen_b.x0, screen_b.y1)),
    ] {
        if p.distance(screen) <= f64::from(HANDLE_PICK.get()) {
            return Some(h);
        }
    }
    // Sides: within the grab band of the edge line AND projecting inside the
    // side's own extent. The band must not stick out past the corners.
    let grab = f64::from(EDGE_GRAB.get());
    let in_x = screen.x >= screen_b.x0 - grab && screen.x <= screen_b.x1 + grab;
    let in_y = screen.y >= screen_b.y0 - grab && screen.y <= screen_b.y1 + grab;
    if in_x && (screen.y - screen_b.y0).abs() <= grab {
        return Some(Handle::N);
    }
    if in_x && (screen.y - screen_b.y1).abs() <= grab {
        return Some(Handle::S);
    }
    if in_y && (screen.x - screen_b.x1).abs() <= grab {
        return Some(Handle::E);
    }
    if in_y && (screen.x - screen_b.x0).abs() <= grab {
        return Some(Handle::W);
    }
    None
}

/// The handle a de-rotated screen point targets on the single selection `id`.
/// A group offers its rotate handle alone: its box is the union of its members,
/// so there is nothing to stretch (`TOILE-UI-392`, `TOILE-155`). A press on its
/// edge falls through to the board hit test instead. A shape offers no rotate
/// handle: the angle field of the context panel turns it (`TOILE-UI-442`).
pub(super) fn selection_handle_at(
    id: &Id<Element>,
    display: &DisplayViewport,
    screen_b: Rect,
    pick: Point,
) -> Option<Handle> {
    let h = edge_handle_at(screen_b, pick)?;
    let group = is_group(id, display);
    match h {
        Handle::Rotate => group.then_some(h),
        _ => (!group).then_some(h),
    }
}

/// Resize `base` by dragging `handle` to world point `to`; the opposite edge(s)
/// stay put. Corners move both axes, edge handles move one.
pub(super) fn resize_rect(base: Rect, handle: Handle, to: Point) -> Rect {
    let (mut x0, mut y0, mut x1, mut y1) = (base.x0, base.y0, base.x1, base.y1);
    match handle {
        Handle::Nw => {
            x0 = to.x;
            y0 = to.y;
        }
        Handle::N => y0 = to.y,
        Handle::Ne => {
            x1 = to.x;
            y0 = to.y;
        }
        Handle::E => x1 = to.x,
        Handle::Se => {
            x1 = to.x;
            y1 = to.y;
        }
        Handle::S => y1 = to.y,
        Handle::Sw => {
            x0 = to.x;
            y1 = to.y;
        }
        Handle::W => x0 = to.x,
        Handle::Rotate => {}
    }
    // Normalize so x0<=x1, y0<=y1 even if the drag crossed the opposite edge.
    Rect::new(x0, y0, x1, y1).abs()
}

/// A rotation of `theta` about `center`.
pub(super) fn rotate_about(center: Point, theta: ambre_core::Radians) -> Affine {
    Affine::translate(center.to_vec2())
        * Affine::rotate(theta.get())
        * Affine::translate(-center.to_vec2())
}

/// De-rotate a screen point into a rotated selection box's local (axis-aligned)
/// frame. The box is `screen_b` rotated by `theta` about its center, so a point
/// hits a handle iff `unrotate_point(p, center, theta)` hits the axis-aligned box.
pub(super) fn unrotate_point(p: Point, center: Point, theta: ambre_core::Radians) -> Point {
    if theta == ambre_core::Radians::ZERO {
        return p;
    }
    rotate_about(center, -theta) * p
}

/// The point that stays fixed while `handle` resizes `base`. That is the opposite
/// corner for a corner handle, the midpoint of the opposite edge for a side
/// handle. Used to pin the anchor in world space when resizing a rotated element.
pub(super) fn resize_anchor(base: Rect, handle: Handle) -> Point {
    let (cx, cy) = (base.center().x, base.center().y);
    match handle {
        Handle::Nw => Point::new(base.x1, base.y1),
        Handle::Ne => Point::new(base.x0, base.y1),
        Handle::Se => Point::new(base.x0, base.y0),
        Handle::Sw => Point::new(base.x1, base.y0),
        Handle::N => Point::new(cx, base.y1),
        Handle::S => Point::new(cx, base.y0),
        Handle::E => Point::new(base.x0, cy),
        Handle::W => Point::new(base.x1, cy),
        Handle::Rotate => base.center(),
    }
}

/// Resize a rotated element, keeping the anchor (opposite corner / edge) fixed in
/// world space. `base` is the element's unrotated local AABB and `rot` its angle
/// (about `base.center()`). The result is the new unrotated AABB. The caller then
/// re-applies `rot` about the NEW center (Logic derive), so we translate the rect
/// to compensate the center shift and pin the anchor. `rot == 0` degenerates to
/// the plain axis-aligned `resize_rect`.
///
/// Rotation about a point is translation-equivariant, so pinning the anchor is a
/// single closed-form shift despite the new center depending on that shift. The
/// shift is `shift = R_rot(c0) * anchor - R_rot(c1) * anchor`, with `c0`/`c1` the
/// old / new centers and `anchor` invariant under the resize.
pub(super) fn resize_rect_rotated(
    base: Rect,
    handle: Handle,
    to: Point,
    rot: ambre_core::Radians,
) -> Rect {
    if rot == ambre_core::Radians::ZERO {
        return resize_rect(base, handle, to);
    }
    let c0 = base.center();
    // Pointer into the element's unrotated local frame (rotation about c0).
    let to_local = rotate_about(c0, -rot) * to;
    let new = resize_rect(base, handle, to_local);
    let anchor = resize_anchor(base, handle);
    let shift = (rotate_about(c0, rot) * anchor) - (rotate_about(new.center(), rot) * anchor);
    new + shift
}

/// Extract the rotation angle (radians) baked into an element's transform. The
/// Logic derive stores it as a rotation about the AABB center, so the linear part
/// is a pure rotation and `atan2(b, a)` recovers the angle.
pub fn element_rotation(display: &DisplayViewport, id: &Id<Element>) -> ambre_core::Radians {
    for node in &display.nodes {
        if let crate::message::DisplayNode::Element(e) = node
            && &e.id == id
        {
            let c = e.transform.as_coeffs();
            return ambre_core::Radians::new(c[1].atan2(c[0]));
        }
    }
    ambre_core::Radians::ZERO
}

/// What a drag of a selection moves, and the elements it drops.
pub(super) struct Carried<'a> {
    /// Every moved element: the unlocked selection and all it holds, a locked
    /// member included.
    pub(super) moved: ambre_core::hash::HashSet<&'a Id<Element>>,
    /// The selected elements no other one carries, group members left out: the
    /// ones a release can put in a frame.
    pub(super) dropped: Vec<&'a DisplayElement>,
}

/// What a drag of `ids` carries on the displayed board: the rule of the engine
/// on a move, read off the display (`toile-frames`). One pass over the nodes,
/// since each step of a drag asks.
pub(super) fn carried_by<'a>(ids: &[Id<Element>], display: &'a DisplayViewport) -> Carried<'a> {
    use ambre_core::hash::{HashMap, HashSet};
    let ids: HashSet<&Id<Element>> = ids.iter().collect();
    let mut roots = Vec::new();
    let mut members: HashMap<&Id<Element>, Vec<&Id<Element>>> = HashMap::default();
    for node in &display.nodes {
        let DisplayNode::Element(e) = node else {
            continue;
        };
        if ids.contains(&e.id) && e.locked == crate::message::LockState::Unlocked {
            roots.push(e);
        }
        if let Some(holder) = e.group.as_ref().or(e.frame.as_ref()) {
            members.entry(holder).or_default().push(&e.id);
        }
    }
    // A peer can write a container into itself, so each is entered once. The
    // walk holds its own stack, as the nesting has no bound (`TOILE-306`).
    let mut under: HashSet<&Id<Element>> = HashSet::default();
    let mut pending: Vec<&Id<Element>> = roots.iter().map(|e| &e.id).collect();
    while let Some(holder) = pending.pop() {
        pending.extend(
            members
                .remove(holder)
                .into_iter()
                .flatten()
                .filter(|id| under.insert(id)),
        );
    }
    let dropped = roots
        .iter()
        .filter(|e| e.group.is_none() && !under.contains(&e.id))
        .copied()
        .collect();
    under.extend(roots.iter().map(|e| &e.id));
    Carried {
        moved: under,
        dropped,
    }
}

/// Where a displayed element lies once moved by `delta`.
pub(super) fn placed_at(e: &DisplayElement, delta: kurbo::Vec2) -> Placed {
    let c = e.transform.as_coeffs();
    Placed {
        bounds: e.bounds + delta,
        turn: ambre_core::Radians::new(c[1].atan2(c[0])),
    }
}

/// What a double-click with the select tool opens an editor on.
#[derive(Debug, PartialEq)]
pub enum DoubleClickEdit {
    /// A frame's title, which sits outside the frame's own box.
    FrameTitle(Id<Element>),
    /// The body of an element that holds text.
    Body(Id<Element>),
    /// An arrow's caption.
    Caption(Id<Connector>),
}

/// The editor a double-click at `screen` opens, or `None` when it opens none
/// and the gesture falls through to the tool. `editable` answers whether an
/// element's body is text.
///
/// A frame's title comes first: the band sits outside the frame, where the
/// board hit test cannot see it (`TOILE-261`). An arrow is edited only where no
/// element is, so entering a group keeps working over a connector behind it.
pub fn double_click_edit(
    vp: &crate::message::DisplayViewport,
    screen: Point,
    cam: &ViewportTransform,
    editable: impl Fn(&Id<Element>) -> bool,
) -> Option<DoubleClickEdit> {
    if let Some(frame) =
        super::hit::frame_title_at(vp, screen, cam, crate::message::LockState::Unlocked)
    {
        return Some(DoubleClickEdit::FrameTitle(frame));
    }
    let world = cam.screen_to_world() * screen;
    let pick = super::hit::pick_floor(cam);
    match hit_topmost(&vp.nodes, world, pick) {
        Some(hit) if editable(&hit) => Some(DoubleClickEdit::Body(hit)),
        Some(_) => None,
        None => super::label::connector_at(&vp.nodes, world, pick).map(DoubleClickEdit::Caption),
    }
}

/// Drop from `selection` the ids the Logic thread reports the board no longer
/// holds (`TOILE-UI-385`). A peer's deletion reaches the view as a board
/// change, and the selection's data the view then refetches names them. Ids
/// are never reused, so a reply to an older selection drops only ids that are
/// gone for good. Returns whether anything was dropped.
pub fn drop_missing(selection: &mut Vec<Id<Element>>, missing: &[Id<Element>]) -> bool {
    if missing.is_empty() {
        return false;
    }
    let before = selection.len();
    selection.retain(|id| !missing.contains(id));
    selection.len() != before
}
