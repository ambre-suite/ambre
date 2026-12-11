use super::{Zoom, ZoomRange, ZoomStep, ladder};
use crate::scale::Scale;
use crate::space::Css;
use crate::space::{Board, Doc, View};
use crate::unit::{Px, Vector};
use proptest::prelude::*;

const PAGE: ZoomRange<Doc> = ZoomRange::new(Scale::positive(0.25), Scale::positive(4.0));
const BOARD: ZoomRange<Board> = ZoomRange::new(Scale::positive(0.1), Scale::positive(10.0));

/// Any number a gesture or a menu could hand in, the hostile ones too.
fn any_factor() -> impl Strategy<Value = f64> {
    prop_oneof![
        -1.0e9f64..1.0e9,
        0.0f64..20.0,
        Just(f64::NAN),
        Just(f64::INFINITY),
        Just(f64::NEG_INFINITY),
        Just(0.0),
        Just(-0.0),
        Just(f64::MIN_POSITIVE),
    ]
}

proptest! {
    /// `ZOOM-002`: whatever the input, the factor lands inside the range,
    /// away from zero.
    #[test]
    fn a_zoom_clamps_to_its_range_whatever_the_input(asked in any_factor()) {
        let zoom = Zoom::at(PAGE, Scale::positive(1.0)).to(Scale::positive(asked));
        prop_assert!(zoom.factor() >= PAGE.floor() && zoom.factor() <= PAGE.ceiling());
        prop_assert!(zoom.factor().get() > 0.0 && zoom.factor().get().is_finite());
    }

    /// A step in never lowers the factor, a step out never raises it, and
    /// both stay inside the range. A step lands on a stop of the ladder.
    #[test]
    fn a_step_moves_along_the_ladder_inside_the_range(asked in any_factor()) {
        let zoom = Zoom::at(BOARD, Scale::positive(asked));
        let up = zoom.step(ZoomStep::In);
        let down = zoom.step(ZoomStep::Out);
        prop_assert!(up.factor() >= zoom.factor());
        prop_assert!(down.factor() <= zoom.factor());
        for moved in [up, down] {
            prop_assert!(moved.factor() >= BOARD.floor() && moved.factor() <= BOARD.ceiling());
            prop_assert!(
                moved == zoom || BOARD.presets().any(|stop| stop == moved.factor()),
                "{moved:?} is no stop"
            );
        }
    }

    /// `ZOOM-005`: a reset lands on one from any factor, in any range
    /// that holds one.
    #[test]
    fn a_reset_returns_to_one(asked in any_factor()) {
        let zoom = Zoom::at(PAGE, Scale::positive(asked)).step(ZoomStep::Reset);
        prop_assert_eq!(zoom.factor(), Scale::ONE);
    }

    /// `ZOOM-003`: the content under the point stays under it. Two paths
    /// agree: the content read before the zoom, and the content read at
    /// the same view point after it.
    #[test]
    fn a_zoom_about_a_point_keeps_the_content_under_it(
        from in 0.1f64..10.0,
        to in any_factor(),
        origin in -1.0e6f64..1.0e6,
        at in 0.0f32..4000.0,
    ) {
        let zoom = Zoom::at(BOARD, Scale::positive(from));
        let at = Px::<View>::new(at);
        let origin = Px::<Board>::new(origin);
        let before = origin + at / zoom.factor();
        let after = zoom.about(Scale::positive(to), origin, at);
        let under = after.origin + at / after.zoom.factor();
        let drift = (under - before).get().abs();
        prop_assert!(drift <= 1.0e-6 * before.get().abs().max(1.0), "{drift}");
    }
}

