use super::*;

fn px(v: f32) -> Px<Css> {
    Px::<Css>::new(v)
}

/// A bar rises by the strip the visual viewport leaves
/// at the bottom of the layout viewport, and by nothing with no keyboard.
#[test]
fn the_inset_is_the_strip_the_visual_viewport_leaves_at_the_bottom() {
    let whole = VisualBox {
        height: px(726.0),
        offset_top: px(0.0),
    };
    assert_eq!(keyboard_inset(px(726.0), whole), px(0.0), "no keyboard");
    let keyboard = VisualBox {
        height: px(426.0),
        offset_top: px(0.0),
    };
    assert_eq!(keyboard_inset(px(726.0), keyboard), px(300.0), "a keyboard");
    let scrolled = VisualBox {
        height: px(426.0),
        offset_top: px(120.0),
    };
    assert_eq!(
        keyboard_inset(px(726.0), scrolled),
        px(180.0),
        "a visual viewport scrolled down"
    );
    let past = VisualBox {
        height: px(726.0),
        offset_top: px(40.0),
    };
    assert_eq!(keyboard_inset(px(726.0), past), px(0.0), "never below zero");
}
