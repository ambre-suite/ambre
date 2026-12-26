use super::*;
use crate::message::{ElementKind, ElementStyle, FlowShape, ShapeKind};
use ambre_core::StoredBoard;
use ambre_draw::Affine;

/// A hit under the camera at zoom 1.
fn hit(e: &DisplayElement, p: Point) -> bool {
    exact_hit(e, p, pick_floor(&ViewportTransform::default()))
}

fn elem(geom: DisplayGeom, bounds: Rect, transform: Affine) -> DisplayElement {
    DisplayElement {
        id: Id::<Element>::from_text("p_1".to_owned()),
        kind: ElementKind::Shape(ShapeKind::Rect),
        transform,
        bounds,
        locked: crate::message::LockState::Unlocked,
        style: ElementStyle::default(),
        geom,
        link: None,
        group: None,
        frame: None,
    }
}

#[test]
fn rect_inside_and_outside() {
    let e = elem(
        DisplayGeom::Rect(String::new().into()),
        Rect::new(0.0, 0.0, 100.0, 50.0),
        Affine::IDENTITY,
    );
    assert!(hit(&e, Point::new(50.0, 25.0)));
    assert!(!hit(&e, Point::new(150.0, 25.0)));
}

#[test]
fn rotated_rect_uses_local_frame() {
    let bounds = Rect::new(-50.0, -10.0, 50.0, 10.0);
    // Rotate 90 degrees about the origin (the AABB center).
    let t = Affine::rotate(std::f64::consts::FRAC_PI_2);
    let e = elem(DisplayGeom::Rect(String::new().into()), bounds, t);
    // A point far along +y in world space maps back into the wide local rect.
    assert!(hit(&e, Point::new(0.0, 40.0)));
    assert!(!hit(&e, Point::new(40.0, 0.0)));
}

#[test]
fn ellipse_corner_is_a_miss() {
    let e = elem(
        DisplayGeom::Ellipse(String::new().into()),
        Rect::new(0.0, 0.0, 100.0, 100.0),
        Affine::IDENTITY,
    );
    assert!(hit(&e, Point::new(50.0, 50.0))); // center
    assert!(!hit(&e, Point::new(5.0, 5.0))); // corner outside the disc
}

#[test]
fn triangle_fill() {
    let e = elem(
        DisplayGeom::Triangle(String::new().into()),
        Rect::new(0.0, 0.0, 100.0, 100.0),
        Affine::IDENTITY,
    );
    assert!(hit(&e, Point::new(50.0, 80.0))); // near the base center
    assert!(!hit(&e, Point::new(5.0, 5.0))); // top corner, outside apex
}

/// `TOILE-UI-005`: a flow shape is hit inside its outline, and missed in the
/// corner of its box the outline leaves out.
#[test]
fn a_flow_shape_is_hit_inside_its_outline_alone() {
    let bounds = Rect::new(0.0, 0.0, 100.0, 60.0);
    for (shape, inside, outside) in [
        (FlowShape::Diamond, (50.0, 2.0), (20.0, 5.0)),
        (FlowShape::Parallelogram, (98.0, 2.0), (2.0, 2.0)),
        (FlowShape::Cylinder, (50.0, 1.0), (2.0, 2.0)),
        (FlowShape::Hexagon, (1.0, 30.0), (3.0, 3.0)),
    ] {
        let e = elem(
            DisplayGeom::Flow(shape, String::new().into()),
            bounds,
            Affine::IDENTITY,
        );
        assert!(hit(&e, bounds.center()), "{shape:?} at its centre");
        assert!(hit(&e, inside.into()), "{shape:?} at {inside:?}");
        assert!(!hit(&e, outside.into()), "{shape:?} at {outside:?}");
    }
}

