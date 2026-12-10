use super::*;
use ambre_bus::{Instant, PageLoad};
use ambre_core::{Css, Px, Vector};

/// `TOILE-UI-378`, `TOILE-UI-379`: a finger pans the empty board with the select tool,
/// and always with the hand. It grabs what it lands on, and draws with
/// a drawing tool.
#[test]
fn a_finger_pans_the_empty_board_and_grabs_or_draws_otherwise() {
    assert_eq!(finger_role(Tool::Hand, Under::Grabbable), FingerRole::Pans);
    assert_eq!(finger_role(Tool::Select, Under::Empty), FingerRole::Pans);
    assert_eq!(
        finger_role(Tool::Select, Under::Grabbable),
        FingerRole::ActsAsMouse
    );
    assert_eq!(
        finger_role(Tool::Pen, Under::Empty),
        FingerRole::ActsAsMouse
    );
    assert_eq!(
        finger_role(Tool::Draw, Under::Empty),
        FingerRole::ActsAsMouse
    );
}

/// `TOILE-UI-289`: a wheel turned down moves the content up, and one
/// turned right moves it left, as a page scrolls.
#[test]
fn the_wheel_moves_the_content_as_a_page_scrolls() {
    let mut cam = ViewportTransform::new(ambre_draw::Size::new(800.0, 600.0));
    cam.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(2.0);
    let mut kinetic = Kinetic::default();
    let world = Point::new(10.0, 10.0);
    let before = cam.world_to_screen() * world;
    pan_by_wheel(
        &mut cam,
        &mut kinetic,
        Vector::new(Px::<Css>::new(6.0), Px::<Css>::new(12.0)),
        WheelDeltaMode::Pixel,
        Instant::<PageLoad>::new(0.0),
    );
    let after = cam.world_to_screen() * world;
    assert!(
        (after.x - before.x + 6.0).abs() < 1e-6,
        "{before:?} {after:?}"
    );
    assert!(
        (after.y - before.y + 12.0).abs() < 1e-6,
        "{before:?} {after:?}"
    );
}

/// `KINETIC-002`, `KINETIC-009`: a trackpad glide that pauses keeps the
/// board moving at the glide's speed, and a notch of the same size never
/// does.
#[test]
fn a_paused_glide_keeps_the_board_moving_and_a_notch_never_does() {
    let world = Point::new(10.0, 10.0);
    let mut cam = ViewportTransform::new(ambre_draw::Size::new(800.0, 600.0));
    let mut kinetic = Kinetic::default();
    for step in 0..5 {
        pan_by_wheel(
            &mut cam,
            &mut kinetic,
            Vector::new(Px::<Css>::new(0.0), Px::<Css>::new(16.0)),
            WheelDeltaMode::Pixel,
            Instant::<PageLoad>::new(16.0 * f64::from(step)),
        );
    }
    let glided = (cam.world_to_screen() * world).y;
    coast(&mut cam, &mut kinetic, Instant::<PageLoad>::new(64.0));
    assert_eq!(kinetic.speed(), None, "no motion while the glide lasts");
    // The frame past the pause launches the motion, and the next one moves.
    coast(
        &mut cam,
        &mut kinetic,
        Instant::<PageLoad>::new(64.0 + 70.0),
    );
    let vy = kinetic
        .speed()
        .expect("the paused glide carries on")
        .dy
        .get();
    assert!((vy - 1.0).abs() < 0.05, "the glide's speed, {vy}");
    assert!(coast(
        &mut cam,
        &mut kinetic,
        Instant::<PageLoad>::new(64.0 + 86.0)
    ));
    assert!(
        (cam.world_to_screen() * world).y < glided,
        "the content keeps going up"
    );

    let mut cam = ViewportTransform::new(ambre_draw::Size::new(800.0, 600.0));
    let mut kinetic = Kinetic::default();
    for step in 0..5 {
        pan_by_wheel(
            &mut cam,
            &mut kinetic,
            Vector::new(Px::<Css>::new(0.0), Px::<Css>::new(16.0)),
            WheelDeltaMode::Line,
            Instant::<PageLoad>::new(16.0 * f64::from(step)),
        );
    }
    let stepped = (cam.world_to_screen() * world).y;
    assert!(
        !coast(
            &mut cam,
            &mut kinetic,
            Instant::<PageLoad>::new(64.0 + 70.0)
        ),
        "a notch never coasts"
    );
    assert_eq!((cam.world_to_screen() * world).y, stepped);
    assert_eq!(kinetic.speed(), None);
}

/// `TOILE-UI-380`: a view step moves the content by the same screen
/// distance at any zoom. A gesture held at an edge pans towards it.
#[test]
fn a_step_moves_the_same_screen_distance_at_any_zoom() {
    // A notch is a step one for one: 30 px down.
    let step = Kinetic::default().wheel(
        Vector::new(Px::<Css>::ZERO, Px::<Css>::new(30.0)),
        WheelDeltaMode::Line,
        Instant::<PageLoad>::new(0.0),
    );
    for zoom in [0.25, 1.0, 4.0] {
        let mut cam = ViewportTransform::new(ambre_draw::Size::new(800.0, 600.0));
        cam.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(zoom);
        let world = Point::new(10.0, 10.0);
        let before = cam.world_to_screen() * world;
        move_view(&mut cam, step);
        let after = cam.world_to_screen() * world;
        assert!((before.y - after.y - 30.0).abs() < 1e-6, "{zoom}");
    }
    let cam = ViewportTransform::new(ambre_draw::Size::new(800.0, 600.0));
    let still = (EdgeSpeed::NONE, EdgeSpeed::NONE);
    assert_eq!(edge_pan_speed(&cam, Point::new(400.0, 300.0)), still);
    let (sx, sy) = edge_pan_speed(&cam, Point::new(799.0, 2.0));
    assert!(
        sx.get().get() > 0.0 && sy.get().get() < 0.0,
        "{sx:?} {sy:?}"
    );
}
