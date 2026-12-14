use super::*;

fn frame() -> PictureBox {
    PictureBox {
        origin: Point::new(Px::<Doc>::new(100.0), Px::<Doc>::new(200.0)),
        size: Size::new(Px::<Doc>::new(200.0), Px::<Doc>::new(100.0)),
    }
}

fn at(x: f32, y: f32) -> Point<Px<Doc>> {
    Point::new(Px::<Doc>::new(x), Px::<Doc>::new(y))
}

fn moved(x: f32, y: f32) -> Size<Px<Doc>> {
    Size::new(Px::<Doc>::new(x), Px::<Doc>::new(y))
}

/// `PROSE-UI-241`: a corner wins where it meets two sides, the whole of
/// a side grabs its handle, and a point inside the box grabs none.
#[test]
fn a_press_grabs_the_corner_first_then_the_side_then_nothing() {
    let reach = Px::<Doc>::new(8.0);
    let frame = frame();
    assert_eq!(
        handle_at(frame, at(104.0, 197.0), reach),
        Some(PictureHandle::TopLeft)
    );
    assert_eq!(
        handle_at(frame, at(299.0, 301.0), reach),
        Some(PictureHandle::BottomRight)
    );
    assert_eq!(
        handle_at(frame, at(150.0, 203.0), reach),
        Some(PictureHandle::Top)
    );
    assert_eq!(
        handle_at(frame, at(303.0, 230.0), reach),
        Some(PictureHandle::Right)
    );
    assert_eq!(handle_at(frame, at(200.0, 250.0), reach), None);
    assert_eq!(handle_at(frame, at(330.0, 250.0), reach), None);
}

/// `PROSE-UI-242`: a corner keeps the ratio, whichever side moved most,
/// and the opposite corner stays.
#[test]
fn a_corner_keeps_the_ratio_and_the_opposite_corner() {
    let wider = resized(frame(), PictureHandle::BottomRight, moved(100.0, 10.0));
    assert_eq!(wider.size, moved(300.0, 150.0));
    assert_eq!(wider.origin, frame().origin);
    let taller = resized(frame(), PictureHandle::TopLeft, moved(-10.0, -50.0));
    assert_eq!(taller.size, moved(300.0, 150.0));
    assert_eq!(
        (taller.right(), taller.bottom()),
        (frame().right(), frame().bottom())
    );
    assert_eq!(PictureHandle::TopRight.lock(), AspectLock::Locked);
}

/// `PROSE-UI-243`: a side moves that side alone, and a drag past the
/// opposite edge stops at the smallest side.
#[test]
fn a_side_moves_alone_and_stops_at_the_smallest_side() {
    let right = resized(frame(), PictureHandle::Right, moved(50.0, 80.0));
    assert_eq!(right.size, moved(250.0, 100.0));
    assert_eq!(right.origin, frame().origin);
    let top = resized(frame(), PictureHandle::Top, moved(40.0, 30.0));
    assert_eq!(top.size, moved(200.0, 70.0));
    assert_eq!(top.bottom(), frame().bottom());
    let crossed = resized(frame(), PictureHandle::Left, moved(500.0, 0.0));
    assert_eq!(crossed.size, moved(8.0, 100.0));
    assert_eq!(PictureHandle::Bottom.lock(), AspectLock::Free);
}
