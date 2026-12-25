use super::*;

/// `CANVAS-114`: a picture across an edge of the clip is drawn inside it
/// alone, and samples the matching part of its texture. One past the clip
/// draws nothing, and a turned one stays whole.
#[test]
fn a_picture_is_trimmed_to_the_clip() {
    let corners = |[tl, tr, br, bl]: [(f32, f32); 4]| {
        [tl, tr, br, bl].map(|(x, y)| Point::new(Px::<View>::new(x), Px::<View>::new(y)))
    };
    let upright = corners([(10.0, 0.0), (50.0, 0.0), (50.0, 80.0), (10.0, 80.0)]);
    let clip = Some(Rect::new(20.0, 0.0, 100.0, 60.0));
    let (at, uv) = trimmed_picture(upright, clip).expect("a part shows");
    assert_eq!(
        at,
        corners([(20.0, 0.0), (50.0, 0.0), (50.0, 60.0), (20.0, 60.0)])
    );
    let read = |p: Point<Px<Uv>>| (p.x.get(), p.y.get());
    assert_eq!((read(uv.min), read(uv.max)), ((0.25, 0.0), (1.0, 0.75)));

    let whole = Some((upright, UvBox::WHOLE));
    assert_eq!(trimmed_picture(upright, None), whole);
    let past = Some(Rect::new(0.0, 80.0, 100.0, 90.0));
    assert_eq!(trimmed_picture(upright, past), None);
    let turned = corners([(30.0, 0.0), (60.0, 30.0), (30.0, 60.0), (0.0, 30.0)]);
    assert_eq!(trimmed_picture(turned, clip), Some((turned, UvBox::WHOLE)));
}
