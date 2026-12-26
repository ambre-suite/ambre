//! The outline of each shape of a flow chart (`toile-elements`). Plain
//! functions of the box, which the board, the pick, the exports and the
//! boolean operations share.

use super::FlowShape;
use ambre_core::{Board, Px};
use kurbo::{BezPath, Point, Rect, Vec2};

/// The tallest half lid of a cylinder, so a tall one keeps a flat lid.
const LID_MAX: Px<Board> = Px::<Board>::new(12.0);

impl FlowShape {
    /// The width a slanted side of a parallelogram or of a hexagon crosses in
    /// `b`: 18 % of it.
    #[must_use]
    pub fn lean(b: Rect) -> Px<Board> {
        Px::<Board>::new(b.width() * 0.18)
    }

    /// Half the height of the lid of the cylinder in `b`.
    #[must_use]
    pub fn half_lid(b: Rect) -> Px<Board> {
        Px::<Board>::new((b.height() * 0.13).min(LID_MAX.get()))
    }

    /// The outline of the shape inscribed in `b`, as one closed path.
    #[must_use]
    pub fn outline(self, b: Rect) -> BezPath {
        let c = b.center();
        let lean = Self::lean(b).get();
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
                let lid = Vec2::new(0.0, Self::half_lid(b).get());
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
            let lid = Vec2::new(0.0, Self::half_lid(b).get());
            p.move_to((b.x1, b.y0 + lid.y));
            half_ellipse(&mut p, Point::new(b.x0, b.y0 + lid.y), lid);
        }
        p
    }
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
