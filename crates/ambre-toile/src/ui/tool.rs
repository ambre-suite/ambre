// ambre-toile/src/ui/tool.rs
// ============================================================================
// Tool state machine (toile-tools). `SelectTool` implements the Select tool
// fully (move / resize / rotate / marquee). `ToolMachine` wraps it and the
// creation tools (Shape / Connector / Draw / Pen / Sticky / Text). It
// dispatches each pointer event to the active tool and emits exactly one
// `ToileCommand` on gesture end (or a local selection change for a marquee).
//
// The machine is pure: it maps (pointer event, current selection, DisplayViewport,
// ViewportTransform) to an outcome, holding only in-flight draft state. Selection
// itself is local UI state owned by the view. Host-tested with synthetic
// pointer sequences.
// ============================================================================

use crate::message::{
    Anchor, CommentAnchor, DisplayGeom, DisplayNode, DisplayViewport, ElementKind, EndCaps,
    InitContent, PathType, ShapeKind, StrokePoint, ToileCommand,
};
use ambre_core::id::{Connector, Element, Id};
use ambre_core::{Board, Px, Rgba, StoredBoard};
use ambre_draw::{Affine, BezPath, Point, Rect, Size};
use kurbo::Shape;

use super::hit::{hit_topmost, marquee_hits};
use super::viewport::ViewportTransform;

/// The active tool. `Select` is the Phase-0 default; the creation tools (Pen,
/// Shape, Connector, Draw, Sticky, Text) and `Hand` (pan-only) are driven by
/// `ToolMachine`.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Tool {
    #[default]
    Select,
    Pen,
    /// Sticky note. Carries the card colour (RGBA) picked from the palette so a
    /// click places the note in that colour atomically (folded into
    /// `CreateElement.fill`, toile-tools). `aria-pressed` compares by
    /// discriminant, so any `Sticky(_)` reads active regardless of colour.
    Sticky(Rgba),
    Shape(ShapeKind),
    Connector,
    Draw,
    Text,
    /// Drop a comment thread where it clicks, on an element or on empty board
    /// (`TOILE-UI-042`, `toile-comments`). The click opens a composer rather
    /// than a thread. A thread is born with its first message, so nothing is
    /// written until the user posts (`TOILE-UI-307`).
    Comment,
    /// The highlighter (`TOILE-UI-074`, `toile-presence`): a drag streams a
    /// laser point to the other peers and leaves no element behind. It writes
    /// nothing at all -- the trail is presence, relayed and forgotten.
    Laser,
    Hand,
}

/// Screen-space pick radius (logical px) around a corner / rotate handle.
const HANDLE_PICK: ambre_core::Px<ambre_core::View> = ambre_core::Px::<ambre_core::View>::new(9.0);
/// Screen-space grab band (logical px) around a selection edge. The whole side
/// resizes (with a directional cursor), even though only the corners draw a
/// visual square (toile-tools).
const EDGE_GRAB: ambre_core::Px<ambre_core::View> = ambre_core::Px::<ambre_core::View>::new(6.0);
/// Rotate handle offset above the selection's top edge (logical px).
pub const ROTATE_OFFSET: ambre_core::Px<ambre_core::View> =
    ambre_core::Px::<ambre_core::View>::new(26.0);
/// Drawn size of a square resize handle (logical px), used by the overlay.
pub const HANDLE_SIZE: ambre_core::Px<ambre_core::View> =
    ambre_core::Px::<ambre_core::View>::new(8.0);

/// The cursor an in-flight Select gesture calls for: a directional
/// resize / grab on a transform `Handle`, or a closed-hand move. Mapped to a CSS
/// cursor string by the view (via `palette::resize_cursor`) so the cursor stays
/// stable for the whole drag.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GestureCursor {
    Handle(Handle),
    Move,
}

/// The 8 resize handles plus the rotate handle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Handle {
    Nw,
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
    Rotate,
}

/// What a single pointer event produced. Not `PartialEq`: the `Command` variant
/// wraps `ToileCommand`, which is deliberately not comparable (it carries opaque
/// payloads). Callers `match` on it.
#[derive(Clone, Debug)]
pub enum SelectOutcome {
    /// Nothing observable (idle move, or a drag step the view just repaints).
    None,
    /// Local selection changed to this set (never a command / never synced,).
    SelectionChanged(Vec<Id<Element>>),
    /// A committed document mutation to forward to Logic.
    Command(ToileCommand),
    /// A marquee rectangle is being dragged (world space); the overlay previews it.
    Marquee(Rect),
}

