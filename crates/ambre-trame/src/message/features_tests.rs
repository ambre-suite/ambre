use super::{CellFloat, InvalidNumberBounds, NumberBounds, Percent};
use ambre_core::Bounded;

/// The range from `min` to `max`, each limit refused first when it is
/// no cell number.
fn range(min: f64, max: f64) -> Option<Result<NumberBounds, InvalidNumberBounds>> {
    let min = Bounded::<CellFloat>::new(min)?;
    let max = Bounded::<CellFloat>::new(max)?;
    Some(NumberBounds::new(min, max))
}

/// A number range keeps its two finite limits, lowest first. A reversed
/// pair is refused by the range, a limit that is not finite by the cell
/// number it must be first.
#[test]
fn a_number_range_runs_between_two_finite_limits_lowest_first() {
    let bounds = range(-1.5, 2.0)
        .expect("finite limits")
        .expect("ordered limits");
    assert_eq!((bounds.min().get(), bounds.max().get()), (-1.5, 2.0));
    assert!(
        matches!(range(3.0, 3.0), Some(Ok(_))),
        "one value is a range"
    );
    let reversed = range(2.0, 1.0).expect("finite limits");
    assert_eq!(
        reversed.map_err(|e| (e.min.get(), e.max.get())),
        Err((2.0, 1.0))
    );
    for (min, max) in [
        (f64::NAN, 1.0),
        (0.0, f64::INFINITY),
        (f64::NEG_INFINITY, 0.0),
    ] {
        assert!(range(min, max).is_none(), "{min} to {max} is refused");
    }
}

/// `TRAME-239`: the range is closed. `TRAME-240`: a value inside it is
/// kept as given, with no rounding.
#[test]
fn a_percentage_runs_from_zero_to_a_hundred() {
    for value in [0.0, 12.5, 33.333_33, 100.0] {
        assert_eq!(
            Bounded::<Percent>::try_new(value).map(Bounded::get),
            Ok(value)
        );
    }
    for value in [-0.5, 100.5, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(
            Bounded::<Percent>::try_new(value).is_err(),
            "{value} is refused"
        );
    }
}