proptest! {
    /// `ZOOM-004`: a wheel step up zooms in, a step down zooms out, and
    /// no step keeps the factor, at any factor.
    #[test]
    fn a_wheel_step_zooms_the_way_it_turns(from in 0.1f64..10.0, dy in 1.0f32..2000.0) {
        let zoom = Zoom::at(BOARD, Scale::positive(from));
        prop_assert!(zoom.wheeled(Px::<Css>::new(-dy)) > zoom.factor());
        prop_assert!(zoom.wheeled(Px::<Css>::new(dy)) < zoom.factor());
        prop_assert_eq!(zoom.wheeled(Px::<Css>::ZERO), zoom.factor());
    }

    /// `ZOOM-007`: a framed box shows whole inside the view, and fills it
    /// on one axis unless the range stops it. `ZOOM-009`: a box with an
    /// empty side frames nothing.
    #[test]
    fn a_box_is_framed_whole_and_an_empty_one_is_ignored(
        w in prop_oneof![0.0f64..1.0e5, Just(0.0), Just(f64::NAN), Just(f64::INFINITY)],
        h in prop_oneof![0.0f64..1.0e5, Just(0.0), Just(-5.0)],
        vw in 1.0f32..4000.0,
        vh in 1.0f32..4000.0,
    ) {
        let zoom = Zoom::at(BOARD, Scale::ONE);
        let content = Vector::new(Px::<crate::space::Board>::new(w), Px::<crate::space::Board>::new(h));
        let view = Vector::new(Px::<View>::new(vw), Px::<View>::new(vh));
        let framed = zoom.framing(content, view);
        if !(w.is_finite() && w > 0.0 && h > 0.0) {
            prop_assert!(framed.is_none());
        } else if let Some(framed) = framed {
            let f = framed.factor();
            prop_assert!(f >= BOARD.floor() && f <= BOARD.ceiling());
            let (shown_w, shown_h) = (w * f.get(), h * f.get());
            let fits = shown_w <= f64::from(vw) * (1.0 + 1e-5) && shown_h <= f64::from(vh) * (1.0 + 1e-5);
            prop_assert!(fits || f == BOARD.floor(), "{shown_w}x{shown_h} in {vw}x{vh}");
            let fills = (shown_w - f64::from(vw)).abs() <= f64::from(vw) * 1e-5
                || (shown_h - f64::from(vh)).abs() <= f64::from(vh) * 1e-5;
            prop_assert!(fills || f == BOARD.floor() || f == BOARD.ceiling());
        } else {
            prop_assert!(false, "a box with two sides frames");
        }
    }
}

/// `ZOOM-006`: the ladder runs low to high, holds one, and each editor's
/// presets are the stops of the one ladder inside its range.
#[test]
fn every_editor_reads_its_presets_off_the_one_ladder() {
    let stops = ladder::<Doc>();
    assert!(stops.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(stops.contains(&Scale::ONE));
    let page: Vec<_> = PAGE.presets().map(Scale::get).collect();
    assert_eq!(
        page,
        [0.25, 0.5, 0.67, 0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 2.0, 4.0]
    );
    assert_eq!(BOARD.presets().count(), stops.len());
    // `ZOOM-012`: the stops of the chrome mockup, in per cent.
    let percents: Vec<_> = stops
        .iter()
        .map(|stop| (stop.get() * 100.0).round())
        .collect();
    assert_eq!(
        percents,
        [
            10.0, 25.0, 50.0, 67.0, 75.0, 90.0, 100.0, 110.0, 125.0, 150.0, 200.0, 400.0, 1000.0
        ]
    );
}

/// A step past either end of the range keeps the factor.
#[test]
fn a_step_past_an_end_keeps_the_factor() {
    let top = Zoom::at(PAGE, Scale::positive(4.0));
    assert_eq!(top.step(ZoomStep::In), top);
    let bottom = Zoom::at(PAGE, Scale::positive(0.25));
    assert_eq!(bottom.step(ZoomStep::Out), bottom);
    // A factor between two stops steps to the nearer stop on its side.
    let between = Zoom::at(PAGE, Scale::positive(1.05));
    assert_eq!(between.step(ZoomStep::Out).factor(), Scale::ONE);
    assert_eq!(between.step(ZoomStep::In).factor().get(), 1.1);
}