/// In-flight Select drag.
#[derive(Clone, Debug)]
enum Drag {
    Move {
        ids: Vec<Id<Element>>,
        start: Point,
        last: Point,
        /// The top-left corner of the moved box at press, and the grid step
        /// it lands on, `None` when the move lands free (`TOILE-UI-025`).
        snap: Option<(Point, Px<Board>)>,
    },
    Resize {
        id: Id<Element>,
        base: Rect,
        /// The grid step the four edges land on, `None` when the resize lands
        /// free (`TOILE-UI-025`).
        snap: Option<Px<Board>>,
        handle: Handle,
        /// Pointer at press (world). The release compares against it: a press
        /// that moved nothing emits no command (`TOILE-UI-252`).
        start: Point,
        /// The element's rotation (radians about `base.center()`), captured at
        /// press so the resize math can keep the opposite corner world-fixed on a
        /// rotated element.
        rot: ambre_core::Radians,
        /// Live pointer (world), updated each move so the view can preview the
        /// resize without a Logic round-trip.
        last: Point,
    },
    Rotate {
        id: Id<Element>,
        center: Point,
        /// Pointer at press (world), read by the release like the resize's own
        /// (`TOILE-UI-252`).
        start: Point,
        start_angle: ambre_core::Radians,
        base_rot: ambre_core::Radians,
        /// Live pointer angle (world radians about `center`), updated each move
        /// for the live preview.
        last_angle: ambre_core::Radians,
    },
    Marquee {
        start: Point,
        current: Point,
        /// The group scope at press time, so release resolves each hit the way a
        /// click would (`TOILE-UI-236`).
        scope: Option<Id<Element>>,
    },
}

/// The Select tool's gesture machine.
#[derive(Default)]
pub struct SelectTool {
    drag: Option<Drag>,
    /// Whether this user shows the grid, which a snap needs.
    pub grid: super::grid::GridShown,
    /// Whether this user keeps the snap on, which a snap needs too.
    pub user_snap: super::grid::UserSnap,
}

impl Drag {
    /// The delta of a move, landed on the grid when the move snaps.
    fn delta(start: Point, last: Point, snap: Option<(Point, Px<Board>)>) -> kurbo::Vec2 {
        let raw = last - start;
        snap.map_or(raw, |(corner, step)| {
            super::grid::snap_delta(corner, raw, step)
        })
    }

    /// The box of a resize, its edges landed on the grid when it snaps.
    fn resized(
        base: Rect,
        handle: Handle,
        at: Point,
        rot: ambre_core::Radians,
        snap: Option<Px<Board>>,
    ) -> Rect {
        let r = resize_rect_rotated(base, handle, at, rot);
        snap.map_or(r, |step| super::grid::snap_rect(r, step))
    }
}

impl SelectTool {
    pub fn new() -> Self {
        Self::default()
    }

    /// True while a drag gesture is in flight (the view keeps repainting).
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// True when the last press landed on empty board and started a marquee.
    /// No element, handle or frame title took it.
    pub fn pressed_empty_board(&self) -> bool {
        matches!(self.drag, Some(Drag::Marquee { .. }))
    }

    /// Begin a gesture at a pointer press. `screen` is logical-pixel canvas
    /// coordinates; `world` is `screen` mapped through `cam.screen_to_world()`.
    pub fn pointer_down(
        &mut self,
        world: Point,
        screen: Point,
        selection: &[Id<Element>],
        display: &DisplayViewport,
        cam: &ViewportTransform,
        scope: Option<&Id<Element>>,
    ) -> SelectOutcome {
        let step = super::grid::snap_step(
            display.snap,
            self.grid,
            self.user_snap,
            cam.zoom,
            display.grid_unit,
        );
        // A single-element selection exposes transform handles; test them first so
        // a handle press starts a resize/rotate rather than a move.
        if let [only] = selection
            && let Some(sb) = selection_bounds(selection, display)
        {
            let screen_b = world_rect_to_screen(sb, cam);
            let rot = element_rotation(display, only);
            // The drawn box is `screen_b` rotated by `rot` about its center. A
            // point hits a handle iff its de-rotated image hits the axis-aligned
            // box (toile-selection). Press and hover share this de-rotation so they
            // always agree.
            let pick = unrotate_point(screen, screen_b.center(), rot);
            if let Some(h) = selection_handle_at(only, display, screen_b, pick) {
                let id = only.clone();
                match h {
                    Handle::Rotate => {
                        let center = sb.center();
                        let start_angle = ambre_core::Radians::new((world - center).atan2());
                        self.drag = Some(Drag::Rotate {
                            id: id.clone(),
                            center,
                            start: world,
                            start_angle,
                            base_rot: element_rotation(display, &id),
                            last_angle: start_angle,
                        });
                    }
                    _ => {
                        self.drag = Some(Drag::Resize {
                            id,
                            base: sb,
                            snap: step,
                            handle: h,
                            start: world,
                            rot,
                            last: world,
                        });
                    }
                }
                return SelectOutcome::None;
            }
        }

        // A frame's title sits outside its box, so the board hit test below
        // cannot see it. A press on one selects that frame: it is how a user
        // grabs a frame without clicking through what is inside it
        // (`TOILE-254`).
        let title_hit = super::hit::frame_title_at(&display.nodes, screen, cam);

        // No handle: hit-test the board, then resolve the raw hit up its group
        // chain to the selection target. That is the top-most enclosing group,
        // unless a scope has been entered, so a grouped element selects as its
        // group.
        let pick = super::hit::pick_floor(cam);
        match title_hit.or_else(|| hit_topmost(&display.nodes, world, pick)) {
            Some(hit) => {
                let id = resolve_group_target(hit, display, scope);
                let changed = !selection.contains(&id);
                let ids = if changed {
                    vec![id]
                } else {
                    selection.to_vec()
                };
                let snap = step
                    .and_then(|step| selection_bounds(&ids, display).map(|b| (b.origin(), step)));
                self.drag = Some(Drag::Move {
                    ids: ids.clone(),
                    start: world,
                    last: world,
                    snap,
                });
                if changed {
                    SelectOutcome::SelectionChanged(ids)
                } else {
                    SelectOutcome::None
                }
            }
            None => {
                self.drag = Some(Drag::Marquee {
                    start: world,
                    current: world,
                    scope: scope.cloned(),
                });
                SelectOutcome::None
            }
        }
    }

