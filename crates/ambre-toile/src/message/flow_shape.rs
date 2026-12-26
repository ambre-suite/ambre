//! The outline of each shape of a flow chart (`toile-elements`). Plain
//! functions of the box, which the board, the pick, the exports and the
//! boolean operations share.

use super::FlowShape;
use kurbo::{BezPath, Point, Rect, Vec2};

/// The tallest half lid of a cylinder, so a tall one keeps a flat lid.
const LID_MAX: ambre_core::Px<ambre_core::Board> = ambre_core::Px::<ambre_core::Board>::new(12.0);

impl FlowShape {
    /// The outline of the shape inscribed in `b`, as one closed path. A side
    /// leans by 18 % of the width.
    #[must_use]
    pub fn outline(self, b: Rect) -> BezPath {
        let c = b.center();
        let lean = b.width() * 0.18;
        let corners: &[(f64, f64)] = match self {
            Self::Diamond => &[(c.x, b.y0), (b.x1, c.y), (c.x, b.y1), (b.x0, c.y)],
            Self::Parallelogram => &[
                (b.x0 + lean, b.y0),
                (b.x1, b.y0),
                (b.x1 - lean, b.y1),
                (b.x0, b.y1),
            ],
            Self::Hexagon => &[
                (b.x0 + lean, b.y0),
                (b.x1 - lean, b.y0),
                (b.x1, c.y),
                (b.x1 - lean, b.y1),
                (b.x0 + lean, b.y1),
                (b.x0, c.y),
            ],
            Self::Cylinder => {
                let lid = half_lid(b);
                let mut p = BezPath::with_capacity(7);
                p.move_to((b.x0, b.y0 + lid.y));
                half_ellipse(&mut p, Point::new(b.x1, b.y0 + lid.y), -lid);
                p.line_to((b.x1, b.y1 - lid.y));
                half_ellipse(&mut p, Point::new(b.x0, b.y1 - lid.y), lid);
                p.close_path();
                return p;
            }
        };
        let mut p = BezPath::with_capacity(corners.len() + 1);
        for (at, corner) in corners.iter().enumerate() {
            if at == 0 {
                p.move_to(*corner);
            } else {
                p.line_to(*corner);
            }
        }
        p.close_path();
        p
    }

    /// What the board paints in `b`: the outline, and the front edge of the
    /// lid of a cylinder. The edge turns the way the outline does, so a
    /// non-zero fill leaves no hole under it.
    #[must_use]
    pub fn drawing(self, b: Rect) -> BezPath {
        let mut p = self.outline(b);
        if self == Self::Cylinder {
            let lid = half_lid(b);
            p.move_to((b.x1, b.y0 + lid.y));
            half_ellipse(&mut p, Point::new(b.x0, b.y0 + lid.y), lid);
        }
        p
    }
}

/// From the middle of the lid of the cylinder in `b` down to its front edge.
fn half_lid(b: Rect) -> Vec2 {
    Vec2::new(0.0, (b.height() * 0.13).min(LID_MAX.get()))
}

/// Half an ellipse from the current point to `end`, on the side of `bulge`.
/// Two cubics are written directly, since `kurbo` pays a `sincos` per arc
/// (`CANVAS-005`).
fn half_ellipse(p: &mut BezPath, end: Point, bulge: Vec2) {
    let start = p.current_position().unwrap_or(end);
    let reach = 4.0 / 3.0 * (std::f64::consts::SQRT_2 - 1.0);
    let top = start.midpoint(end) + bulge;
    let along = (end - start) / 2.0 * reach;
    p.curve_to(start + bulge * reach, top - along, top);
    p.curve_to(top + along, end + bulge * reach, end);
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "flow_shape_tests.rs"]
mod tests;
