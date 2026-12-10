use super::place_menu;
use ambre_core::{Css, Point, Px, Vector};

/// The point at `(x, y)`, in CSS px.
fn pt(x: f32, y: f32) -> Point<Px<Css>> {
    Point::new(Px::<Css>::new(x), Px::<Css>::new(y))
}

/// Place a `w` x `h` menu at `(x, y)` in a `vw` x `vh` viewport.
fn place(x: f32, y: f32, w: f32, h: f32, vw: f32, vh: f32) -> Point<Px<Css>> {
    place_menu(
        pt(x, y),
        Vector::new(Px::<Css>::new(w), Px::<Css>::new(h)),
        pt(vw, vh),
    )
}

#[test]
fn no_overflow_keeps_click_point() {
    assert_eq!(
        place(10.0, 20.0, 100.0, 200.0, 1000.0, 800.0),
        pt(10.0, 20.0)
    );
}

#[test]
fn right_overflow_flips_horizontally() {
    // x + w = 960 + 100 = 1060 > 1000 -> anchor at x - w = 860.
    assert_eq!(
        place(960.0, 20.0, 100.0, 200.0, 1000.0, 800.0),
        pt(860.0, 20.0)
    );
}

#[test]
fn bottom_overflow_flips_vertically() {
    // y + h = 700 + 200 = 900 > 800 -> anchor at y - h = 500.
    assert_eq!(
        place(10.0, 700.0, 100.0, 200.0, 1000.0, 800.0),
        pt(10.0, 500.0)
    );
}

#[test]
fn corner_overflow_flips_both_axes() {
    assert_eq!(
        place(960.0, 700.0, 100.0, 200.0, 1000.0, 800.0),
        pt(860.0, 500.0)
    );
}

#[test]
fn menu_larger_than_viewport_pins_to_origin() {
    // Flipping would push negative; clamp to 0 (pin to top/left edge).
    assert_eq!(
        place(50.0, 50.0, 2000.0, 2000.0, 1000.0, 800.0),
        pt(0.0, 0.0)
    );
}
