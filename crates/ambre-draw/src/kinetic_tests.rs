use super::*;
use ambre_core::{Instant, PageLoad};

/// The canvas point at `(x, y)`.
fn pt(x: f32, y: f32) -> Point<Px<View>> {
    Point::new(Px::<View>::new(x), Px::<View>::new(y))
}

/// A wheel delta of `(dx, dy)` CSS pixels.
fn px(dx: f32, dy: f32) -> Vector<Px<Css>> {
    Vector::new(
        ambre_core::Px::<ambre_core::Css>::new(dx),
        ambre_core::Px::<ambre_core::Css>::new(dy),
    )
}

/// Pan up at 2 px/ms on y, 1 px/ms on x, and lift.
fn flicked() -> Kinetic {
    let mut kinetic = Kinetic::default();
    kinetic.press(pt(100.0, 600.0), Instant::<PageLoad>::new(0.0));
    for step in 1..=5 {
        let t = 16.0 * f64::from(step);
        kinetic.sample(
            pt(100.0 - 16.0 * step as f32, 600.0 - 32.0 * step as f32),
            Instant::<PageLoad>::new(t),
        );
    }
    assert_eq!(
        kinetic.release(Instant::<PageLoad>::new(80.0)),
        Release::Fling
    );
    kinetic
}

/// `KINETIC-003`: a pointer that stays inside the slop is a tap and
/// moves nothing.
#[test]
fn a_pointer_inside_the_slop_is_a_tap_and_moves_nothing() {
    let mut kinetic = Kinetic::default();
    kinetic.press(pt(10.0, 20.0), Instant::<PageLoad>::new(0.0));
    assert_eq!(
        kinetic.sample(pt(13.0, 24.0), Instant::<PageLoad>::new(10.0)),
        None
    );
    assert_eq!(
        kinetic.release(Instant::<PageLoad>::new(20.0)),
        Release::Tap { at: pt(10.0, 20.0) }
    );
    assert!(!kinetic.moving());
    assert_eq!(kinetic.tick(Instant::<PageLoad>::new(36.0)), None);
}

/// `KINETIC-014`: a press held inside the slop past the delay is a long
/// press, said once. It then pans nothing and taps nothing, and a pan
/// never becomes one.
#[test]
fn a_press_held_inside_the_slop_is_a_long_press_and_no_tap() {
    let mut kinetic = Kinetic::default();
    kinetic.press(pt(10.0, 20.0), Instant::<PageLoad>::new(0.0));
    assert_eq!(
        kinetic.sample(pt(13.0, 24.0), Instant::<PageLoad>::new(100.0)),
        None
    );
    assert_eq!(
        kinetic.held(Instant::<PageLoad>::new(LONG_PRESS.get() - 1.0)),
        None
    );
    assert_eq!(
        kinetic.held(Instant::<PageLoad>::new(LONG_PRESS.get())),
        Some(pt(10.0, 20.0))
    );
    assert_eq!(
        kinetic.held(Instant::<PageLoad>::new(LONG_PRESS.get() + 100.0)),
        None
    );
    assert_eq!(
        kinetic.sample(
            pt(60.0, 90.0),
            Instant::<PageLoad>::new(LONG_PRESS.get() + 120.0)
        ),
        None
    );
    assert_eq!(
        kinetic.release(Instant::<PageLoad>::new(LONG_PRESS.get() + 200.0)),
        Release::Rest
    );
    assert!(!kinetic.moving());

    kinetic.press(pt(10.0, 20.0), Instant::<PageLoad>::new(0.0));
    assert!(
        kinetic
            .sample(pt(10.0, 60.0), Instant::<PageLoad>::new(16.0))
            .is_some()
    );
    assert_eq!(
        kinetic.held(Instant::<PageLoad>::new(LONG_PRESS.get())),
        None
    );
    assert_eq!(
        Kinetic::default().held(Instant::<PageLoad>::new(LONG_PRESS.get())),
        None
    );
}

