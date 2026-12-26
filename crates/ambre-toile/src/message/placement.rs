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

/// Which side of a frame's edge an element belongs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Inside,
    Outside,
}

impl Placed {
    /// Where the points lie for this turned box, its edges included: inside
    /// when each one is.
    fn side_of(&self, points: impl IntoIterator<Item = Point>) -> Side {
        let b = self.bounds;
        let unturn = Affine::rotate_about(-self.turn.get(), b.center());
        let inside = points.into_iter().all(|p| {
            let p = unturn * p;
            b.x0 <= p.x && p.x <= b.x1 && b.y0 <= p.y && p.y <= b.y1
        });
        if inside { Side::Inside } else { Side::Outside }
    }

    /// The four corners of this box, turned.
    fn corners(&self) -> [Point; 4] {
        let b = self.bounds;
        let turn = Affine::rotate_about(self.turn.get(), b.center());
        [(b.x0, b.y0), (b.x1, b.y0), (b.x1, b.y1), (b.x0, b.y1)].map(|c| turn * Point::from(c))
    }

    /// The upright room this turned box takes.
    pub fn room(&self) -> Rect {
        let [a, b, c, d] = self.corners();
        Rect::from_points(a, b).union(Rect::from_points(c, d))
    }

    /// Where `item`, an element of kind `kind`, belongs for the frame lying
    /// here: the frame takes what is inside.
    ///
    /// An element is taken by its centre. A frame is taken only whole: two
    /// slides side by side overlap by an edge more often than one nests in the
    /// other. Nothing larger than the frame on every side is taken, or a
    /// backdrop would rise above the frame it lies under.
    pub fn takes(&self, item: &Self, kind: ElementKind) -> Side {
        let whole = self.side_of(item.corners());
        if whole == Side::Inside
            || kind == ElementKind::Frame
            || item.side_of(self.corners()) == Side::Inside
        {
            return whole;
        }
        self.side_of([item.bounds.center()])
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "placement_tests.rs"]
mod tests;
