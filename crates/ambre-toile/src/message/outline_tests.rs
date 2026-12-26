use super::*;
use crate::message::FlowShape;
use ambre_core::{Bounded, UnitFraction};

const BOX: Rect = Rect::new(100.0, 50.0, 300.0, 150.0);

const SIDES: [Anchor; 4] = [Anchor::Top, Anchor::Right, Anchor::Bottom, Anchor::Left];

fn free(u: f32, v: f32) -> Anchor {
    let share = |s| Bounded::<UnitFraction>::new(s).expect("a share");
    Anchor::Free {
        u: share(u),
        v: share(v),
    }
}

/// Where `anchor` lands on a `shape` drawn in [`BOX`], and turned.
fn end(shape: ShapeKind, turn: f64, anchor: Anchor) -> Point {
    let rotation = Radians::new(turn);
    let outline = Outline::of(shape, BOX, rotation);
    let around = Affine::rotate_about(turn, BOX.center()).transform_rect_bbox(BOX);
    anchor.point(around, outline.as_ref())
}

fn near(a: Point, b: (f64, f64)) {
    assert!(a.distance(b.into()) < 1e-6, "{a:?} is not at {b:?}");
}

/// `TOILE-368`: a side that slants takes the end on the slant, at the height
/// of the middle of the box.
#[test]
fn an_end_lands_on_a_slanted_side() {
    let input = ShapeKind::Flow(FlowShape::Parallelogram);
    // The side leans by 36, so its middle is 18 inside the box.
    near(end(input, 0.0, Anchor::Left), (118.0, 100.0));
    near(end(input, 0.0, Anchor::Right), (282.0, 100.0));
    near(end(input, 0.0, Anchor::Top), (200.0, 50.0));
    near(end(ShapeKind::Triangle, 0.0, Anchor::Left), (150.0, 100.0));
    near(end(ShapeKind::Triangle, 0.0, Anchor::Right), (250.0, 100.0));
    near(end(ShapeKind::Triangle, 0.0, Anchor::Top), (200.0, 50.0));
}

/// `TOILE-368`: a side of the box that touches the shape keeps its end, to
/// the last bit.
#[test]
fn an_end_the_shape_already_holds_stays_where_it_was() {
    for shape in [
        ShapeKind::Rect,
        ShapeKind::Ellipse,
        ShapeKind::Flow(FlowShape::Diamond),
        ShapeKind::Flow(FlowShape::Hexagon),
        ShapeKind::Flow(FlowShape::Cylinder),
    ] {
        for side in SIDES {
            assert_eq!(end(shape, 0.0, side), side.point(BOX, None), "{shape:?}");
        }
    }
    for shape in [ShapeKind::Ellipse, ShapeKind::Triangle] {
        near(end(shape, 0.7, Anchor::Center), (200.0, 100.0));
        let within = free(0.5, 0.6);
        assert_eq!(end(shape, 0.0, within), within.point(BOX, None));
    }
}

/// `TOILE-368`: a free point off the outline comes back to it, on the line
/// to the centre.
#[test]
fn a_free_point_off_the_outline_comes_back_to_it() {
    near(
        end(ShapeKind::Flow(FlowShape::Diamond), 0.0, free(0.0, 0.0)),
        (150.0, 75.0),
    );
    let half = std::f64::consts::FRAC_1_SQRT_2;
    near(
        end(ShapeKind::Ellipse, 0.0, free(1.0, 1.0)),
        (200.0 + 100.0 * half, 100.0 + 50.0 * half),
    );
}

/// `TOILE-368`: a turned element holds its arrows on its turned sides, not
/// on the upright box around it.
#[test]
fn an_end_lands_on_a_turned_side() {
    for shape in [
        ShapeKind::Rect,
        ShapeKind::Ellipse,
        ShapeKind::Triangle,
        ShapeKind::Flow(FlowShape::Diamond),
        ShapeKind::Flow(FlowShape::Parallelogram),
        ShapeKind::Flow(FlowShape::Hexagon),
        ShapeKind::Flow(FlowShape::Cylinder),
    ] {
        let path = match shape {
            ShapeKind::Rect => BOX.to_path(0.01),
            ShapeKind::Ellipse => kurbo::Ellipse::from_rect(BOX).to_path(0.001),
            ShapeKind::Triangle => triangle(BOX),
            ShapeKind::Flow(flow) => flow.outline(BOX),
            ShapeKind::Line | ShapeKind::Path => continue,
        };
        for step in 1..12 {
            let turn = f64::from(step) * 0.5;
            let turned = Affine::rotate_about(turn, BOX.center()) * path.clone();
            for side in SIDES {
                let at = end(shape, turn, side);
                let off = turned
                    .segments()
                    .map(|s| kurbo::ParamCurveNearest::nearest(&s, at, 1e-9).distance_sq)
                    .fold(f64::INFINITY, f64::min)
                    .sqrt();
                assert!(off < 0.01, "{shape:?} turned {turn}, {side:?}: {off} off");
            }
        }
    }
}

/// A shape of no area has no side to meet, and answers a finite point.
#[test]
fn a_shape_of_no_area_has_no_outline() {
    let flat = Rect::new(0.0, 5.0, 100.0, 5.0);
    assert_eq!(Outline::of(ShapeKind::Ellipse, flat, Radians::ZERO), None);
    assert_eq!(Outline::of(ShapeKind::Line, BOX, Radians::new(1.0)), None);
}
