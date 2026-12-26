//! The Select tool: move, resize, rotate and marquee over the selection.

use ambre_commands::ModifierKeys;
use ambre_core::id::{Element, Id};
use ambre_core::{Board, Flags, Px};
use ambre_draw::{Point, Rect};
use kurbo::Line;

use super::geometry::{carried_by, placed_at};
use super::{
    element_bounds, element_rotation, resize_rect_rotated, resolve_group_target, selection_bounds,
    selection_handle_at, unrotate_point, world_rect_to_screen,
};
use crate::logic::autolayout::{slot_at, slot_bar};
use crate::message::{
    DisplayElement, DisplayNode, DisplayViewport, ElementKind, Side, ToileCommand,
};
use crate::ui::hit::{hit_topmost, marquee_hits};
use crate::ui::viewport::ViewportTransform;

/// Screen-space pick radius (logical px) around a corner / rotate handle.
pub(super) const HANDLE_PICK: ambre_core::Px<ambre_core::View> =
    ambre_core::Px::<ambre_core::View>::new(9.0);
/// Screen-space grab band (logical px) around a selection edge. The whole side
/// resizes (with a directional cursor), even though only the corners draw a
/// visual square (toile-tools).
pub(super) const EDGE_GRAB: ambre_core::Px<ambre_core::View> =
    ambre_core::Px::<ambre_core::View>::new(6.0);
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

/// Whether a press adds to the selection or replaces it (`toile-selection`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PressMode {
    #[default]
    Replace,
    /// `Shift` is held: a click adds what it hits or takes it out, and a
    /// marquee adds what it covers.
    Add,
}

impl PressMode {
    pub fn of(mods: Flags<ModifierKeys>) -> Self {
        if mods.contains(ModifierKeys::SHIFT) {
            Self::Add
        } else {
            Self::Replace
        }
    }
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
pub(super) enum Drag {
    Move {
        ids: Vec<Id<Element>>,
        start: Point,
        last: Point,
        /// The top-left corner of the moved box at press, and the grid step
        /// it lands on, `None` when the move lands free (`TOILE-UI-025`).
        snap: Option<(Point, Px<Board>)>,
        /// The selected element a click under `Shift` takes out of the
        /// selection. A drag moves it with the rest (`TOILE-UI-521`).
        dropped: Option<Id<Element>>,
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
        /// What the marquee adds to: the selection at press under `Shift`,
        /// else nothing (`TOILE-UI-522`).
        base: Vec<Id<Element>>,
    },
}

/// The Select tool's gesture machine.
#[derive(Default)]
pub struct SelectTool {
    drag: Option<Drag>,
    /// Whether this user shows the grid, which a snap needs.
    pub grid: super::grid::GridShown,
    /// Whether this user keeps the snap on, which a snap needs too.
    pub snap: super::grid::SnapToGrid,
    /// What the next press does to the selection.
    pub mode: PressMode,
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
        let step = super::grid::snap_step(self.grid, self.snap, cam.zoom, display.grid_unit);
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
        let title_hit =
            super::hit::frame_title_at(display, screen, cam, crate::message::LockState::Unlocked);

