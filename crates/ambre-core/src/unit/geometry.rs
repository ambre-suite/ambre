//! A point, a displacement and a size of one length space.

use super::*;

/// A point of one pixel space, over the length type `P` of that space, as
/// `Point<Px<View>>`.
///
/// Two points of one space subtract into the [`Vector`] between them, and a
/// point moves by a vector. Two points never add: the sum names no place.
///
/// Its serde form is the two lengths, `x` first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Point<P> {
    pub x: P,
    pub y: P,
}

impl<P> Point<P> {
    /// The point at `x`, `y`.
    #[must_use]
    pub const fn new(x: P, y: P) -> Self {
        Self { x, y }
    }
}

/// A displacement in one space: a wheel delta, a drag, a scroll step. It
/// holds the length type of its space, or a speed, as `Vector<ViewSpeed>`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vector<P> {
    pub dx: P,
    pub dy: P,
}

impl<P> Vector<P> {
    /// The displacement of `dx` across and `dy` down.
    #[must_use]
    pub const fn new(dx: P, dy: P) -> Self {
        Self { dx, dy }
    }
}

/// A size of one length space: a width and a height, kept apart by name so
/// the two never swap. A size of whole pixels keeps its space as a type, as
/// `Size<Px<Image>>` does. The size of an image then never reaches a place
/// that sizes a buffer or a box.
///
/// Its serde form is the two edges, width first. An edge of `Px` is the bare
/// number, so a size of whole pixels writes the bytes two `u32` fields wrote.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Size<P> {
    pub width: P,
    pub height: P,
}

impl<P> Size<P> {
    /// The size of `width` across and `height` down.
    #[must_use]
    pub const fn new(width: P, height: P) -> Self {
        Self { width, height }
    }
}

/// The vector from `other` to `self`.
impl<P: Sub<Output = P>> Sub for Point<P> {
    type Output = Vector<P>;
    fn sub(self, other: Self) -> Vector<P> {
        Vector::new(self.x - other.x, self.y - other.y)
    }
}

/// The point moved by `by`.
impl<P: Add<Output = P>> Add<Vector<P>> for Point<P> {
    type Output = Self;
    fn add(self, by: Vector<P>) -> Self {
        Point::new(self.x + by.dx, self.y + by.dy)
    }
}

/// The point moved back by `by`.
impl<P: Sub<Output = P>> Sub<Vector<P>> for Point<P> {
    type Output = Self;
    fn sub(self, by: Vector<P>) -> Self {
        Point::new(self.x - by.dx, self.y - by.dy)
    }
}

/// The two displacements one after the other.
impl<P: Add<Output = P>> Add for Vector<P> {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Vector::new(self.dx + other.dx, self.dy + other.dy)
    }
}

/// A velocity on the zoomed view, in view pixels per millisecond on each
/// axis: what a flick leaves.
impl Vector<ViewSpeed> {
    /// The velocity scaled by a bare number: a decay, a blend weight.
    #[must_use]
    pub fn scaled(self, factor: f32) -> Self {
        Vector::new(self.dx * factor, self.dy * factor)
    }
}

impl Vector<Px<View>> {
    /// The velocity of this displacement made over `span`.
    #[must_use]
    pub fn per(self, span: TimeSpan<FracMs>) -> Vector<ViewSpeed> {
        Vector::new(self.dx.per(span), self.dy.per(span))
    }
}

impl Point<Px<View>> {
    /// The point on the page, for a canvas whose corner sits at
    /// `canvas_origin`.
    #[must_use]
    pub fn on_page(self, canvas_origin: Point<Px<Css>>) -> Point<Px<Css>> {
        Point::new(
            self.x.on_page(canvas_origin.x),
            self.y.on_page(canvas_origin.y),
        )
    }
}

impl Point<Px<Css>> {
    /// The point on a canvas whose corner sits at `canvas_origin`.
    #[must_use]
    pub fn in_canvas(self, canvas_origin: Point<Px<Css>>) -> Point<Px<View>> {
        Point::new(
            self.x.in_canvas(canvas_origin.x),
            self.y.in_canvas(canvas_origin.y),
        )
    }
}
