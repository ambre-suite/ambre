use super::*;
use kurbo::Affine;

/// `TOILE-UI-554`: the box of a line joins the press and the release, whichever
/// way the user drags.
#[test]
fn a_line_joins_its_two_ends_in_each_direction() {
    let a = Point::new(40.0, -30.0);
    for b in [
        (90.0, 10.0),
        (90.0, -70.0),
        (-10.0, 10.0),
        (-10.0, -70.0),
        (90.0, -30.0),
        (40.0, 80.0),
    ] {
        let b = Point::from(b);
        let line = DrawnArea::line(a, b);
        let turn = Affine::rotate_about(line.turn.get(), line.rect.center());
        let ends = [(line.rect.x0, a), (line.rect.x1, b)];
        for (x, end) in ends {
            assert!(
                (turn * Point::new(x, line.rect.y0)).distance(end) < 1e-9,
                "{b:?}"
            );
        }
        assert_eq!(line.rect.height(), 0.0);
    }
}

/// `TOILE-UI-554`: a rectangle and a rounded one share a kind and not a corner.
#[test]
fn a_rounded_rectangle_is_a_rectangle_with_a_corner() {
    assert_eq!(DrawnShape::Rectangle.kind(), DrawnShape::Rounded.kind());
    assert_eq!(
        DrawnShape::Rectangle.corner(),
        Some(Px::<StoredBoard>::ZERO)
    );
    assert_eq!(DrawnShape::Rounded.corner(), Some(ROUNDED_CORNER));
    assert_eq!(DrawnShape::Ellipse.corner(), None);
}