/// `KINETIC-001`: a drag moves the view as a pan past the slop does, the
/// content going with the pointer.
#[test]
fn a_drag_moves_the_view_as_a_pan_past_the_slop_does() {
    let mut kinetic = Kinetic::default();
    kinetic.press(pt(0.0, 0.0), Instant::<PageLoad>::new(0.0));
    let panned = kinetic.sample(pt(-12.0, 30.0), Instant::<PageLoad>::new(16.0));
    let dragged = ScrollStep::dragged(pt(0.0, 0.0), pt(-12.0, 30.0));
    assert_eq!(panned, Some(dragged));
    assert_eq!((dragged.x().get(), dragged.y().get()), (12.0, -30.0));
}

/// `KINETIC-004`: a pan released carries on at the speed of its last
/// window, on both axes; one released at rest leaves nothing.
#[test]
fn a_pan_released_carries_on_at_the_speed_of_its_last_window() {
    let kinetic = flicked();
    let speed = kinetic.speed().expect("a motion");
    let (sx, sy) = (speed.dx.get(), speed.dy.get());
    assert!(
        (sx - 1.0).abs() < 1e-3 && (sy - 2.0).abs() < 1e-3,
        "{sx} {sy}"
    );
    // The view follows the pointer while it pans.
    let mut kinetic = Kinetic::default();
    kinetic.press(pt(0.0, 0.0), Instant::<PageLoad>::new(0.0));
    let step = ScrollStep {
        x: Px::<View>::new(0.0),
        y: Px::<View>::new(20.0),
    };
    assert_eq!(
        kinetic.sample(pt(0.0, -20.0), Instant::<PageLoad>::new(16.0)),
        Some(step)
    );
    // Held still for longer than the window, then lifted: no motion.
    assert_eq!(
        kinetic.release(Instant::<PageLoad>::new(400.0)),
        Release::Rest
    );
    assert!(!kinetic.moving());
}

/// `KINETIC-005`: each tick moves less than the one before, and the
/// motion stops below the stop speed.
#[test]
fn each_tick_moves_less_and_the_motion_stops() {
    let mut kinetic = flicked();
    assert_eq!(
        kinetic.tick(Instant::<PageLoad>::new(80.0)),
        Some(ScrollStep::ZERO)
    );
    let (mut now, mut last) = (80.0, f32::INFINITY);
    while let Some(step) = kinetic.tick(Instant::<PageLoad>::new(now + 16.0)) {
        let dy = step.y().get();
        now += 16.0;
        assert!(dy > 0.0 && dy < last, "{dy} after {last}");
        last = dy;
        assert!(now < 10_000.0, "the motion stops");
    }
    assert!(!kinetic.moving());
    // A stalled frame takes one bounded step.
    let mut kinetic = flicked();
    kinetic.tick(Instant::<PageLoad>::new(80.0));
    let dy = kinetic
        .tick(Instant::<PageLoad>::new(5_080.0))
        .expect("a step")
        .y()
        .get();
    assert!(dy <= ViewSpeed::new(2.0).over(MAX_STEP).get() + 1e-3);
}

/// `KINETIC-006`: a press or an edge the application met stops the
/// motion, and no tick moves after.
#[test]
fn a_press_or_an_edge_stops_the_motion() {
    let mut kinetic = flicked();
    kinetic.tick(Instant::<PageLoad>::new(80.0));
    kinetic.press(pt(0.0, 0.0), Instant::<PageLoad>::new(90.0));
    assert!(!kinetic.moving());
    assert_eq!(kinetic.tick(Instant::<PageLoad>::new(106.0)), None);
    let mut kinetic = flicked();
    kinetic.stop();
    assert_eq!(kinetic.tick(Instant::<PageLoad>::new(96.0)), None);
}

