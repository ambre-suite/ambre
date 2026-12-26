use super::*;

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect::new(x, y, x + w, y + h)
}

fn two_boxes() -> HashMap<Id<Element>, Rect> {
    let mut m = HashMap::default();
    m.insert(
        Id::<Element>::from_text("a".into()),
        rect(0.0, 0.0, 100.0, 100.0),
    );
    m.insert(
        Id::<Element>::from_text("b".into()),
        rect(300.0, 0.0, 100.0, 100.0),
    );
    m
}

fn ends(c: &Connector, bounds: &HashMap<Id<Element>, Rect>) -> Option<[Point; 2]> {
    c.ends(Standing {
        bounds,
        outlines: &HashMap::default(),
    })
}

fn conn(path_type: PathType) -> Connector {
    Connector {
        id: Id::<id::Connector>::from_text("c".into()),
        from: Id::<Element>::from_text("a".into()),
        from_anch: Anchor::Right,
        to: Id::<Element>::from_text("b".into()),
        to_anch: Anchor::Left,
        path_type,
        arrows: EndCaps {
            start: crate::message::Cap::Plain,
            end: crate::message::Cap::Arrow,
        },
    }
}

#[test]
fn straight_endpoints_are_the_anchors() {
    let b = two_boxes();
    let c = conn(PathType::Straight);
    let path = c.route(ends(&c, &b).unwrap());
    // Starts at the right-center of A, ends at the left-center of B.
    let els: Vec<_> = path.elements().to_vec();
    assert!(matches!(els[0], kurbo::PathEl::MoveTo(p) if p == Point::new(100.0, 50.0)));
    assert!(matches!(els[1], kurbo::PathEl::LineTo(p) if p == Point::new(300.0, 50.0)));
}

#[test]
fn every_path_type_routes() {
    let b = two_boxes();
    for pt in [PathType::Straight, PathType::Elbow, PathType::Curved] {
        let c = conn(pt);
        assert!(c.route(ends(&c, &b).unwrap()).segments().count() > 0);
    }
}

/// `TOILE-045`: the box the cull tests holds the whole routed outline, for
/// every path kind and every pair of sides, the bulging curve included.
#[test]
fn the_hull_holds_the_routed_path() {
    use kurbo::Shape;
    let mut b = two_boxes();
    b.insert(
        Id::<Element>::from_text("b".into()),
        rect(300.0, 250.0, 100.0, 100.0),
    );
    let sides = [
        Anchor::Top,
        Anchor::Bottom,
        Anchor::Left,
        Anchor::Right,
        Anchor::Center,
    ];
    for pt in [PathType::Straight, PathType::Elbow, PathType::Curved] {
        for from_anch in sides {
            for to_anch in sides {
                let c = Connector {
                    from_anch,
                    to_anch,
                    ..conn(pt)
                };
                let hull = c.hull(ends(&c, &b).unwrap()).inflate(1e-9, 1e-9);
                let outline = c.route(ends(&c, &b).unwrap()).bounding_box();
                assert_eq!(
                    hull.union(outline),
                    hull,
                    "{pt:?} {from_anch:?} {to_anch:?}"
                );
            }
        }
    }
}

#[test]
fn missing_endpoint_yields_none() {
    let mut b = two_boxes();
    b.remove(&Id::<Element>::from_text("b".into()));
    assert!(ends(&conn(PathType::Straight), &b).is_none());
}

/// `TOILE-381`: an elbow leaves each end along its side. Two ends on one axis
/// meet half-way, and two ends on crossed axes meet at one corner.
#[test]
fn an_elbow_leaves_each_end_along_its_side() {
    let mut b = two_boxes();
    b.insert(
        Id::<Element>::from_text("b".into()),
        rect(300.0, 250.0, 100.0, 100.0),
    );
    for (from_anch, to_anch, bends) in [
        (
            Anchor::Right,
            Anchor::Left,
            vec![(200.0, 50.0), (200.0, 300.0)],
        ),
        (
            Anchor::Bottom,
            Anchor::Top,
            vec![(50.0, 175.0), (350.0, 175.0)],
        ),
        (Anchor::Right, Anchor::Top, vec![(350.0, 50.0)]),
        (Anchor::Bottom, Anchor::Left, vec![(50.0, 300.0)]),
    ] {
        let c = Connector {
            from_anch,
            to_anch,
            ..conn(PathType::Elbow)
        };
        let path = c.route(ends(&c, &b).unwrap());
        let mut points: Vec<Point> = path
            .elements()
            .iter()
            .filter_map(|e| e.end_point())
            .collect();
        points.dedup();
        let bends: Vec<Point> = bends.into_iter().map(Point::from).collect();
        assert_eq!(
            points[1..points.len() - 1],
            bends,
            "{from_anch:?} {to_anch:?}"
        );
    }
}
