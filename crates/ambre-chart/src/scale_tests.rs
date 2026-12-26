//! The ends, the step and the ticks of an axis.

use super::{Baseline, Extent, ValueScale};
use crate::look::AxisLook;
use crate::table::finite;
use ambre_client_core::CellFloat;
use ambre_core::Bounded;

fn figure(value: f64) -> Bounded<CellFloat> {
    finite(value).expect("a finite number")
}

fn scale(low: f64, high: f64, axis: &AxisLook, base: Baseline) -> ValueScale {
    let extent = Extent::at(figure(low)).holding(figure(high));
    ValueScale::over(extent, axis, base)
}

fn ticks(low: f64, high: f64, axis: &AxisLook, base: Baseline) -> Vec<f64> {
    let scale = scale(low, high, axis, base);
    scale.ticks().iter().map(|tick| tick.get()).collect()
}

fn automatic(low: f64, high: f64) -> Vec<f64> {
    ticks(low, high, &AxisLook::default(), Baseline::Zero)
}

/// `CHART-011`: each tick is the double a reader would type.
#[test]
fn the_ticks_are_round_numbers() {
    assert_eq!(automatic(3.0, 78.0), [0.0, 20.0, 40.0, 60.0, 80.0]);
    assert_eq!(automatic(0.0, 0.31), [0.0, 0.1, 0.2, 0.3, 0.4]);
    assert_eq!(automatic(0.0, 0.5), [0.0, 0.1, 0.2, 0.3, 0.4, 0.5]);
    assert_eq!(
        automatic(-12.0, 30.0),
        [-20.0, -10.0, 0.0, 10.0, 20.0, 30.0]
    );
    assert_eq!(automatic(0.0, 4.2e9), [0.0, 1e9, 2e9, 3e9, 4e9, 5e9]);
}

/// `CHART-012`: a length starts at zero, and a height may not.
#[test]
fn a_length_holds_zero_and_a_height_may_start_near_its_values() {
    assert_eq!(automatic(95.0, 104.0).first(), Some(&0.0));
    let free = |low, high| ticks(low, high, &AxisLook::default(), Baseline::Free);
    assert_eq!(free(95.0, 104.0), [94.0, 96.0, 98.0, 100.0, 102.0, 104.0]);
    assert_eq!(free(-104.0, -95.0).last(), Some(&-94.0));
    assert_eq!(free(5.0, 100.0).first(), Some(&0.0));
    // One value alone has no height of its own.
    assert_eq!(free(5.0, 5.0), [0.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
    assert_eq!(automatic(0.0, 0.0), [0.0, 0.2, 0.4, 0.6, 0.8, 1.0]);
}

/// `CHART-013`: a bound the user set is the end of the axis, a tick or not.
#[test]
fn a_set_bound_is_the_end_of_the_axis() {
    let axis = AxisLook {
        lowest: Some(figure(15.0)),
        highest: Some(figure(47.0)),
        ..AxisLook::default()
    };
    let held = scale(0.0, 100.0, &axis, Baseline::Zero);
    assert_eq!((held.lowest().get(), held.highest().get()), (15.0, 47.0));
    assert_eq!(ticks(0.0, 100.0, &axis, Baseline::Zero), [20.0, 30.0, 40.0]);
    assert!(held.part(figure(100.0)) > 1.0);
    assert_eq!(held.foot(), 0.0);
    // Two bounds that cross give no axis, so neither holds.
    let crossed = AxisLook {
        lowest: Some(figure(47.0)),
        highest: Some(figure(15.0)),
        ..AxisLook::default()
    };
    assert_eq!(
        scale(0.0, 100.0, &crossed, Baseline::Zero),
        scale(0.0, 100.0, &AxisLook::default(), Baseline::Zero)
    );
}

#[test]
fn a_set_step_holds_until_it_asks_for_too_many_ticks() {
    let step = |step| AxisLook {
        step: Some(figure(step)),
        ..AxisLook::default()
    };
    let every = |size| ticks(0.0, 100.0, &step(size), Baseline::Zero);
    assert_eq!(every(25.0), [0.0, 25.0, 50.0, 75.0, 100.0]);
    for refused in [0.01, 0.0, -5.0] {
        assert_eq!(every(refused), automatic(0.0, 100.0), "{refused}");
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod properties {
    use super::*;
    use proptest::prelude::*;

    fn any_figure() -> impl Strategy<Value = f64> {
        prop_oneof![
            -1e3..1e3,
            any::<f64>().prop_filter("finite", |v| v.is_finite())
        ]
    }

    proptest! {
        /// Whatever the values and the settings, the axis holds each value
        /// between two ends in order, with few ticks, in order, inside them.
        #[test]
        fn an_axis_always_holds(
            a in any_figure(),
            b in any_figure(),
            set in prop::array::uniform3(prop::option::of(any_figure())),
            free in any::<bool>(),
        ) {
            let base = if free { Baseline::Free } else { Baseline::Zero };
            let [lowest, highest, step] = set.map(|set| set.map(figure));
            let axis = AxisLook { lowest, highest, step, ..AxisLook::default() };
            let held = scale(a, b, &axis, base);
            prop_assert!(held.lowest().get() < held.highest().get(), "{held:?}");
            prop_assert!(held.ticks().len() <= 104);
            prop_assert!(held.ticks().windows(2).all(|t| t[0].get() < t[1].get()));
            prop_assert!(held.ticks().iter().all(|t| (0.0..=1.0).contains(&held.part(*t))));
            prop_assert!((0.0..=1.0).contains(&held.foot()));
            let auto = scale(a, b, &AxisLook::default(), base);
            for value in [a, b] {
                prop_assert!((0.0..=1.0).contains(&auto.part(figure(value))), "{auto:?}");
            }
            prop_assert!(auto.ticks().len() <= 8, "{auto:?}");
        }
    }
}
