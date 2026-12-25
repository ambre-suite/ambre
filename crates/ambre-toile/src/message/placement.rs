//! Which frame takes an element dropped on the board (`toile-frames`). The
//! engine writes the membership by this rule, and the view shows the frame
//! that will take a dragged element by the same one. So what a drag promises
//! is what its release does.

use ambre_core::Radians;
use kurbo::{Affine, Point, Rect};

use super::ElementKind;

/// Where an element lies: its unturned box, and its angle about the centre of
/// that box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub bounds: Rect,
    pub turn: Radians,
}

impl Placed {
    /// Whether the point `p` of the board lies in this turned box, its edges
    /// included.
    fn holds(&self, p: Point) -> bool {
        let b = self.bounds;
        let p = Affine::rotate_about(-self.turn.get(), b.center()) * p;
        b.x0 <= p.x && p.x <= b.x1 && b.y0 <= p.y && p.y <= b.y1
    }

    /// Whether this turned box holds the whole of `other`.
    fn covers(&self, other: &Self) -> bool {
        let b = other.bounds;
        let turn = Affine::rotate_about(other.turn.get(), b.center());
        [(b.x0, b.y0), (b.x1, b.y0), (b.x1, b.y1), (b.x0, b.y1)]
            .into_iter()
            .all(|corner| self.holds(turn * Point::from(corner)))
    }

    /// Whether the frame lying here takes `item`, an element of kind `kind`.
    ///
    /// An element is taken by its centre. A frame is taken only whole: two
    /// slides side by side overlap by an edge more often than one nests in the
    /// other. Nothing larger than the frame on every side is taken, or a
    /// backdrop would rise above the frame it lies under.
    pub fn takes(&self, item: &Self, kind: ElementKind) -> bool {
        if self.covers(item) {
            return true;
        }
        kind != ElementKind::Frame && self.holds(item.bounds.center()) && !item.covers(self)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "placement_tests.rs"]
mod tests;
