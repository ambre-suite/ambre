use super::{WHEEL_LINE, WheelAmount, WheelDelta, WheelDeltaMode};
use ambre_core::{Css, Px, Vector};

const LINE: Vector<Px<Css>> = Vector::new(WHEEL_LINE, WHEEL_LINE);
const PAGE: Vector<Px<Css>> = Vector::new(Px::<Css>::new(800.0), Px::<Css>::new(600.0));

fn px(dx: f32, dy: f32) -> Vector<Px<Css>> {
    Vector::new(Px::<Css>::new(dx), Px::<Css>::new(dy))
}

fn units(dx: f64, dy: f64) -> Vector<WheelAmount> {
    Vector::new(WheelAmount::new(dx), WheelAmount::new(dy))
}

/// `KINETIC-015`: each unit reads as its pixels, on both axes.
#[test]
fn each_unit_reads_as_its_pixels() {
    assert_eq!(
        WheelDelta::pixels(units(3.0, -5.0)).to_px(LINE, PAGE),
        px(3.0, -5.0)
    );
    let line = WheelDelta::new(units(1.0, 3.0), WheelDeltaMode::Line);
    assert_eq!(line.to_px(LINE, PAGE), px(40.0, 120.0));
    let page = WheelDelta::new(units(0.0, -1.0), WheelDeltaMode::Page);
    assert_eq!(page.to_px(LINE, PAGE), px(0.0, -600.0));
}

#[test]
fn a_line_or_a_page_is_a_step_and_a_pixel_is_not() {
    assert!(!WheelDelta::pixels(units(0.0, 1.0)).is_step());
    assert!(WheelDelta::new(units(0.0, 1.0), WheelDeltaMode::Line).is_step());
    assert!(WheelDelta::new(units(0.0, 1.0), WheelDeltaMode::Page).is_step());
}

#[test]
fn the_dom_modes_name_their_units() {
    assert_eq!(WheelDeltaMode::from_dom(0), WheelDeltaMode::Pixel);
    assert_eq!(WheelDeltaMode::from_dom(1), WheelDeltaMode::Line);
    assert_eq!(WheelDeltaMode::from_dom(2), WheelDeltaMode::Page);
    assert_eq!(WheelDeltaMode::from_dom(7), WheelDeltaMode::Pixel);
}
