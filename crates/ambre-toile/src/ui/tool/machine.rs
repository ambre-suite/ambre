//! The tool machine and the tools it dispatches a pointer event to.

use super::super::embed::CLICK_SLOP;
use super::super::hit::hit_topmost;
use super::super::viewport::ViewportTransform;
use super::geometry::{draw_style, element_outline, map_select, pen_bezpath, stroke_point};
use super::geometry::{element_bounds, nearest_anchor};
use super::select::{GestureCursor, Handle, SelectTool};
use crate::message::{
    Anchor, Body, CommentAnchor, DisplayViewport, ElementKind, EndCaps, FrameArea, InitContent,
    PathType, ShapeKind, StrokePoint, ToileCommand,
};
use ambre_core::id::{Element, Id};
use ambre_core::{Board, Px, Rgba, View};
use ambre_draw::{BezPath, Point, Rect, Size};
use kurbo::Shape;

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
    /// A frame, which the show plays as a slide. The next press draws it, and
    /// the tool goes back to Select (`TOILE-UI-549`).
    Frame,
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
    /// The box of the frame a drag draws, with its size beside it.
    Frame(Rect),
    /// Connector rubber-band from the source anchor to the cursor.
    Connector { from: Point, to: Point },
    /// Vector pen: the committed nodes plus a live segment to the cursor.
    Pen(BezPath),
    /// In-flight freehand stroke (world-space samples).
    Stroke(Vec<Point>),
    /// The frames that take what is dragged over them, each outlined.
    Frames(Vec<Id<Element>>),
}

/// One vertex of the vector pen path: an on-curve point and its optional outgoing
/// control handle. The incoming handle is the reflection of `out` about `pt`
/// (smooth node), or `pt` itself when there is no handle (a corner / line node).
#[derive(Clone, Copy, Debug)]
pub(super) struct PenNode {
    pub(super) pt: Point,
    pub(super) out: Option<Point>,
}

impl PenNode {
    pub(super) fn in_handle(&self) -> Point {
        match self.out {
            Some(o) => Point::new(2.0 * self.pt.x - o.x, 2.0 * self.pt.y - o.y),
            None => self.pt,
        }
    }
}

/// The box a shape drag spans, or `None` while the drag is shorter than
/// `tremble` on either axis: the release then places a default box.
fn dragged_box(start: Point, current: Point, tremble: Px<Board>) -> Option<Rect> {
    let rect = Rect::from_points(start, current).abs();
    (rect.width() >= tremble.get() && rect.height() >= tremble.get()).then_some(rect)
}

/// The box a drag lands on: [`dragged_box`], on the grid when `step` says so.
fn landing_box(
    start: Point,
    current: Point,
    step: Option<Px<Board>>,
    tremble: Px<Board>,
) -> Option<Rect> {
    let rect = dragged_box(start, current, tremble)?;
    Some(step.map_or(rect, |step| super::super::grid::snap_rect(rect, step)))
}