    /// Continue the in-flight gesture as the pointer moves.
    pub fn pointer_move(&mut self, world: Point) -> SelectOutcome {
        match self.drag.as_mut() {
            Some(Drag::Move { last, .. }) => {
                *last = world;
                SelectOutcome::None
            }
            Some(Drag::Resize { last, .. }) => {
                *last = world;
                SelectOutcome::None
            }
            Some(Drag::Rotate {
                center, last_angle, ..
            }) => {
                *last_angle = ambre_core::Radians::new((world - *center).atan2());
                SelectOutcome::None
            }
            Some(Drag::Marquee { start, current, .. }) => {
                *current = world;
                SelectOutcome::Marquee(Rect::from_points(*start, *current))
            }
            None => SelectOutcome::None,
        }
    }

    /// End the gesture, emitting the committing command (or selection change).
    pub fn pointer_up(&mut self, world: Point, display: &DisplayViewport) -> SelectOutcome {
        let Some(drag) = self.drag.take() else {
            return SelectOutcome::None;
        };
        match drag {
            Drag::Move {
                ids,
                start,
                last,
                snap,
            } => {
                let delta = Drag::delta(start, last, snap);
                if delta.hypot2() <= f64::EPSILON {
                    SelectOutcome::None
                } else {
                    SelectOutcome::Command(ToileCommand::MoveElements { ids, delta })
                }
            }
            Drag::Resize {
                id,
                base,
                handle,
                start,
                rot,
                snap,
                ..
            } => {
                if (world - start).hypot2() <= f64::EPSILON {
                    return SelectOutcome::None;
                }
                let new = Drag::resized(base, handle, world, rot, snap);
                SelectOutcome::Command(ToileCommand::ResizeElement { id, new })
            }
            Drag::Rotate {
                id,
                center,
                start,
                start_angle,
                base_rot,
                ..
            } => {
                if (world - start).hypot2() <= f64::EPSILON {
                    return SelectOutcome::None;
                }
                let now = ambre_core::Radians::new((world - center).atan2());
                let radians = base_rot + (now - start_angle);
                SelectOutcome::Command(ToileCommand::RotateElement { id, radians })
            }
            Drag::Marquee {
                start,
                current,
                scope,
            } => {
                let rect = Rect::from_points(start, current);
                // Each covered element resolves to the target a click would
                // return: the top-most group, or itself (`TOILE-UI-236`).
                let mut targets = Vec::new();
                for hit in marquee_hits(&display.nodes, rect) {
                    let target = resolve_group_target(hit, display, scope.as_ref());
                    if !targets.contains(&target) {
                        targets.push(target);
                    }
                }
                SelectOutcome::SelectionChanged(targets)
            }
        }
    }

    /// Abort any in-flight gesture (Escape / focus loss). No command emitted.
    pub fn cancel(&mut self) {
        self.drag = None;
    }

    /// The live marquee rectangle (world space) if a rubber-band drag is in
    /// flight. The machine can surface it as an overlay preview without an
    /// outcome round-trip.
    pub fn marquee(&self) -> Option<Rect> {
        match &self.drag {
            Some(Drag::Marquee { start, current, .. }) => Some(Rect::from_points(*start, *current)),
            _ => None,
        }
    }

    /// The handle a resting hover targets, for the directional cursor. Same
    /// hit-test as `pointer_down`, but pure: no drag is started. Returns `None`
    /// unless the selection is exactly one element and the pointer is on its edge /
    /// corner / rotate handle. Never called while a drag is in flight.
    pub fn hover_handle(
        &self,
        selection: &[Id<Element>],
        display: &DisplayViewport,
        cam: &ViewportTransform,
        screen: Point,
    ) -> Option<Handle> {
        let [only] = selection else {
            return None;
        };
        let sb = selection_bounds(selection, display)?;
        let screen_b = world_rect_to_screen(sb, cam);
        let rot = element_rotation(display, only);
        let pick = unrotate_point(screen, screen_b.center(), rot);
        selection_handle_at(only, display, screen_b, pick)
    }

