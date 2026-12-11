use super::*;
use kurbo::Rect;

/// Total signed area magnitude of a flattened path (shoelace per subpath),
/// used to compare boolean results without depending on vertex order.
fn path_area(path: &BezPath) -> f64 {
    let mut total = 0.0;
    let mut start = Point::ZERO;
    let mut prev = Point::ZERO;
    let mut acc = 0.0;
    let close = |acc: &mut f64, total: &mut f64| {
        *total += (*acc / 2.0).abs();
        *acc = 0.0;
    };
    for el in path.elements() {
        match el {
            PathEl::MoveTo(p) => {
                start = *p;
                prev = *p;
            }
            PathEl::LineTo(p) => {
                acc += prev.x * p.y - p.x * prev.y;
                prev = *p;
            }
            PathEl::ClosePath => {
                acc += prev.x * start.y - start.x * prev.y;
                close(&mut acc, &mut total);
                prev = start;
            }
            _ => {}
        }
    }
    close(&mut acc, &mut total);
    total
}

fn rect_path(r: Rect) -> BezPath {
    let mut p = BezPath::new();
    p.move_to((r.x0, r.y0));
    p.line_to((r.x1, r.y0));
    p.line_to((r.x1, r.y1));
    p.line_to((r.x0, r.y1));
    p.close_path();
    p
}

// Two unit squares overlapping in a 5x10 strip: a=[0,10]x[0,10], b=[5,15]x[0,10].
fn overlapping() -> (BezPath, BezPath) {
    (
        rect_path(Rect::new(0.0, 0.0, 10.0, 10.0)),
        rect_path(Rect::new(5.0, 0.0, 15.0, 10.0)),
    )
}

#[test]
fn union_area_is_combined_minus_overlap() {
    let (a, b) = overlapping();
    let out = boolean_op(BoolOp::Union, &[a, b], FLATTEN_TOL);
    // 100 + 100 - 50 overlap = 150.
    assert!(
        (path_area(&out) - 150.0).abs() < 1e-6,
        "{}",
        path_area(&out)
    );
}

#[test]
fn intersect_area_is_overlap() {
    let (a, b) = overlapping();
    let out = boolean_op(BoolOp::Intersect, &[a, b], FLATTEN_TOL);
    // The 5x10 overlap strip.
    assert!((path_area(&out) - 50.0).abs() < 1e-6, "{}", path_area(&out));
}

#[test]
fn subtract_removes_the_clip() {
    let (a, b) = overlapping();
    let out = boolean_op(BoolOp::Subtract, &[a, b], FLATTEN_TOL);
    // a (100) minus the 50 overlap = 50.
    assert!((path_area(&out) - 50.0).abs() < 1e-6, "{}", path_area(&out));
}

#[test]
fn exclude_is_symmetric_difference() {
    let (a, b) = overlapping();
    let out = boolean_op(BoolOp::Exclude, &[a, b], FLATTEN_TOL);
    // 150 union minus 50 overlap = 100 (two disjoint 5x10 wings).
    assert!(
        (path_area(&out) - 100.0).abs() < 1e-6,
        "{}",
        path_area(&out)
    );
}

#[test]
fn union_of_disjoint_keeps_both() {
    let a = rect_path(Rect::new(0.0, 0.0, 10.0, 10.0));
    let b = rect_path(Rect::new(20.0, 0.0, 30.0, 10.0));
    let out = boolean_op(BoolOp::Union, &[a, b], FLATTEN_TOL);
    assert!(
        (path_area(&out) - 200.0).abs() < 1e-6,
        "{}",
        path_area(&out)
    );
}

#[test]
fn intersect_of_disjoint_is_empty() {
    let a = rect_path(Rect::new(0.0, 0.0, 10.0, 10.0));
    let b = rect_path(Rect::new(20.0, 0.0, 30.0, 10.0));
    let out = boolean_op(BoolOp::Intersect, &[a, b], FLATTEN_TOL);
    assert!(out.elements().is_empty(), "expected empty result");
}

#[test]
fn subtract_folds_over_multiple_clips() {
    // a minus b minus c: a=[0,30]x[0,10], b removes [0,10], c removes [20,30].
    let a = rect_path(Rect::new(0.0, 0.0, 30.0, 10.0));
    let b = rect_path(Rect::new(0.0, 0.0, 10.0, 10.0));
    let c = rect_path(Rect::new(20.0, 0.0, 30.0, 10.0));
    let out = boolean_op(BoolOp::Subtract, &[a, b, c], FLATTEN_TOL);
    // Only the middle [10,20]x[0,10] strip survives = 100.
    assert!(
        (path_area(&out) - 100.0).abs() < 1e-6,
        "{}",
        path_area(&out)
    );
}

#[test]
fn fewer_than_two_paths_is_empty() {
    let a = rect_path(Rect::new(0.0, 0.0, 10.0, 10.0));
    assert!(
        boolean_op(BoolOp::Union, &[a], FLATTEN_TOL)
            .elements()
            .is_empty()
    );
    assert!(
        boolean_op(BoolOp::Union, &[], FLATTEN_TOL)
            .elements()
            .is_empty()
    );
}

#[test]
fn deterministic_across_runs() {
    let (a, b) = overlapping();
    let first = boolean_op(BoolOp::Union, &[a.clone(), b.clone()], FLATTEN_TOL);
    let second = boolean_op(BoolOp::Union, &[a, b], FLATTEN_TOL);
    assert_eq!(first.to_svg(), second.to_svg());
}

/// `TOILE-FEAT-112`: a tolerance that would ask kurbo for unbounded points
/// is refused.
#[test]
fn a_flatten_tolerance_is_finite_and_positive() {
    for bad in [0.0, -0.25, f64::NAN, f64::INFINITY] {
        assert_eq!(FlattenTol::new(Px::<Board>::new(bad)), None, "{bad}");
    }
    assert_eq!(FlattenTol::new(Px::<Board>::new(0.25)), Some(FLATTEN_TOL));
}
