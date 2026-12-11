use super::*;
use ambre_bus::{Instant, PageLoad};

fn grid() -> TrameUiState {
    TrameUiState::new(Px::<Surface>::new(1200.0), Px::<Surface>::new(800.0))
}

/// `KINETIC-002`, `KINETIC-009`: a trackpad glide that pauses keeps the
/// grid moving at the glide's speed, and a notch of the same size never
/// does.
#[test]
fn a_paused_glide_keeps_the_grid_moving_and_a_notch_never_does() {
    let (mut g, mut s) = (grid(), GridScroll::default());
    for step in 0..5 {
        s.wheel(
            &mut g,
            WheelDelta::pixels(ambre_core::Vector::new(
                ambre_canvas::WheelAmount::new(0.0),
                ambre_canvas::WheelAmount::new(16.0),
            )),
            Instant::<PageLoad>::new(16.0 * f64::from(step)),
        );
    }
    let glided = g.top_row;
    s.tick(&mut g, Instant::<PageLoad>::new(64.0));
    assert_eq!(s.speed(), None, "no motion while the glide lasts");
    // The frame past the pause launches the motion, and later ones move.
    s.tick(&mut g, Instant::<PageLoad>::new(64.0 + 70.0));
    let vy = s.speed().expect("the paused glide carries on").dy.get();
    assert!((vy - 1.0).abs() < 0.05, "the glide's speed, {vy}");
    let mut now = 64.0 + 70.0;
    while g.top_row == glided {
        now += 16.0;
        s.tick(&mut g, Instant::<PageLoad>::new(now));
        assert!(now < 2_000.0, "the coast reaches a whole row");
    }

    let (mut g, mut s) = (grid(), GridScroll::default());
    for step in 0..5 {
        s.wheel(
            &mut g,
            WheelDelta::new(
                ambre_core::Vector::new(
                    ambre_canvas::WheelAmount::new(0.0),
                    ambre_canvas::WheelAmount::new(16.0),
                ),
                ambre_canvas::WheelDeltaMode::Line,
            ),
            Instant::<PageLoad>::new(16.0 * f64::from(step)),
        );
    }
    let stepped = g.top_row;
    assert!(
        matches!(
            s.tick(&mut g, Instant::<PageLoad>::new(64.0 + 70.0)),
            ScrollOutcome::Idle
        ),
        "a notch never coasts"
    );
    assert_eq!(g.top_row, stepped);
    assert_eq!(s.speed(), None);
}
