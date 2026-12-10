use super::*;
use crate::render::LayerRepaint;

fn scroll(dx: f32, dy: f32) -> RepaintPlan {
    RepaintPlan {
        content: ContentRepaint::Scroll {
            dx: Px::<View>::new(dx),
            dy: Px::<View>::new(dy),
        },
        content_strip: Some(ambre_draw::Rect::new(0.0, 0.0, 10.0, 10.0)),
        overlay: LayerRepaint::Reuse,
        backdrop: ambre_draw::Color::WHITE,
    }
}

/// The density a browser reports, read as `read` reads it: 1 when it is
/// not a positive finite number.
fn reported(ratio: f64) -> Scale<Css, Device> {
    Scale::new(ratio).unwrap_or(Scale::ONE)
}

/// A CSS box of `width` x `height` at the reported `density`.
fn surface(width: u32, height: u32, density: f64) -> Option<SurfaceSize> {
    SurfaceSize::new(
        Size::new(Px::new(width), Px::new(height)),
        reported(density),
    )
}

/// The same CSS box on a denser screen is the same layout (`CANVAS-046`).
/// Only the buffer behind it grows.
#[test]
fn a_density_change_keeps_the_logical_size() {
    let one = surface(800, 600, 1.0).unwrap();
    let two = surface(800, 600, 2.0).unwrap();
    assert_eq!(one.logical(), two.logical());
    assert_eq!(two.physical(), Size::new(Px::new(1600), Px::new(1200)));
}

/// A density the browser could not report reads as 1, never as a buffer
/// of no size.
#[test]
fn an_unusable_density_reads_as_one() {
    for density in [0.0, -2.0, f64::NAN, f64::INFINITY] {
        assert_eq!(Scale::<Css, Device>::new(density), None);
        assert_eq!(reported(density), Scale::<Css, Device>::ONE);
        let size = surface(300, 150, density).unwrap();
        assert_eq!(size.density(), Scale::<Css, Device>::ONE);
        assert_eq!(size.physical(), Size::new(Px::new(300), Px::new(150)));
    }
    assert!(surface(0, 150, 2.0).is_none());
}

/// A density so small that the buffer rounds to no pixel is a box with
/// no area, never a buffer of no size.
#[test]
fn a_buffer_that_rounds_to_nothing_has_no_size() {
    assert!(surface(1, 1, 0.25).is_none());
    assert!(surface(4, 4, 0.25).is_some());
}

/// A view lays out in CSS pixels, whatever the density.
#[test]
fn the_view_size_is_the_css_box() {
    let two = surface(800, 600, 2.0).unwrap();
    assert_eq!(
        two.view(),
        ambre_core::Size::new(Px::<View>::new(800.0), Px::<View>::new(600.0))
    );
    assert_eq!(surface(800, 600, 1.0).unwrap().view(), two.view());
}

/// A shift is copied in device pixels, so it is scaled with the buffer.
#[test]
fn a_scroll_shift_is_copied_in_device_pixels() {
    let plan = surface(800, 600, 2.0)
        .unwrap()
        .on_device(scroll(0.0, -24.0));
    assert!(matches!(
        plan.content,
        ContentRepaint::Scroll { dx, dy } if dx == Px::<Device>::ZERO && dy == Px::<Device>::new(-48)
    ));
    assert!(plan.content_strip.is_some());
}

/// A shift that lands between two device pixels repaints in full. A copy
/// rounded to a whole pixel would leave the strip a half pixel off.
#[test]
fn a_shift_between_two_device_pixels_repaints_in_full() {
    let plan = surface(800, 600, 1.25)
        .unwrap()
        .on_device(scroll(0.0, -25.0));
    assert!(matches!(plan.content, ContentRepaint::Full));
    assert!(plan.content_strip.is_none());
}
