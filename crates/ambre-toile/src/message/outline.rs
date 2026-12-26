//! Where an arrow meets the element it holds on to (`toile-connectors`).
//! Both threads read it, so a preview starts where the arrow will.

use super::{Anchor, ShapeKind};
use ambre_core::{Board, Px, Radians};
use kurbo::{Affine, BezPath, Line, Point, Rect, Shape as _};

/// The outline of an element whose sides are not the sides of its box: it
/// slants, it curves, or it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    shape: ShapeKind,
    rect: Rect,
    rotation: Radians,
}

impl Outline {
    /// The outline of a `shape` drawn in `rect`, then turned. `None` when the
    /// sides of the box are its sides, or when it has no area. An element that
    /// is no shape passes [`ShapeKind::Rect`].
    #[must_use]
    pub fn of(shape: ShapeKind, rect: Rect, rotation: Radians) -> Option<Self> {
        let own = match shape {
            ShapeKind::Ellipse | ShapeKind::Triangle | ShapeKind::Flow(_) => true,
            ShapeKind::Rect | ShapeKind::Path => rotation != Radians::ZERO,
            ShapeKind::Line => false,
        };
        (own && rect.width() > 0.0 && rect.height() > 0.0).then_some(Self {
            shape,
            rect,
            rotation,
        })
    }

    /// The same shape in another box.
    #[must_use]
    pub fn moved(&self, rect: Rect, rotation: Radians) -> Option<Self> {
        Self::of(self.shape, rect, rotation)
    }

    /// The outline as a line on the board.
    pub(crate) fn edge(&self) -> BezPath {
        let mut edge = match self.shape {
            ShapeKind::Ellipse => kurbo::Ellipse::from_rect(self.rect).to_path(0.1),
            ShapeKind::Triangle => triangle(self.rect),
            ShapeKind::Flow(flow) => flow.outline(self.rect),
            ShapeKind::Rect | ShapeKind::Path | ShapeKind::Line => self.rect.to_path(0.1),
        };
        if self.rotation != Radians::ZERO {
            edge.apply_affine(Affine::rotate_about(
                self.rotation.get(),
                self.rect.center(),
            ));
        }
        edge
    }

    /// `p` when the outline holds it. Otherwise the point where the line from
    /// `p` to the centre meets the outline. Each outline here is convex, so
    /// that line meets it once.
    fn meet(&self, p: Point) -> Point {
        let c = self.rect.center();
        let near = if self.rotation == Radians::ZERO {
            p
        } else {
            Affine::rotate_about(-self.rotation.get(), c) * p
        };
        let reach = near - c;
        let (across, down) = (
            reach.x.abs() / (self.rect.width() / 2.0),
            reach.y.abs() / (self.rect.height() / 2.0),
        );
        // The share of the way from the centre to `p` that lies inside.
        let inside = match self.shape {
            ShapeKind::Ellipse => across.hypot(down).recip(),
            ShapeKind::Triangle => crossing(&triangle(self.rect), Line::new(c, near)),
            ShapeKind::Flow(flow) => crossing(&flow.outline(self.rect), Line::new(c, near)),
            ShapeKind::Rect | ShapeKind::Path | ShapeKind::Line => across.max(down).recip(),
        };
        // A point on the outline stays the very point it was.
        if inside < 1.0 - 1e-9 {
            c.lerp(p, inside)
        } else {
            p
        }
    }
}

/// How far along `line` it leaves `outline`, or its end when it does not.
fn crossing(outline: &BezPath, line: Line) -> f64 {
    outline
        .segments()
        .flat_map(|side| side.intersect_line(line))
        .map(|hit| hit.line_t)
        .reduce(f64::max)
        .unwrap_or(1.0)
}

/// The triangle of a board in `r`: its apex at the middle of the top side.
fn triangle(r: Rect) -> BezPath {
    kurbo::Triangle::new((r.center().x, r.y0), (r.x1, r.y1), (r.x0, r.y1)).to_path(0.1)
}

impl Anchor {
    /// The world point of this anchor on an element whose box is `r`: on its
    /// outline when it has one, on the box otherwise. A side is a middle of
    /// the box, and a free point is a share of it.
    #[must_use]
    pub fn point(self, r: Rect, outline: Option<&Outline>) -> Point {
        let c = r.center();
        let on_box = match self {
            Self::Top => Point::new(c.x, r.y0),
            Self::Bottom => Point::new(c.x, r.y1),
            Self::Left => Point::new(r.x0, c.y),
            Self::Right => Point::new(r.x1, c.y),
            Self::Center => return c,
            Self::Free { u, v } => Point::new(
                u.along(Px::<Board>::new(r.x0), Px::<Board>::new(r.x1))
                    .get(),
                v.along(Px::<Board>::new(r.y0), Px::<Board>::new(r.y1))
                    .get(),
            ),
        };
        outline.map_or(on_box, |outline| outline.meet(on_box))
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "outline_tests.rs"]
mod tests;
