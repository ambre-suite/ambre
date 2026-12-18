use super::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// A screen within the bound sends whole, and a larger one scales down until both of its sides
/// fit (`CALL-178`). So a browser that ignores the size the capture asks for still sends no
/// picture a receiver refuses to draw.
#[wasm_bindgen_test]
fn a_screen_past_the_bound_scales_down_to_it() {
    assert_eq!(down_by(1_920.0, 1_080.0), 1.0, "the bound sends whole");
    assert_eq!(
        down_by(1_280.0, 720.0),
        1.0,
        "a smaller screen is never scaled up"
    );
    assert_eq!(down_by(3_840.0, 2_160.0), 2.0, "a 4K screen halves");
    assert_eq!(
        down_by(1_440.0, 2_560.0),
        2_560.0 / 1_080.0,
        "a tall screen fits its height"
    );
    let (w, h) = (2_560.0_f64, 1_440.0_f64);
    let down = down_by(w, h);
    assert!(w / down <= f64::from(ambre_core::SCREEN_MAX_WIDTH));
    assert!(h / down <= f64::from(ambre_core::SCREEN_MAX_HEIGHT));
    assert!(
        ambre_canvas::video::fits(
            ambre_core::Size::new(
                ambre_core::Px::new((w / down) as u32),
                ambre_core::Px::new((h / down) as u32)
            ),
            8_192
        ),
        "the scaled screen takes a texture on the receiver"
    );
}