/// `TOILE-UI-534`: a flow shape paints inside its box and touches each of its
/// four sides. The lid of a cylinder adds no hole to the fill.
#[test]
fn a_flow_shape_fills_its_box_with_no_hole() {
    use kurbo::Shape as _;
    let bounds = Rect::new(10.0, 20.0, 110.0, 80.0);
    for shape in [
        FlowShape::Diamond,
        FlowShape::Parallelogram,
        FlowShape::Cylinder,
        FlowShape::Hexagon,
    ] {
        let painted = crate::ui::walk::flow_path(shape, bounds);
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
                    flow_outline(shape, bounds).winding(at) != 0,
                    "{shape:?} at {at:?}"
                );
            }
        }
    }
}

#[test]
fn open_path_hits_near_the_stroke_only() {
    let mut p = BezPath::new();
    p.move_to((0.0, 0.0));
    p.line_to((100.0, 0.0));
    let mut e = elem(
        DisplayGeom::Path(p),
        Rect::new(0.0, 0.0, 100.0, 0.0),
        Affine::IDENTITY,
    );
    e.style.stroke_w = Px::<StoredBoard>::new(2.0);
    assert!(hit(&e, Point::new(50.0, 1.0))); // on the line
    assert!(!hit(&e, Point::new(50.0, 40.0))); // far from it
}

#[test]
fn stroke_proximity() {
    let e = elem(
        DisplayGeom::Stroke(vec![
            Point::new(0.0, 0.0),
            Point::new(50.0, 50.0),
            Point::new(100.0, 0.0),
        ]),
        Rect::new(0.0, 0.0, 100.0, 50.0),
        Affine::IDENTITY,
    );
    assert!(hit(&e, Point::new(25.0, 25.0)));
    assert!(!hit(&e, Point::new(90.0, 45.0)));
}

/// `TOILE-UI-225`: a hairline is hit three screen pixels off its line and
/// missed six pixels off, at every zoom the camera allows.
#[test]
fn a_hairline_is_hit_within_the_same_screen_reach_at_every_zoom() {
    let mut line = BezPath::new();
    line.move_to((0.0, 0.0));
    line.line_to((1000.0, 0.0));
    let mut e = elem(
        DisplayGeom::Path(line),
        Rect::new(0.0, 0.0, 1000.0, 0.0),
        Affine::IDENTITY,
    );
    e.style.stroke_w = Px::<StoredBoard>::new(0.5);
    let mut cam = ViewportTransform::default();
    use super::super::viewport::{MAX_ZOOM, MIN_ZOOM};
    for zoom in [MIN_ZOOM.get(), 0.5, 1.0, 4.0, MAX_ZOOM.get()] {
        cam.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(zoom);
        let pick = pick_floor(&cam);
        // `px` screen pixels off the line, in world units at this zoom.
        let off = |px: f64| Point::new(500.0, px / zoom);
        assert!(exact_hit(&e, off(3.0), pick), "3 px off at zoom {zoom}");
        assert!(!exact_hit(&e, off(6.0), pick), "6 px off at zoom {zoom}");
    }
}

#[test]
fn group_never_hits() {
    let e = elem(
        DisplayGeom::Group,
        Rect::new(0.0, 0.0, 100.0, 100.0),
        Affine::IDENTITY,
    );
    assert!(!hit(&e, Point::new(50.0, 50.0)));
}

#[test]
fn locked_never_hits() {
    let mut e = elem(
        DisplayGeom::Rect(String::new().into()),
        Rect::new(0.0, 0.0, 100.0, 50.0),
        Affine::IDENTITY,
    );
    e.locked = crate::message::LockState::Locked;
    assert!(!hit(&e, Point::new(50.0, 25.0)));
}

