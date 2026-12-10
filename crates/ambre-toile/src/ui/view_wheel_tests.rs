use super::{WHEEL_MOUSE_NOTCH, WheelDevice, wheel_device};
use ambre_canvas::{WheelAmount, WheelDelta, WheelDeltaMode};
use ambre_core::{Css, Px, Vector};

/// A notched step, in line units.
const LINE: WheelDelta = WheelDelta::new(
    Vector::new(WheelAmount::new(0.0), WheelAmount::new(1.0)),
    WheelDeltaMode::Line,
);
/// A pixel glide.
const GLIDE: WheelDelta =
    WheelDelta::pixels(Vector::new(WheelAmount::new(0.0), WheelAmount::new(1.0)));

#[test]
fn line_or_page_delta_mode_is_a_mouse() {
    // A classic wheel reports line (1) or page (2) units.
    assert_eq!(
        wheel_device(
            LINE,
            Vector::new(Px::<Css>::new(0.0), Px::<Css>::new(120.0))
        ),
        Some(WheelDevice::Mouse)
    );
    assert_eq!(
        wheel_device(
            LINE,
            Vector::new(Px::<Css>::new(0.0), Px::<Css>::new(600.0))
        ),
        Some(WheelDevice::Mouse)
    );
}

#[test]
fn horizontal_component_is_a_trackpad() {
    // Mice have no horizontal wheel axis; a non-zero dx means two fingers.
    assert_eq!(
        wheel_device(
            GLIDE,
            Vector::new(Px::<Css>::new(4.0), Px::<Css>::new(12.0))
        ),
        Some(WheelDevice::Trackpad)
    );
}

#[test]
fn large_vertical_notch_is_a_mouse() {
    assert_eq!(
        wheel_device(GLIDE, Vector::new(Px::<Css>::new(0.0), WHEEL_MOUSE_NOTCH)),
        Some(WheelDevice::Mouse)
    );
}

#[test]
fn fine_vertical_glide_is_ambiguous() {
    // A small pixel-mode dy with no dx could be either; keep the latch.
    assert_eq!(
        wheel_device(GLIDE, Vector::new(Px::<Css>::new(0.0), Px::<Css>::new(6.0))),
        None
    );
}
