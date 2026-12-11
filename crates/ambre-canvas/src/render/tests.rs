use super::batches::RebuildLatch;
use super::clear_color;

/// A layer the frame never began uploads nothing, and a rebuilt one
/// uploads once (`CANVAS-003`).
///
/// A skipped upload that still ran would cost frame time and look correct
/// on screen.
#[test]
fn a_layer_uploads_only_on_the_frame_that_rebuilt_it() {
    let mut latch = RebuildLatch::default();
    assert!(!latch.take(), "a reused layer owes no upload");
    latch.arm();
    assert!(latch.take(), "a rebuilt layer uploads");
    assert!(!latch.take(), "and only once");
}

/// Covers `CANVAS-060`: a full rebuild clears to the colour the view
/// handed over, in the components its fills carry.
#[test]
fn a_pass_clears_to_the_palette_colour() {
    for theme in [crate::Theme::Light, crate::Theme::Dark] {
        let bg = theme.palette().content_bg;
        let clear = clear_color(bg);
        let [r, g, b, a] = bg.components.map(f64::from);
        assert_eq!((clear.r, clear.g, clear.b, clear.a), (r, g, b, a));
    }
    assert_ne!(
        clear_color(crate::Theme::Dark.palette().content_bg),
        wgpu::Color::WHITE,
        "a dark frame no longer clears to white"
    );
}
