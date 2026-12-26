//! The shapes the shape tool draws, and the box each lands in
//! (`toile-tools`). Plain values, which the view previews and the engine writes.

use super::{FlowShape, ShapeKind};
use ambre_core::{Px, Radians, StoredBoard};
use kurbo::{Point, Rect};
use serde::{Deserialize, Serialize};

/// The corner of a rounded rectangle drawn on the board.
pub const ROUNDED_CORNER: Px<StoredBoard> = Px::<StoredBoard>::new(16.0);

/// A shape the user picks. A rounded rectangle is a rectangle with a corner,
/// so two picks share one stored kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawnShape {
    /// A rectangle with square corners.
    #[default]
    Rectangle,
    /// A rectangle with round corners.
    Rounded,
    /// An ellipse.
    Ellipse,
    /// A triangle, its apex up.
    Triangle,
    /// A shape of a flow chart.
    Flow(FlowShape),
    /// A straight line, from the press to the release.
    Line,
}

impl DrawnShape {
    /// The kind the board stores.
    #[must_use]
    pub const fn kind(self) -> ShapeKind {
        match self {
            Self::Rectangle | Self::Rounded => ShapeKind::Rect,
            Self::Ellipse => ShapeKind::Ellipse,
            Self::Triangle => ShapeKind::Triangle,
            Self::Flow(shape) => ShapeKind::Flow(shape),
            Self::Line => ShapeKind::Line,
        }
    }

    /// The corner the shape is born with. Only a rectangle draws it.
    #[must_use]
    pub const fn corner(self) -> Option<Px<StoredBoard>> {
        match self {
            Self::Rectangle => Some(Px::<StoredBoard>::ZERO),
            Self::Rounded => Some(ROUNDED_CORNER),
            Self::Ellipse | Self::Triangle | Self::Flow(_) | Self::Line => None,
        }
    }
}

/// Where a drawn shape lies: its box, and the turn of the box about its centre.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnArea {
    pub rect: Rect,
    pub turn: Radians,
}

impl DrawnArea {
    /// A box that is not turned.
    #[must_use]
    pub const fn upright(rect: Rect) -> Self {
        Self {
            rect,
            turn: Radians::ZERO,
        }
    }

    /// The line from `a` to `b`: a box with no height, turned to join them. An
    /// upright box has one diagonal, so it draws two of the four directions.
    #[must_use]
    pub fn line(a: Point, b: Point) -> Self {
        let along = b - a;
        Self {
            rect: Rect::from_center_size(a.midpoint(b), (along.hypot(), 0.0)),
            turn: Radians::new(along.atan2()),
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "drawn_shape_tests.rs"]
mod tests;
