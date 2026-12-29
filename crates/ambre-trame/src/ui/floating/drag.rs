//! A gesture on one object: a move, or a resize by a handle.
//!
//! Every length is one of the sheet, at zoom 1.

use ambre_core::id::{Floating, Id};
use ambre_draw::{Point, Rect, Vec2};

use crate::message::{FLOATING_SIDES, FloatingBody};
use crate::ui::renderer::Pane;

/// Which part of one axis of an object a gesture holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Start,
    Middle,
    End,
}

/// What a press takes: the object, or one of its eight handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grip {
    pub across: Side,
    pub down: Side,
}

ambre_core::define_flag! {
    /// Whether a resize keeps the shape, and a move its row or its column.
    pub enum ShapeKept {
        Free,
        Kept,
    }
}

impl Grip {
    /// The object itself, which a drag moves.
    pub const BODY: Self = Self::new(Side::Middle, Side::Middle);

    /// The handles, clockwise from the top left corner.
    pub const HANDLES: [Self; 8] = [
        Self::new(Side::Start, Side::Start),
        Self::new(Side::Middle, Side::Start),
        Self::new(Side::End, Side::Start),
        Self::new(Side::End, Side::Middle),
        Self::new(Side::End, Side::End),
        Self::new(Side::Middle, Side::End),
        Self::new(Side::Start, Side::End),
        Self::new(Side::Start, Side::Middle),
    ];

    /// The handles of a picture: its corners. A drag of one side alone would
    /// lose its shape.
    const CORNERS: [Self; 4] = [
        Self::new(Side::Start, Side::Start),
        Self::new(Side::End, Side::Start),
        Self::new(Side::End, Side::End),
        Self::new(Side::Start, Side::End),
    ];

    /// The handles of an object that holds `body`.
    #[must_use]
    pub const fn handles_of(body: &FloatingBody) -> &'static [Self] {
        match body {
            FloatingBody::Picture(_) => &Self::CORNERS,
            FloatingBody::Chart(_) | FloatingBody::Later => &Self::HANDLES,
        }
    }

    /// What a drag by this grip keeps of an object that holds `body`, where
    /// the keys ask for `asked`. A picture always keeps its shape.
    #[must_use]
    pub fn kept(self, body: &FloatingBody, asked: ShapeKept) -> ShapeKept {
        match body {
            FloatingBody::Picture(_) if self != Self::BODY => ShapeKept::Kept,
            _ => asked,
        }
    }

    const fn new(across: Side, down: Side) -> Self {
        Self { across, down }
    }

    /// Where the handle stands on `rect`.
    #[must_use]
    pub fn on(self, rect: Rect) -> Point {
        let along = |side: Side, start: f64, end: f64| match side {
            Side::Start => start,
            Side::Middle => f64::midpoint(start, end),
            Side::End => end,
        };
        Point::new(
            along(self.across, rect.x0, rect.x1),
            along(self.down, rect.y0, rect.y1),
        )
    }

    /// `rect` once its grip moved `by`.
    fn dragged(self, rect: Rect, by: Vec2, shape: ShapeKept) -> Rect {
        if self == Self::BODY {
            return moved(rect, by, shape);
        }
        let (mut x0, mut x1) = pulled(self.across, (rect.x0, rect.x1), by.x);
        let (mut y0, mut y1) = pulled(self.down, (rect.y0, rect.y1), by.y);
        let corner = self.across != Side::Middle && self.down != Side::Middle;
        if shape == ShapeKept::Kept && corner {
            let grown = ((x1 - x0) / rect.width()).max((y1 - y0) / rect.height());
            let most = f64::from(*FLOATING_SIDES.end());
            // Neither side leaves its bounds, and no edge leaves the sheet.
            let room = |side: Side, end: f64, length: f64| match side {
                Side::Start => end.min(most) / length,
                _ => most / length,
            };
            let grown = grown
                .min(room(self.across, rect.x1, rect.width()))
                .min(room(self.down, rect.y1, rect.height()));
            (x0, x1) = scaled(self.across, (rect.x0, rect.x1), grown);
            (y0, y1) = scaled(self.down, (rect.y0, rect.y1), grown);
        }
        Rect::new(x0, y0, x1, y1)
    }
}

/// `rect` moved `by`, never before the first cell.
fn moved(rect: Rect, by: Vec2, shape: ShapeKept) -> Rect {
    let by = match shape {
        ShapeKept::Free => by,
        ShapeKept::Kept if by.x.abs() >= by.y.abs() => Vec2::new(by.x, 0.0),
        ShapeKept::Kept => Vec2::new(0.0, by.y),
    };
    let at = Point::new((rect.x0 + by.x).max(0.0), (rect.y0 + by.y).max(0.0));
    rect.with_origin(at)
}

/// One axis of a rectangle once the edge `side` moved `by`.
fn pulled(side: Side, (start, end): (f64, f64), by: f64) -> (f64, f64) {
    let (least, most) = (
        f64::from(*FLOATING_SIDES.start()),
        f64::from(*FLOATING_SIDES.end()),
    );
    match side {
        Side::Start => (
            (start + by).clamp((end - most).max(0.0), (end - least).max(0.0)),
            end,
        ),
        Side::Middle => (start, end),
        Side::End => (start, (end + by).clamp(start + least, start + most)),
    }
}

/// One axis of a rectangle, `grown` times as long, its other edge held.
fn scaled(side: Side, (start, end): (f64, f64), grown: f64) -> (f64, f64) {
    let length = (end - start) * grown;
    match side {
        Side::Start => (end - length, end),
        _ => (start, start + length),
    }
}

/// A gesture under way.
#[derive(Clone, Debug)]
pub struct FloatingDrag {
    id: Id<Floating>,
    grip: Grip,
    /// The pane of the press. The pointer reads the sheet through it to the
    /// end, so an object never jumps at the edge of a frozen band.
    pane: Pane,
    from: Point,
    start: Rect,
    /// Whether Shift was down at the press.
    shape: ShapeKept,
    /// `None` until the pointer leaves the slop: a click moves nothing.
    now: Option<Rect>,
}

/// How far a press may wander and still be a click, on the sheet.
const SLOP: f64 = 3.0;

impl FloatingDrag {
    /// A press at `from` on the `grip` of an object that stands at `start`.
    #[must_use]
    pub(crate) const fn new(
        id: Id<Floating>,
        grip: Grip,
        pane: Pane,
        from: Point,
        start: Rect,
        shape: ShapeKept,
    ) -> Self {
        Self {
            id,
            grip,
            pane,
            from,
            start,
            shape,
            now: None,
        }
    }

    #[must_use]
    pub const fn id(&self) -> &Id<Floating> {
        &self.id
    }

    pub(crate) const fn pane(&self) -> Pane {
        self.pane
    }

    #[must_use]
    pub const fn grip(&self) -> Grip {
        self.grip
    }

    /// Where the object stands under the pointer, `None` while it is a click.
    #[must_use]
    pub const fn now(&self) -> Option<Rect> {
        self.now
    }

    /// Follow the pointer to `at`.
    pub fn follow(&mut self, at: Point) {
        let by = at - self.from;
        if self.now.is_some() || by.hypot() >= SLOP {
            self.now = Some(self.grip.dragged(self.start, by, self.shape));
        }
    }

    /// The pointer let go at `at`. The release says whether Shift is down, as
    /// it does for a fill.
    #[must_use]
    pub fn released(mut self, at: Point, shape: ShapeKept) -> Option<Rect> {
        self.shape = shape;
        self.follow(at);
        self.now
    }
}