/// `KINETIC-002`, `KINETIC-009`: a glide that pauses carries on; a notch never starts a
/// motion and stops one under way.
#[test]
fn a_glide_that_pauses_carries_on_and_a_notch_never_does() {
    let mut kinetic = Kinetic::default();
    for step in 0..6 {
        let t = 8.0 * f64::from(step);
        let step = ScrollStep {
            x: Px::<View>::new(0.0),
            y: Px::<View>::new(12.0),
        };
        assert_eq!(
            kinetic.wheel(
                px(0.0, 12.0),
                WheelDeltaMode::Pixel,
                Instant::<PageLoad>::new(t)
            ),
            step
        );
    }
    // Inside the gap the glide waits; past it the motion starts.
    assert_eq!(
        kinetic.tick(Instant::<PageLoad>::new(60.0)),
        Some(ScrollStep::ZERO)
    );
    assert_eq!(
        kinetic.tick(Instant::<PageLoad>::new(110.0)),
        Some(ScrollStep::ZERO)
    );
    let dy = kinetic
        .tick(Instant::<PageLoad>::new(126.0))
        .expect("a motion")
        .y()
        .get();
    assert!(dy > 0.0, "{dy}");
    // A notch stops it, moves one for one, and leaves nothing behind.
    let notch = ScrollStep {
        x: Px::<View>::new(0.0),
        y: Px::<View>::new(100.0),
    };
    assert_eq!(
        kinetic.wheel(
            px(0.0, 100.0),
            WheelDeltaMode::Pixel,
            Instant::<PageLoad>::new(130.0)
        ),
        notch
    );
    assert!(!kinetic.moving());
    assert_eq!(kinetic.tick(Instant::<PageLoad>::new(300.0)), None);
    kinetic.wheel(
        px(0.0, 3.0),
        WheelDeltaMode::Line,
        Instant::<PageLoad>::new(400.0),
    );
    assert_eq!(kinetic.tick(Instant::<PageLoad>::new(600.0)), None);
    // A glide that dies out slowly leaves no motion.
    kinetic.wheel(
        px(0.0, 0.5),
        WheelDeltaMode::Pixel,
        Instant::<PageLoad>::new(700.0),
    );
    assert_eq!(kinetic.tick(Instant::<PageLoad>::new(800.0)), None);
}

/// `KINETIC-010`: a cancelled pan leaves no tap and no motion, even one
/// that moved fast.
#[test]
fn a_cancelled_pan_leaves_no_tap_and_no_motion() {
    let mut kinetic = Kinetic::default();
    kinetic.press(pt(100.0, 600.0), Instant::<PageLoad>::new(0.0));
    for step in 1..=5 {
        let t = 16.0 * f64::from(step);
        kinetic.sample(
            pt(100.0, 600.0 - 32.0 * step as f32),
            Instant::<PageLoad>::new(t),
        );
    }
    kinetic.cancel();
    assert!(!kinetic.pressed() && !kinetic.moving());
    assert_eq!(
        kinetic.release(Instant::<PageLoad>::new(90.0)),
        Release::Rest
    );
    assert_eq!(kinetic.tick(Instant::<PageLoad>::new(96.0)), None);
    // A tap cancelled before it lifts is no tap either.
    kinetic.press(pt(10.0, 10.0), Instant::<PageLoad>::new(200.0));
    kinetic.cancel();
    assert_eq!(
        kinetic.release(Instant::<PageLoad>::new(210.0)),
        Release::Rest
    );
}

/// `KINETIC-007`: the edge speed is zero away from the edges, grows with
/// depth, and is capped.
#[test]
fn the_edge_speed_grows_with_depth_and_is_capped() {
    let px = Px::<View>::new;
    let extent = px(900.0);
    assert_eq!(edge_speed(px(400.0), extent), ViewSpeed::ZERO);
    assert_eq!(edge_speed(EDGE_BAND, extent), ViewSpeed::ZERO);
    let (near, deeper) = (edge_speed(px(880.0), extent), edge_speed(px(890.0), extent));
    assert!(ViewSpeed::ZERO < near && near < deeper);
    assert!(edge_speed(px(10.0), extent) < ViewSpeed::ZERO);
    let cap = EDGE_DEPTH.per(EDGE_SPAN);
    assert_eq!(cap, ViewSpeed::new(2.0));
    assert_eq!(edge_speed(px(5_000.0), extent), cap);
    assert_eq!(edge_speed(px(-5_000.0), extent), -cap);
}
