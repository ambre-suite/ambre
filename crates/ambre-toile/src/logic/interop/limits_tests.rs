use super::*;

#[test]
fn coord_clamp_bounds_and_sanitizes() {
    let l = bounded(100.0);
    let at = |v: f64| l.clamp_coord(Px::<Board>::new(v)).get();
    assert_eq!(at(50.0), 50.0);
    assert_eq!(at(999.0), 100.0);
    assert_eq!(at(-999.0), -100.0);
    assert_eq!(at(f64::NAN), 0.0);
    assert_eq!(at(f64::INFINITY), 0.0);
}

/// A bound that would let every coordinate through, or invert the range,
/// is refused. The bare `f64::clamp` it replaces panicked on a negative or
/// NaN bound.
#[test]
fn a_coord_bound_is_finite_and_not_negative() {
    for bad in [-1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(CoordBound::new(Px::<Board>::new(bad)), None, "{bad}");
    }
    let zero = CoordBound::new(Px::<Board>::ZERO).expect("zero is a bound");
    assert_eq!(zero.clamp(Px::<Board>::new(7.0)), Px::<Board>::ZERO);
}

fn bounded(bound: f64) -> Limits {
    Limits {
        coord_clamp: CoordBound::new(Px::<Board>::new(bound)).expect("a valid bound"),
        ..Limits::default()
    }
}

#[test]
fn rect_clamp_keeps_non_negative_extent() {
    let l = bounded(100.0);
    let r = l.clamp_rect(Rect::new(-999.0, -999.0, 999.0, 999.0));
    assert_eq!(r, Rect::new(-100.0, -100.0, 100.0, 100.0));
    assert!(r.width() >= 0.0 && r.height() >= 0.0);
}

#[test]
fn element_count_guard() {
    let l = Limits {
        max_elements: Count::<Elements>::new(3),
        ..Limits::default()
    };
    assert!(l.check_element_count(Count::<Elements>::new(2)).is_ok());
    assert!(matches!(
        l.check_element_count(Count::<Elements>::new(3)),
        Err(ImportError::TooManyElements { limit }) if limit == Count::<Elements>::new(3)
    ));
}

#[test]
fn depth_guard() {
    let l = Limits {
        max_depth: Count::<ImportDepth>::new(2),
        ..Limits::default()
    };
    assert!(l.check_depth(Count::<ImportDepth>::new(2)).is_ok());
    assert!(matches!(
        l.check_depth(Count::<ImportDepth>::new(3)),
        Err(ImportError::TooDeep { limit }) if limit == Count::<ImportDepth>::new(2)
    ));
}

#[test]
fn image_dim_guard() {
    let l = Limits {
        max_image: ambre_core::Size::new(Px::new(256), Px::new(256)),
        ..Limits::default()
    };
    assert!(
        l.check_image_dims(ambre_core::Size::new(Px::new(256), Px::new(128)))
            .is_ok()
    );
    assert!(matches!(
        l.check_image_dims(ambre_core::Size::new(Px::new(257), Px::new(10))),
        Err(ImportError::ImageTooLarge { limit, .. }) if limit == ambre_core::Size::new(Px::new(256), Px::new(256))
    ));
}
