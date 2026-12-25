use super::{FIRST_SLIDE, SlideFormat, slide_beside};
use kurbo::{Point, Rect, Size};

/// `TOILE-FEAT-121`: each shape keeps the width of the current slide.
#[test]
fn a_shape_keeps_the_width_of_the_current_slide() {
    let current = Size::new(800.0, 200.0);
    for (format, height) in [
        (SlideFormat::Current, 200.0),
        (SlideFormat::Wide, 450.0),
        (SlideFormat::Standard, 600.0),
    ] {
        assert_eq!(format.size(current), Size::new(800.0, height));
    }
    let a4 = SlideFormat::A4.size(current);
    assert!((a4.width / a4.height - 297.0 / 210.0).abs() < 1e-9);
    assert_eq!(SlideFormat::Wide.size(FIRST_SLIDE), FIRST_SLIDE);
}

/// `TOILE-FEAT-122`: a slide passes what it would cover, in one box after
/// another, and stops in the first room that holds it.
#[test]
fn a_slide_stops_in_the_first_room_that_holds_it() {
    let current = Rect::new(0.0, 0.0, 100.0, 50.0);
    let size = Size::new(100.0, 50.0);
    let at = |taken: &[Rect]| slide_beside(current, size, taken.iter().copied());
    assert_eq!(at(&[current]), Point::new(180.0, 0.0));
    let near = Rect::new(200.0, 40.0, 210.0, 90.0);
    let next = Rect::new(300.0, -20.0, 320.0, 10.0);
    assert_eq!(at(&[next, near]), Point::new(400.0, 0.0));
    let far = Rect::new(500.0, 0.0, 600.0, 50.0);
    assert_eq!(at(&[far, next, near]), Point::new(400.0, 0.0), "it fits");
    let below = Rect::new(150.0, 50.0, 400.0, 90.0);
    assert_eq!(
        at(&[below]),
        Point::new(180.0, 0.0),
        "an edge covers nothing"
    );
}
