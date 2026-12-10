use super::Scale;
use crate::space::{Board, Css, Device, Doc, Surface, View};
use crate::unit::Px;

/// A scale built with no range of its own still holds the invariant, and
/// a scale clamps into a range named by two scales.
#[test]
fn a_positive_scale_stays_finite_and_clamps_into_a_range() {
    assert!(Scale::<Doc, View>::positive(0.0).get() > 0.0);
    assert!(
        Scale::<Doc, View>::positive(f64::INFINITY)
            .get()
            .is_finite()
    );
    assert_eq!(Scale::<Doc, View>::positive(f64::NAN), Scale::ONE);
    let lo = Scale::<Doc, View>::positive(0.1);
    let hi = Scale::positive(10.0);
    assert_eq!(Scale::positive(40.0).clamped(lo, hi), hi);
}

/// A value the browser could give that is no density builds no scale.
#[test]
fn a_scale_that_is_not_positive_and_finite_is_refused() {
    for z in [0.0, -2.0, f64::NAN, f64::INFINITY] {
        assert_eq!(Scale::<Css, Device>::new(z), None);
    }
    assert_eq!(Scale::<Css, Device>::new(2.0).map(Scale::get), Some(2.0));
}

/// A length scaled there and back is the length again.
#[test]
fn a_length_scales_into_the_other_space_and_back() {
    let zoom = Scale::<Doc, View>::positive(2.0);
    assert_eq!(Px::<Doc>::new(12.0) * zoom, Px::<View>::new(24.0));
    assert_eq!(Px::<View>::new(24.0) / zoom, Px::<Doc>::new(12.0));
}

/// The board camera carries a length both ways with the bits the bare
/// `f64` arithmetic gave before the scale was typed.
#[test]
fn a_board_length_scales_into_the_view_with_the_bits_of_the_bare_arithmetic() {
    for (len, z) in [(3.0_f64, 2.0_f64), (0.1, 0.3), (12_345.678, 9.99)] {
        let camera = Scale::<Board, View>::positive(z);
        assert_eq!(
            Px::<Board>::new(len) * camera,
            Px::<View>::new((len * z) as f32)
        );
        assert_eq!(
            Px::<Board>::new(len).zoomed_on_surface(camera),
            Px::<Surface>::new(len * z)
        );
        let screen = Px::<View>::new(len as f32);
        assert_eq!(
            screen / camera,
            Px::<Board>::new(f64::from(screen.get()) / z)
        );
    }
}

/// A board text lays out at the camera's zoom, read as a document zoom.
#[test]
fn the_text_zoom_of_a_board_holds_the_camera_number() {
    let camera = Scale::<Board, View>::within(4.7, 0.1, 10.0);
    assert_eq!(camera.text_zoom().get(), camera.get());
    assert_eq!(
        Px::<Doc>::new(14.0).zoomed(camera.text_zoom()),
        Px::<View>::new(14.0 * 4.7_f64 as f32)
    );
}