    /// The cursor the in-flight drag calls for, so it stays stable
    /// for the whole gesture regardless of where the pointer wanders. `None` at
    /// rest or during a marquee.
    pub fn gesture_cursor(&self) -> Option<GestureCursor> {
        match &self.drag {
            Some(Drag::Resize { handle, .. }) => Some(GestureCursor::Handle(*handle)),
            Some(Drag::Rotate { .. }) => Some(GestureCursor::Handle(Handle::Rotate)),
            Some(Drag::Move { .. }) => Some(GestureCursor::Move),
            _ => None,
        }
    }

    /// Per-element live transform for the in-flight gesture: `(id, bounds,
    /// rotation)` in world space. The view can paint the real object being resized
    /// / rotated / moved before the command commits on release. Empty when no
    /// gesture (or a marquee) is in flight.
    pub fn gesture_overrides(
        &self,
        display: &DisplayViewport,
    ) -> Vec<(Id<Element>, Rect, ambre_core::Radians)> {
        match &self.drag {
            Some(Drag::Resize {
                id,
                base,
                handle,
                rot,
                last,
                snap,
                ..
            }) => vec![(
                id.clone(),
                Drag::resized(*base, *handle, *last, *rot, *snap),
                *rot,
            )],
            Some(Drag::Rotate {
                id,
                start_angle,
                base_rot,
                last_angle,
                ..
            }) => {
                let bounds = element_bounds(display, id).unwrap_or_default();
                vec![(id.clone(), bounds, *base_rot + (*last_angle - *start_angle))]
            }
            // A press that has not moved yet paints where it committed, so it
            // overrides nothing and costs no content repaint (`TOILE-UI-271`).
            Some(Drag::Move { start, last, .. }) if last == start => Vec::new(),
            Some(Drag::Move {
                ids,
                start,
                last,
                snap,
            }) => {
                let delta = Drag::delta(*start, *last, *snap);
                ids.iter()
                    .filter_map(|id| {
                        element_bounds(display, id)
                            .map(|b| (id.clone(), b + delta, element_rotation(display, id)))
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}

// =============================================================================
// Tool machine: the canvas-side consumer of the active tool. Owns the Select
// gesture machine plus the in-flight state of the creation tools (Shape /
// Connector / Draw / Pen / Sticky / Text). It maps a pointer sequence to
// exactly one `ToileCommand` on gesture end. Pure: it holds only in-flight
// draft state, never document data. Host-tested with synthetic pointer
// sequences.
// =============================================================================

/// Default sizes for click-placed (not drag-sized) elements, world units.
// A sticky note is square (Miro-style): same height as before, narrower width.
const STICKY_SIZE: Size = Size::new(120.0, 120.0);
const TEXT_SIZE: Size = Size::new(200.0, 40.0);
const CLICK_SHAPE_SIZE: Size = Size::new(120.0, 80.0);
/// Below this drag extent (world units) a shape gesture counts as a click.
const MIN_DRAG: Px<Board> = Px::<Board>::new(3.0);
/// Trailing pen nodes closer than this (world units) are the closing
/// double-click's duplicate press; dropped before the path commits.
const PEN_DEDUP: Px<Board> = Px::<Board>::new(2.0);

/// What a pointer / keyboard event produced across all tools. Overlay previews
/// (marquee, rubber-band, pen path, live stroke) are queried separately via
/// [`ToolMachine::preview`], so this enum carries only observable results.
#[derive(Debug)]
pub enum ToolOutcome {
    /// Nothing to act on (idle move, or a draft step the view just repaints).
    None,
    /// Local selection changed to this set (never a command, never synced,).
    SelectionChanged(Vec<Id<Element>>),
    /// A committed document mutation to forward to Logic.
    Command(ToileCommand),
    /// The comment tool dropped a thread here (`TOILE-UI-042`). The view opens
    /// the composer at the click, and the thread is created only once the first
    /// message is posted (`TOILE-UI-307`).
    Comment(CommentAnchor),
}

/// A local, unsynced overlay to paint while a gesture is in flight.
#[derive(Clone, Debug)]
pub enum Preview {
    /// Select rubber-band on empty canvas (world space).
    Marquee(Rect),
    /// Shape drag-rect, previewed as the shape it will become.
    Shape { kind: ShapeKind, rect: Rect },
    /// Connector rubber-band from the source anchor to the cursor.
    Connector { from: Point, to: Point },
    /// Vector pen: the committed nodes plus a live segment to the cursor.
    Pen(BezPath),
    /// In-flight freehand stroke (world-space samples).
    Stroke(Vec<Point>),
}

/// One vertex of the vector pen path: an on-curve point and its optional outgoing
/// control handle. The incoming handle is the reflection of `out` about `pt`
/// (smooth node), or `pt` itself when there is no handle (a corner / line node).
#[derive(Clone, Copy, Debug)]
struct PenNode {
    pt: Point,
    out: Option<Point>,
}

impl PenNode {
    fn in_handle(&self) -> Point {
        match self.out {
            Some(o) => Point::new(2.0 * self.pt.x - o.x, 2.0 * self.pt.y - o.y),
            None => self.pt,
        }
    }
}

/// In-flight gesture for the single-commit creation tools (Pen builds across
/// clicks and lives outside this enum).
#[derive(Clone, Debug)]
enum Draft {
    /// Shape drag-rect (rect / ellipse / triangle / line).
    Shape {
        kind: ShapeKind,
        start: Point,
        current: Point,
    },
    /// Connector drag from a source element anchor toward the cursor.
    Connector {
        from: Id<Element>,
        from_anch: Anchor,
        origin: Point,
        current: Point,
    },
    /// Freehand stroke samples accumulated between press and release.
    Draw { points: Vec<StrokePoint> },
    /// A click-placed sticky / text element, committed on release. `fill` carries
    /// the sticky's picked card colour (`None` for a text element, which keeps its
    /// per-kind default,).
    Place {
        kind: ElementKind,
        at: Point,
        fill: Option<Rgba>,
    },
    /// A click-placed comment thread, resolved to its anchor on release
    /// (`TOILE-UI-042`).
    Comment { at: Point },
}

/// The active-tool state machine. Replaces the bare `SelectTool` the view drove
/// in Phase 0. It dispatches each pointer event to the active tool and exposes a
/// single `ToolOutcome` plus a queryable `preview`.
pub struct ToolMachine {
    tool: Tool,
    select: SelectTool,
    /// Single-commit creation gesture in flight (Shape / Connector / Draw / Place).
    draft: Option<Draft>,
    /// Vector pen nodes committed so far (built across clicks;).
    pen: Vec<PenNode>,
    /// True while a pen node's control handle is being dragged.
    pen_dragging: bool,
    /// The highlighter's live point while it is held down (`TOILE-UI-074`).
    /// Read by the presence sampler each frame; it never becomes an element.
    laser: Option<Point>,
    /// Last world cursor, for the pen's live segment preview.
    cursor: Point,
    /// The pick floor in world units at the press (`hit::pick_floor`). The
    /// release reuses it, so a gesture picks under one reach.
    pick: Px<Board>,
}

impl ToolMachine {
    /// Tell the select gestures whether this user shows the grid, which a
    /// snap needs (`TOILE-UI-025`).
    pub fn set_grid(&mut self, grid: super::grid::GridShown) {
        self.select.grid = grid;
    }

    /// Tell the select gestures whether this user keeps the snap on
    /// (`TOILE-UI-434`).
    pub fn set_user_snap(&mut self, user_snap: super::grid::UserSnap) {
        self.select.user_snap = user_snap;
    }
}

impl Default for ToolMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl ToolMachine {
    pub fn new() -> Self {
        Self {
            tool: Tool::Select,
            select: SelectTool::new(),
            draft: None,
            pen: Vec::new(),
            pen_dragging: false,
            laser: None,
            cursor: Point::ZERO,
            pick: super::hit::pick_floor(&ViewportTransform::default()),
        }
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// Switch tools, abandoning any in-flight gesture on the previous tool.
    pub fn set_tool(&mut self, tool: Tool) {
        if tool != self.tool {
            self.cancel();
            self.tool = tool;
        }
    }

    /// True while a gesture is in flight (drag, stroke, or a pen path being
    /// built): the view keeps repainting and routes moves here.
    pub fn is_active(&self) -> bool {
        self.select.is_dragging()
            || self.draft.is_some()
            || !self.pen.is_empty()
            || self.laser.is_some()
    }

    /// True when the Select tool's last press landed on empty board, so an
    /// arrow under it may take the click (`TOILE-UI-350`).
    pub fn pressed_empty_board(&self) -> bool {
        self.tool == Tool::Select && self.select.pressed_empty_board()
    }

    /// The highlighter's live point, or `None` when it is not held down
    /// (`TOILE-UI-074`). The presence sampler reads it each frame; nothing else
    /// does, because the trail is never board state.
    pub fn laser(&self) -> Option<Point> {
        self.laser
    }

    /// The in-flight freehand samples, so a peer sees the stroke before it
    /// commits (`TOILE-UI-217`). `None` when no stroke is being drawn.
    pub fn live_stroke(&self) -> Option<&[StrokePoint]> {
        match &self.draft {
            Some(Draft::Draw { points }) => Some(points),
            _ => None,
        }
    }

    /// Abort any in-flight gesture (Escape / focus loss / tool switch).
    pub fn cancel(&mut self) {
        self.select.cancel();
        self.draft = None;
        self.pen.clear();
        self.pen_dragging = false;
        self.laser = None;
    }

    /// Handle Escape at the tool layer: cancel any in-flight gesture and, if a
    /// creation tool is armed, revert to Select. It then stops silently placing
    /// elements on the next click. Returns `true` when the active tool changed, so
    /// the caller can republish the shared active-tool signal.
    pub fn escape(&mut self) -> bool {
        self.cancel();
        if self.tool != Tool::Select {
            self.tool = Tool::Select;
            true
        } else {
            false
        }
    }

    pub fn pointer_down(
        &mut self,
        world: Point,
        screen: Point,
        selection: &[Id<Element>],
        display: &DisplayViewport,
        cam: &ViewportTransform,
        scope: Option<&Id<Element>>,
    ) -> ToolOutcome {
        self.cursor = world;
        self.pick = super::hit::pick_floor(cam);
        match self.tool {
            Tool::Select => map_select(
                self.select
                    .pointer_down(world, screen, selection, display, cam, scope),
            ),
            Tool::Hand => ToolOutcome::None,
            Tool::Shape(kind) => {
                self.draft = Some(Draft::Shape {
                    kind,
                    start: world,
                    current: world,
                });
                ToolOutcome::None
            }
            Tool::Draw => {
                self.draft = Some(Draft::Draw {
                    points: vec![stroke_point(world)],
                });
                ToolOutcome::None
            }
            Tool::Sticky(color) => {
                self.draft = Some(Draft::Place {
                    kind: ElementKind::Sticky,
                    at: world,
                    fill: Some(color),
                });
                ToolOutcome::None
            }
            Tool::Text => {
                self.draft = Some(Draft::Place {
                    kind: ElementKind::Text,
                    at: world,
                    fill: None,
                });
                ToolOutcome::None
            }
            Tool::Comment => {
                self.draft = Some(Draft::Comment { at: world });
                ToolOutcome::None
            }
            Tool::Laser => {
                self.laser = Some(world);
                ToolOutcome::None
            }
            Tool::Connector => {
                if let Some(id) = hit_topmost(&display.nodes, world, self.pick) {
                    let b = element_bounds(display, &id).unwrap_or_default();
                    let anch = nearest_anchor(b, world);
                    self.draft = Some(Draft::Connector {
                        from: id,
                        from_anch: anch,
                        origin: anchor_point(b, anch),
                        current: world,
                    });
                }
                ToolOutcome::None
            }
            Tool::Pen => {
                self.pen_dragging = true;
                self.pen.push(PenNode {
                    pt: world,
                    out: None,
                });
                ToolOutcome::None
            }
        }
    }

    pub fn pointer_move(&mut self, world: Point) -> ToolOutcome {
        self.cursor = world;
        match self.draft.as_mut() {
            Some(Draft::Shape { current, .. }) | Some(Draft::Connector { current, .. }) => {
                *current = world;
                ToolOutcome::None
            }
            Some(Draft::Draw { points }) => {
                points.push(stroke_point(world));
                ToolOutcome::None
            }
            Some(Draft::Place { .. }) | Some(Draft::Comment { .. }) => ToolOutcome::None,
            None => {
                // The highlighter streams while it is held down and writes
                // nothing (`TOILE-UI-074`). The point rides the next presence
                // sample, and the board never hears about it.
                if self.laser.is_some() {
                    self.laser = Some(world);
                    return ToolOutcome::None;
                }
                if self.tool == Tool::Pen {
                    if self.pen_dragging
                        && let Some(node) = self.pen.last_mut()
                    {
                        node.out = Some(world);
                    }
                    ToolOutcome::None
                } else {
                    map_select(self.select.pointer_move(world))
                }
            }
        }
    }

    pub fn pointer_up(&mut self, world: Point, display: &DisplayViewport) -> ToolOutcome {
        // Lifting the highlighter clears the point, which is what tells the
        // other peers to drop the trail (`TOILE-UI-222`).
        if self.laser.take().is_some() {
            return ToolOutcome::None;
        }
        if let Some(draft) = self.draft.take() {
            return match draft {
                Draft::Shape {
                    kind,
                    start,
                    current,
                } => {
                    let mut rect = Rect::from_points(start, current).abs();
                    if rect.width() < MIN_DRAG.get() || rect.height() < MIN_DRAG.get() {
                        rect = Rect::from_origin_size(start, CLICK_SHAPE_SIZE);
                    }
                    ToolOutcome::Command(ToileCommand::CreateElement {
                        kind: ElementKind::Shape(kind),
                        at: Point::new(rect.x0, rect.y0),
                        size: rect.size(),
                        content: InitContent::None,
                        fill: None,
                        correlate: None,
                    })
                }
                Draft::Connector {
                    from, from_anch, ..
                } => match hit_topmost(&display.nodes, world, self.pick) {
                    Some(to) if to != from => {
                        let tb = element_bounds(display, &to).unwrap_or_default();
                        let to_anch = nearest_anchor(tb, world);
                        ToolOutcome::Command(ToileCommand::CreateConnector {
                            from,
                            from_anch,
                            to,
                            to_anch,
                            path_type: PathType::Straight,
                            arrows: EndCaps {
                                start: crate::message::Cap::Plain,
                                end: crate::message::Cap::Arrow,
                            },
                        })
                    }
                    _ => ToolOutcome::None,
                },
                Draft::Draw { mut points } => {
                    points.push(stroke_point(world));
                    if points.len() < 2 {
                        ToolOutcome::None
                    } else {
                        ToolOutcome::Command(ToileCommand::CommitStroke {
                            points,
                            style: draw_style(),
                        })
                    }
                }
                Draft::Comment { at } => {
                    // The element under the release owns the pin, so it follows
                    // that element through every move (`TOILE-024`); an empty
                    // board keeps a free world point.
                    let anchor = match hit_topmost(&display.nodes, world, self.pick) {
                        Some(id) => CommentAnchor::Element(id),
                        None => CommentAnchor::Point(at),
                    };
                    ToolOutcome::Comment(anchor)
                }
                Draft::Place { kind, at, fill } => {
                    let size = if kind == ElementKind::Sticky {
                        STICKY_SIZE
                    } else {
                        TEXT_SIZE
                    };
                    ToolOutcome::Command(ToileCommand::CreateElement {
                        kind,
                        at,
                        size,
                        content: InitContent::Text(String::new()),
                        fill,
                        correlate: None,
                    })
                }
            };
        }
        if self.tool == Tool::Pen {
            self.pen_dragging = false;
            return ToolOutcome::None;
        }
        map_select(self.select.pointer_up(world, display))
    }

    /// Double-click. Finishes the vector pen path; a no-op otherwise.
    pub fn double_click(&mut self, _world: Point) -> ToolOutcome {
        if self.tool == Tool::Pen {
            self.finish_pen()
        } else {
            ToolOutcome::None
        }
    }

    /// Build the pen path and emit it as a single `CreateElement`.
    fn finish_pen(&mut self) -> ToolOutcome {
        self.pen_dragging = false;
        let mut nodes = std::mem::take(&mut self.pen);
        // The finishing double-click lands a duplicate press on the last node;
        // drop trailing near-duplicates so the path is not degenerate.
        while let [.., before, last] = nodes.as_slice()
            && last.pt.distance(before.pt) < PEN_DEDUP.get()
        {
            nodes.pop();
        }
        if nodes.len() < 2 {
            return ToolOutcome::None;
        }
        let path = pen_bezpath(&nodes);
        let bb = path.bounding_box();
        ToolOutcome::Command(ToileCommand::CreateElement {
            kind: ElementKind::Shape(ShapeKind::Path),
            at: Point::new(bb.x0, bb.y0),
            size: bb.size(),
            content: InitContent::Path(path),
            fill: None,
            correlate: None,
        })
    }

    /// The current overlay preview, derived from in-flight state.
    pub fn preview(&self) -> Option<Preview> {
        if let Some(d) = &self.draft {
            return match d {
                Draft::Shape {
                    kind,
                    start,
                    current,
                } => Some(Preview::Shape {
                    kind: *kind,
                    rect: Rect::from_points(*start, *current).abs(),
                }),
                Draft::Connector {
                    origin, current, ..
                } => Some(Preview::Connector {
                    from: *origin,
                    to: *current,
                }),
                Draft::Draw { points } => Some(Preview::Stroke(
                    points
                        .iter()
                        .map(|p| Point::new(p.x.widened().get(), p.y.widened().get()))
                        .collect(),
                )),
                Draft::Place { .. } | Draft::Comment { .. } => None,
            };
        }
        if !self.pen.is_empty() {
            // Committed nodes plus a rubber segment to the live cursor.
            let mut nodes = self.pen.clone();
            nodes.push(PenNode {
                pt: self.cursor,
                out: None,
            });
            return Some(Preview::Pen(pen_bezpath(&nodes)));
        }
        self.select.marquee().map(Preview::Marquee)
    }

    /// The handle a resting hover targets, for the directional resize
    /// cursor. `None` unless the Select tool is armed, no gesture is in
    /// flight, and the pointer is on a single selection's edge / corner.
    pub fn hover_handle(
        &self,
        selection: &[Id<Element>],
        display: &DisplayViewport,
        cam: &ViewportTransform,
        screen: Point,
    ) -> Option<Handle> {
        if self.tool != Tool::Select || self.is_active() {
            return None;
        }
        self.select.hover_handle(selection, display, cam, screen)
    }

    /// Per-element live transform for the in-flight Select gesture, forwarded
    /// so the view can preview the real object during resize / rotate / move.
    pub fn gesture_overrides(
        &self,
        display: &DisplayViewport,
    ) -> Vec<(Id<Element>, Rect, ambre_core::Radians)> {
        self.select.gesture_overrides(display)
    }

    /// The cursor the in-flight Select drag calls for; `None`
    /// unless a resize / rotate / move is in flight on the Select tool.
    pub fn gesture_cursor(&self) -> Option<GestureCursor> {
        if self.tool != Tool::Select {
            return None;
        }
        self.select.gesture_cursor()
    }
}

/// Map a `SelectOutcome` into the unified `ToolOutcome`. The marquee rectangle is
/// surfaced through [`ToolMachine::preview`], not as an outcome.
fn map_select(out: SelectOutcome) -> ToolOutcome {
    match out {
        SelectOutcome::None | SelectOutcome::Marquee(_) => ToolOutcome::None,
        SelectOutcome::SelectionChanged(ids) => ToolOutcome::SelectionChanged(ids),
        SelectOutcome::Command(cmd) => ToolOutcome::Command(cmd),
    }
}

/// A world point as a full-pressure stroke sample.
fn stroke_point(world: Point) -> StrokePoint {
    StrokePoint::full_pressure(
        Px::<StoredBoard>::new(world.x as f32),
        Px::<StoredBoard>::new(world.y as f32),
    )
}

/// Default freehand style: a solid stroke, no fill.
fn draw_style() -> crate::message::ElementStyle {
    crate::message::ElementStyle {
        fill: None,
        stroke: Some(Rgba::from_bits(0x3333_33FF)),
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
    let mut cur = hit;
    // A peer can write a group into its own subtree. The walk stops at the
    // first group already in the chain, so a cycle ends it (`TOILE-UI-398`).
    while let Some(g) = group_of.get(&cur).map(|g| (*g).clone()) {
        if !seen.insert(g.clone()) {
            break;
        }
        chain.push(g.clone());
        cur = g;
    }
    // `chain` starts with `hit`, so every lookup below finds an entry. The
    // fallback, the top-most group the walk ended on, is never taken.
    let picked = match scope.and_then(|s| chain.iter().position(|c| c == s)) {
        Some(pos) => chain.get(pos.saturating_sub(1)),
        // Clicked outside the entered scope: select the whole top-most group.
        None => chain.last(),
    };
    picked.cloned().unwrap_or(cur)
}

/// The world point of an anchor on an element's AABB.
fn anchor_point(b: Rect, a: Anchor) -> Point {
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
fn pen_bezpath(nodes: &[PenNode]) -> BezPath {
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
fn edge_handle_at(screen_b: Rect, screen: Point) -> Option<Handle> {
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
/// edge falls through to the board hit test instead.
fn selection_handle_at(
    id: &Id<Element>,
    display: &DisplayViewport,
    screen_b: Rect,
    pick: Point,
) -> Option<Handle> {
    let h = edge_handle_at(screen_b, pick)?;
    (h == Handle::Rotate || !is_group(id, display)).then_some(h)
}

/// Resize `base` by dragging `handle` to world point `to`; the opposite edge(s)
/// stay put. Corners move both axes, edge handles move one.
fn resize_rect(base: Rect, handle: Handle, to: Point) -> Rect {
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
fn rotate_about(center: Point, theta: ambre_core::Radians) -> Affine {
    Affine::translate(center.to_vec2())
        * Affine::rotate(theta.get())
        * Affine::translate(-center.to_vec2())
}

/// De-rotate a screen point into a rotated selection box's local (axis-aligned)
/// frame. The box is `screen_b` rotated by `theta` about its center, so a point
/// hits a handle iff `unrotate_point(p, center, theta)` hits the axis-aligned box.
fn unrotate_point(p: Point, center: Point, theta: ambre_core::Radians) -> Point {
    if theta == ambre_core::Radians::ZERO {
        return p;
    }
    rotate_about(center, -theta) * p
}

/// The point that stays fixed while `handle` resizes `base`. That is the opposite
/// corner for a corner handle, the midpoint of the opposite edge for a side
/// handle. Used to pin the anchor in world space when resizing a rotated element.
fn resize_anchor(base: Rect, handle: Handle) -> Point {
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
fn resize_rect_rotated(base: Rect, handle: Handle, to: Point, rot: ambre_core::Radians) -> Rect {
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
    nodes: &[DisplayNode],
    screen: Point,
    cam: &ViewportTransform,
    editable: impl Fn(&Id<Element>) -> bool,
) -> Option<DoubleClickEdit> {
    if let Some(frame) = super::hit::frame_title_at(nodes, screen, cam) {
        return Some(DoubleClickEdit::FrameTitle(frame));
    }
    let world = cam.screen_to_world() * screen;
    let pick = super::hit::pick_floor(cam);
    match hit_topmost(nodes, world, pick) {
        Some(hit) if editable(&hit) => Some(DoubleClickEdit::Body(hit)),
        Some(_) => None,
        None => super::label::connector_at(nodes, world, pick).map(DoubleClickEdit::Caption),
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

/// The unit tests of this module.
#[cfg(test)]
#[path = "tool_tests.rs"]
mod tests;