#[test]
fn topmost_wins_front_to_back() {
    let back = DisplayNode::Element({
        let mut e = elem(
            DisplayGeom::Rect(String::new().into()),
            Rect::new(0.0, 0.0, 100.0, 100.0),
            Affine::IDENTITY,
        );
        e.id = Id::<Element>::from_text("back".to_owned());
        e
    });
    let front = DisplayNode::Element({
        let mut e = elem(
            DisplayGeom::Rect(String::new().into()),
            Rect::new(0.0, 0.0, 100.0, 100.0),
            Affine::IDENTITY,
        );
        e.id = Id::<Element>::from_text("front".to_owned());
        e
    });
    let nodes = vec![back, front];
    assert_eq!(
        hit_topmost(
            &nodes,
            Point::new(50.0, 50.0),
            pick_floor(&ViewportTransform::default())
        ),
        Some(Id::<Element>::from_text("front".to_owned()))
    );
}

#[test]
fn marquee_selects_covered_elements() {
    let a = DisplayNode::Element({
        let mut e = elem(
            DisplayGeom::Rect(String::new().into()),
            Rect::new(10.0, 10.0, 40.0, 40.0),
            Affine::IDENTITY,
        );
        e.id = Id::<Element>::from_text("a".to_owned());
        e
    });
    let b = DisplayNode::Element({
        let mut e = elem(
            DisplayGeom::Rect(String::new().into()),
            Rect::new(500.0, 500.0, 540.0, 540.0),
            Affine::IDENTITY,
        );
        e.id = Id::<Element>::from_text("b".to_owned());
        e
    });
    let hits = marquee_hits(&[a, b], Rect::new(0.0, 0.0, 100.0, 100.0));
    assert_eq!(hits, vec![Id::<Element>::from_text("a".to_owned())]);
}

/// `TOILE-UI-238`: a marquee takes neither a locked element nor a group
/// node, even when it covers both whole. The free element beside them is
/// still taken.
#[test]
fn a_marquee_skips_a_locked_element_and_a_group_node() {
    let node = |id: &str, geom: DisplayGeom, locked: crate::message::LockState| {
        let mut e = elem(geom, Rect::new(10.0, 10.0, 40.0, 40.0), Affine::IDENTITY);
        e.id = Id::<Element>::from_text(id.to_owned());
        e.locked = locked;
        DisplayNode::Element(e)
    };
    let nodes = [
        node(
            "locked",
            DisplayGeom::Rect(String::new().into()),
            crate::message::LockState::Locked,
        ),
        node(
            "group",
            DisplayGeom::Group,
            crate::message::LockState::Unlocked,
        ),
        node(
            "free",
            DisplayGeom::Rect(String::new().into()),
            crate::message::LockState::Unlocked,
        ),
    ];
    let hits = marquee_hits(&nodes, Rect::new(0.0, 0.0, 100.0, 100.0));
    assert_eq!(hits, vec![Id::<Element>::from_text("free".to_owned())]);
}

/// `TOILE-UI-237`: a rotated element is judged by the shape the user sees,
/// not by the unrotated bounds. A long rect rotated 90 degrees is tall and
/// thin, so a marquee over the unrotated tip must miss it.
#[test]
fn marquee_judges_a_rotated_element_by_its_rotated_box() {
    let tilted = DisplayNode::Element({
        let mut e = elem(
            DisplayGeom::Rect(String::new().into()),
            Rect::new(-50.0, -5.0, 50.0, 5.0),
            Affine::rotate(std::f64::consts::FRAC_PI_2),
        );
        e.id = Id::<Element>::from_text("tilted".to_owned());
        e
    });
    // Over the unrotated tip (x 40..55): off the rotated shape, a miss.
    let miss = marquee_hits(
        std::slice::from_ref(&tilted),
        Rect::new(40.0, -1.0, 55.0, 1.0),
    );
    assert!(miss.is_empty(), "the rotated shape is not there");
    // Covering the rotated shape (now tall) takes it.
    let hit = marquee_hits(
        std::slice::from_ref(&tilted),
        Rect::new(-10.0, -60.0, 10.0, 60.0),
    );
    assert_eq!(hit, vec![Id::<Element>::from_text("tilted".to_owned())]);
}