        // No handle: hit-test the board, then resolve the raw hit up its group
        // chain to the selection target. That is the top-most enclosing group,
        // unless a scope has been entered, so a grouped element selects as its
        // group.
        let pick = super::hit::pick_floor(cam);
        match title_hit.or_else(|| hit_topmost(&display.nodes, world, pick)) {
            Some(hit) => {
                let id = resolve_group_target(hit, display, scope);
                let changed = !selection.contains(&id);
                let mut ids = selection.to_vec();
                let mut dropped = None;
                match (self.mode, changed) {
                    (PressMode::Replace, true) => ids = vec![id],
                    (PressMode::Replace, false) => {}
                    (PressMode::Add, true) => ids.push(id),
                    (PressMode::Add, false) => dropped = Some(id),
                }
                let snap = step
                    .and_then(|step| selection_bounds(&ids, display).map(|b| (b.origin(), step)));
                self.drag = Some(Drag::Move {
                    ids: ids.clone(),
                    start: world,
                    last: world,
                    snap,
                    dropped,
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
                    base: match self.mode {
                        PressMode::Add => selection.to_vec(),
                        PressMode::Replace => Vec::new(),
                    },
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
                mut ids,
                start,
                last,
                snap,
                dropped,
            } => {
                let delta = Drag::delta(start, last, snap);
                if let Some(out) = dropped.filter(|_| last == start) {
                    ids.retain(|id| *id != out);
                    SelectOutcome::SelectionChanged(ids)
                } else if delta.hypot2() <= f64::EPSILON {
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
                base,
            } => {
                let rect = Rect::from_points(start, current);
                // Each covered element resolves to the target a click would
                // return: the top-most group, or itself (`TOILE-UI-236`).
                let mut targets = base;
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
    /// gesture (or a marquee) is in flight, and in the order of the display.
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
                ..
            }) => {
                let delta = Drag::delta(*start, *last, *snap);
                let moved = carried_by(ids, display).moved;
                display
                    .nodes
                    .iter()
                    .filter_map(|n| match n {
                        DisplayNode::Element(e) if moved.contains(&e.id) => {
                            let at = placed_at(e, delta);
                            Some((e.id.clone(), at.bounds, at.turn))
                        }
                        _ => None,
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// The frames a release here would put a dragged element in, each once, and
    /// the bar at the place it takes in each laid-out one. The engine reads the
    /// same rules on the release (`TOILE-UI-518`, `TOILE-UI-586`). A frame that
    /// already holds the element is left out: nothing would change. `None` when
    /// there is nothing to show.
    pub fn landing(&self, display: &DisplayViewport) -> Option<(Vec<Id<Element>>, Vec<Line>)> {
        let Some(Drag::Move {
            ids,
            start,
            last,
            snap,
            ..
        }) = self.drag.as_ref()
        else {
            return None;
        };
        // A press that has not moved drops nothing.
        if last == start {
            return None;
        }
        let delta = Drag::delta(*start, *last, *snap);
        let carried = carried_by(ids, display);
        let mut taking: Vec<Id<Element>> = Vec::new();
        let mut laid: Vec<(&DisplayElement, Rect)> = Vec::new();
        for e in &carried.dropped {
            let item = placed_at(e, delta);
            let taker = display.nodes.iter().rev().find_map(|n| match n {
                DisplayNode::Element(f)
                    if f.kind == ElementKind::Frame
                        && !carried.moved.contains(&f.id)
                        && placed_at(f, kurbo::Vec2::ZERO).takes(&item, e.kind) == Side::Inside =>
                {
                    Some(f)
                }
                _ => None,
            });
            let Some(frame) = taker else {
                continue;
            };
            if e.frame.as_ref() != Some(&frame.id) && !taking.contains(&frame.id) {
                taking.push(frame.id.clone());
            }
            let room = item.room();
            match laid.iter_mut().find(|(f, _)| f.id == frame.id) {
                Some((_, all)) => *all = all.union(room),
                None => laid.push((frame, room)),
            }
        }
        let bars: Vec<Line> = laid
            .into_iter()
            .filter_map(|(frame, all)| {
                let shown = frame.laid.as_deref()?;
                let still: Vec<Rect> = shown
                    .members
                    .iter()
                    .filter(|(id, _)| !carried.dropped.iter().any(|d| d.id == *id))
                    .map(|(_, at)| *at)
                    .collect();
                let slot = slot_at(shown.rule.direction, &still, all.center());
                Some(slot_bar(frame.bounds, &shown.rule, &still, slot))
            })
            .collect();
        (!taking.is_empty() || !bars.is_empty()).then_some((taking, bars))
    }
}
