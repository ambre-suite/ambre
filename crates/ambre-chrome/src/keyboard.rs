// ambre-chrome/src/keyboard.rs
// ============================================================================
// The on-screen keyboard of a phone, as the visual viewport reports it.
// A bar of an application rests on its top edge.
//
// The layout viewport keeps its height under the keyboard of a phone. The
// visual viewport shrinks above the keyboard, and may scroll inside the
// layout viewport. A bar fixed to the bottom edge of the layout viewport then
// rises by the strip the visual viewport leaves below itself.
// ============================================================================

use ambre_core::{Css, Px};

use crate::cover::css;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// The box of the visual viewport inside the layout viewport, in CSS pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VisualBox {
    /// The height of the visual viewport.
    pub height: Px<Css>,
    /// How far the top of the visual viewport sits below the top of the
    /// layout viewport.
    pub offset_top: Px<Css>,
}

/// How far the top edge of the on-screen keyboard sits above the bottom edge
/// of a layout viewport `layout` high. A visual viewport that reaches the
/// bottom edge leaves no strip, and the inset is zero.
#[must_use]
pub fn keyboard_inset(layout: Px<Css>, visual: VisualBox) -> Px<Css> {
    (layout - visual.height - visual.offset_top).max(Px::<Css>::ZERO)
}

/// The inset of the keyboard now, read from the page. A browser with no
/// visual viewport has no keyboard to report, and the inset is zero.
fn inset_now() -> Px<Css> {
    let Some(window) = web_sys::window() else {
        return Px::<Css>::ZERO;
    };
    let layout = window
        .document()
        .and_then(|d| d.document_element())
        .map(|root| css(f64::from(root.client_height())));
    match (layout, window.visual_viewport()) {
        (Some(layout), Some(visual)) => keyboard_inset(
            layout,
            VisualBox {
                height: css(visual.height()),
                offset_top: css(visual.offset_top()),
            },
        ),
        _ => Px::<Css>::ZERO,
    }
}

/// The two listeners on the visual viewport, removed when dropped.
struct Watch {
    viewport: web_sys::VisualViewport,
    on_change: Closure<dyn FnMut()>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        let f = self.on_change.as_ref().unchecked_ref();
        let _ = self
            .viewport
            .remove_event_listener_with_callback("resize", f);
        let _ = self
            .viewport
            .remove_event_listener_with_callback("scroll", f);
    }
}

/// The inset of the on-screen keyboard, kept as the visual viewport resizes
/// or scrolls. The watch ends with the reactive owner that called it.
#[must_use]
pub fn keyboard_inset_signal() -> ReadSignal<Px<Css>> {
    let (inset, set_inset) = signal(inset_now());
    let watch = web_sys::window()
        .and_then(|w| w.visual_viewport())
        .map(|viewport| {
            let on_change = Closure::<dyn FnMut()>::new(move || {
                set_inset.try_set(inset_now());
            });
            let f = on_change.as_ref().unchecked_ref();
            let _ = viewport.add_event_listener_with_callback("resize", f);
            let _ = viewport.add_event_listener_with_callback("scroll", f);
            Watch {
                viewport,
                on_change,
            }
        });
    let watch = StoredValue::new_local(watch);
    on_cleanup(move || watch.dispose());
    inset
}

#[cfg(test)]
mod tests {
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
}
