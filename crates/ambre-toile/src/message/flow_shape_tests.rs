use super::*;
use kurbo::Shape as _;

/// `TOILE-UI-539`: a flow shape paints inside its box and touches each of its
/// four sides. The lid of a cylinder adds no hole to the fill.
#[test]
fn a_flow_shape_fills_its_box_with_no_hole() {
    let bounds = Rect::new(10.0, 20.0, 110.0, 80.0);
    for shape in [
        FlowShape::Diamond,
        FlowShape::Parallelogram,
        FlowShape::Cylinder,
        FlowShape::Hexagon,
    ] {
        let painted = shape.drawing(bounds);
        let drawn = painted.bounding_box();
        for (side, want) in [
            (drawn.x0, bounds.x0),
            (drawn.y0, bounds.y0),
            (drawn.x1, bounds.x1),
            (drawn.y1, bounds.y1),
        ] {
            assert!((side - want).abs() < 1e-6, "{shape:?}: {drawn:?}");
        }
        for x in 0..20 {
            for y in 0..12 {
                let at = Point::new(12.5 + f64::from(x) * 5.0, 22.5 + f64::from(y) * 5.0);
                assert_eq!(
                    painted.winding(at) != 0,
                    shape.outline(bounds).winding(at) != 0,
                    "{shape:?} at {at:?}"
                );
            }
        }
    }
}