/// In-flight gesture for the single-commit creation tools (Pen builds across
/// clicks and lives outside this enum).
#[derive(Clone, Debug)]
enum Draft {
    /// Shape drag-rect (rect / ellipse / triangle / line). `step` is the
    /// grid step the shape lands on, read at the press; `None` lands free.
    Shape {
        kind: ShapeKind,
        start: Point,
        current: Point,
        step: Option<Px<Board>>,
    },
    /// Frame drag. `step` is the grid step the frame lands on.
    Frame {
        start: Point,
        current: Point,
        step: Option<Px<Board>>,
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
    /// `step` is the grid step the box lands on, read at the press.
    Place {
        kind: ElementKind,
        at: Point,
        fill: Option<Rgba>,
        step: Option<Px<Board>>,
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
    /// How far a press may travel and stay a click, on screen: a finger
    /// trembles more than a mouse (`TOILE-UI-547`).
    reach: Px<View>,
    /// `reach` in world units at the press, so it holds on screen at any zoom.
    tremble: Px<Board>,
    /// Where the pointer went down, until it travels past `tremble`.
    still: Option<Point>,
}

impl ToolMachine {
    /// Tell the select gestures whether this user shows the grid, which a
    /// snap needs (`TOILE-UI-025`).
    pub fn set_grid(&mut self, grid: super::super::grid::GridShown) {
        self.select.grid = grid;
    }

    /// Say how far the next press may travel and stay a click.
    pub fn set_reach(&mut self, reach: Px<View>) {
        self.reach = reach;
    }

    /// Whether a release at `world` ends a click: the pointer never left the
    /// tremble of its press.
    pub fn is_click(&self, world: Point) -> bool {
        self.still
            .is_some_and(|at| world.distance(at) <= self.tremble.get())
    }

    /// Where a gesture stands with the pointer at `world`: at the press while
    /// the pointer only trembles, and at the pointer from then on
    /// (`TOILE-UI-547`). A stroke and the highlighter take each point.
    fn steadied(&mut self, world: Point) -> Point {
        let traces = matches!(self.tool, Tool::Draw | Tool::Laser);
        match self.still {
            Some(at) if !traces && self.is_click(world) => at,
            _ => {
                self.still = None;
                world
            }
        }
    }

    /// Whether the last press adds to the selection.
    pub fn press_mode(&self) -> super::PressMode {
        self.select.mode
    }

    /// The marquee being dragged, in world space.
    pub fn marquee(&self) -> Option<Rect> {
        self.select.marquee()
    }

    /// Say whether the next press adds to the selection.
    pub fn set_press_mode(&mut self, mode: super::PressMode) {
        self.select.mode = mode;
    }

    /// The step a creation lands on now, `None` when it lands free: the
    /// snap of this user and the grid they show decide (`TOILE-UI-466`).
    fn snap_step(&self, display: &DisplayViewport, cam: &ViewportTransform) -> Option<Px<Board>> {
        super::super::grid::snap_step(
            self.select.grid,
            self.select.snap,
            cam.zoom,
            display.grid_unit,
        )
    }

    /// Tell the select gestures whether this user keeps the snap on
    /// (`TOILE-UI-434`).
    pub fn set_snap(&mut self, snap: super::super::grid::SnapToGrid) {
        self.select.snap = snap;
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
            pick: super::super::hit::pick_floor(&ViewportTransform::default()),
            reach: CLICK_SLOP,
            tremble: ViewportTransform::default().to_board(CLICK_SLOP),
            still: None,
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
        self.still = None;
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
        self.pick = super::super::hit::pick_floor(cam);
        self.tremble = cam.to_board(self.reach);
        self.still = Some(world);
        match self.tool {
            Tool::Select => map_select(
                self.select
                    .pointer_down(world, screen, selection, display, cam, scope),
            ),
            Tool::Hand => ToolOutcome::None,
            Tool::Shape(kind) => {
                // A drawn shape lands on the grid as a resize does
                // (`TOILE-UI-466`).
                let step = self.snap_step(display, cam);
                self.draft = Some(Draft::Shape {
                    kind,
                    start: world,
                    current: world,
                    step,
                });
                ToolOutcome::None
            }
            Tool::Frame => {
                self.draft = Some(Draft::Frame {
                    start: world,
                    current: world,
                    step: self.snap_step(display, cam),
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
                    step: self.snap_step(display, cam),
                });
                ToolOutcome::None
            }
            Tool::Text => {
                self.draft = Some(Draft::Place {
                    kind: ElementKind::Text,
                    at: world,
                    fill: None,
                    step: self.snap_step(display, cam),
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
                    let origin = anch.point(b, element_outline(display, &id).as_ref());
                    self.draft = Some(Draft::Connector {
                        from: id,
                        from_anch: anch,
                        origin,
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
        let world = self.steadied(world);
        if self.still.is_some() {
            return ToolOutcome::None;
        }
        self.cursor = world;
        match self.draft.as_mut() {
            Some(
                Draft::Shape { current, .. }
                | Draft::Frame { current, .. }
                | Draft::Connector { current, .. },
            ) => {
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
        let world = self.steadied(world);
        self.still = None;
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
                    step,
                } => {
                    let rect = dragged_box(start, current, self.tremble)
                        .unwrap_or_else(|| Rect::from_origin_size(start, CLICK_SHAPE_SIZE));
                    let rect = step.map_or(rect, |step| super::super::grid::snap_rect(rect, step));
                    ToolOutcome::Command(ToileCommand::CreateElement {
                        kind: ElementKind::Shape(kind),
                        at: Point::new(rect.x0, rect.y0),
                        size: rect.size(),
                        content: InitContent::None,
                        fill: None,
                        correlate: None,
                    })
                }
                Draft::Frame {
                    start,
                    current,
                    step,
                } => ToolOutcome::Command(ToileCommand::DrawFrame {
                    area: landing_box(start, current, step, self.tremble).map_or(
                        FrameArea::Click {
                            centre: start,
                            step,
                        },
                        FrameArea::Drawn,
                    ),
                    correlate: None,
                }),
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
                Draft::Place {
                    kind,
                    at,
                    fill,
                    step,
                } => {
                    let size = if kind == ElementKind::Sticky {
                        STICKY_SIZE
                    } else {
                        TEXT_SIZE
                    };
                    // A placed box lands on the grid as a drawn shape does
                    // (`TOILE-UI-466`).
                    let placed = Rect::from_origin_size(at, size);
                    let placed =
                        step.map_or(placed, |step| super::super::grid::snap_rect(placed, step));
                    let (at, size) = (placed.origin(), placed.size());
                    ToolOutcome::Command(ToileCommand::CreateElement {
                        kind,
                        at,
                        size,
                        content: InitContent::Text(Body::default()),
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
        // The finishing double-click lands a duplicate press on the last node,
        // within a tremble of it. Drop the trailing near-duplicates so the path is not degenerate.
        while let [.., before, last] = nodes.as_slice()
            && last.pt.distance(before.pt) <= self.tremble.get()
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
                    step,
                } => Some(Preview::Shape {
                    kind: *kind,
                    // A press shows nothing yet; a drag shows where the
                    // shape lands.
                    rect: match (dragged_box(*start, *current, self.tremble), step) {
                        (Some(rect), Some(step)) => super::super::grid::snap_rect(rect, *step),
                        (Some(rect), None) => rect,
                        (None, _) => Rect::from_points(*start, *current).abs(),
                    },
                }),
                // A press shows nothing: the size of a clicked frame is the
                // engine's to say.
                Draft::Frame {
                    start,
                    current,
                    step,
                } => landing_box(*start, *current, *step, self.tremble).map(Preview::Frame),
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

    /// The frames that would take what the drag holds, if it ended here
    /// (`TOILE-UI-518`). `None` when no frame would.
    pub fn receiving_frames(&self, display: &DisplayViewport) -> Option<Preview> {
        let frames = self.select.receiving_frames(display);
        (!frames.is_empty()).then_some(Preview::Frames(frames))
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

/// The unit tests of this module.
#[cfg(test)]
#[path = "machine_tests.rs"]
mod tests;
