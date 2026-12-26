use super::*;
use crate::message::{FlowShape, ShapeKind};
use ambre_core::Radians;

const BOX: Rect = Rect::new(0.0, 0.0, 200.0, 100.0);
/// The reach of the pointer at 100 %.
fn pick() -> Px<Board> {
    crate::ui::hit::pick_floor(&crate::ui::viewport::ViewportTransform::default())
}

fn at(x: f64, y: f64) -> Anchor {
    anchor_under(BOX, None, Point::new(x, y), pick())
}

/// `TOILE-UI-557`: a dot takes an end within its reach, the centre among them.
#[test]
fn an_end_near_a_dot_lands_on_the_dot() {
    assert_eq!(at(100.0, 10.0), Anchor::Top);
    assert_eq!(at(92.0, 2.0), Anchor::Top);
    assert_eq!(at(100.0, 92.0), Anchor::Bottom);
    assert_eq!(at(8.0, 55.0), Anchor::Left);
    assert_eq!(at(195.0, 45.0), Anchor::Right);
    assert_eq!(at(108.0, 56.0), Anchor::Center);
}

/// `TOILE-UI-557`: near the edge and away from the dots, the exact point of
/// the edge holds the end.
#[test]
fn an_end_near_the_edge_lands_on_that_point() {
    let Anchor::Free { u, v } = at(50.0, 6.0) else {
        panic!("a point of the edge, not {:?}", at(50.0, 6.0));
    };
    assert!((u.get() - 0.25).abs() < 1e-4 && v.get().abs() < 1e-4);
}

/// `TOILE-UI-557`: elsewhere inside, the nearest side holds the end.
#[test]
fn an_end_well_inside_lands_on_the_nearest_side() {
    assert_eq!(at(150.0, 50.0), Anchor::Right);
    assert_eq!(at(60.0, 30.0), Anchor::Top);
}

/// `TOILE-UI-557`: the point is on the drawn outline, turned with its element,
/// and never on the box around it.
#[test]
fn an_end_near_a_slanted_edge_lands_on_the_outline() {
    let area = Rect::new(0.0, 0.0, 200.0, 200.0);
    let diamond = Outline::of(ShapeKind::Flow(FlowShape::Diamond), area, Radians::ZERO)
        .expect("a diamond has an outline");
    let anchor = anchor_under(area, Some(&diamond), Point::new(52.0, 52.0), pick());
    let landed = anchor.point(area, Some(&diamond));
    assert!(matches!(anchor, Anchor::Free { .. }), "{anchor:?}");
    assert!(landed.distance(Point::new(50.0, 50.0)) < 0.01, "{landed:?}");
}

/// `TOILE-UI-557`: the reach is a length on screen, so a zoom out widens it
/// on the board.
#[test]
fn the_reach_of_a_dot_holds_on_screen() {
    let far = Point::new(100.0, 24.0);
    assert!(matches!(anchor_under(BOX, None, far, pick()), Anchor::Top));
    let near = Px::<Board>::new(pick().get() / 4.0);
    assert!(matches!(
        anchor_under(BOX, None, Point::new(92.0, 1.0), near),
        Anchor::Free { .. }
    ));
}
