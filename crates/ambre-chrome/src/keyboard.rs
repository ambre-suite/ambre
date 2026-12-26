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

/// Call `act` at each resize or scroll of the visual viewport. The watch ends
/// with the reactive owner that called it.
fn watch_viewport(act: Box<dyn FnMut()>) {
    let watch = web_sys::window()
        .and_then(|w| w.visual_viewport())
        .map(|viewport| {
            let on_change = Closure::wrap(act);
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
}

/// The inset of the on-screen keyboard, kept as the visual viewport resizes
/// or scrolls.
#[must_use]
pub fn keyboard_inset_signal() -> ReadSignal<Px<Css>> {
    let (inset, set_inset) = signal(inset_now());
    watch_viewport(Box::new(move || {
        set_inset.try_set(inset_now());
    }));
    inset
}

/// Bring `header` down by what the keyboard scrolled out of sight above the
/// visible part of the page, so a person still sees it (`CHROME-716`).
pub(crate) fn hold_in_sight(header: NodeRef<leptos::html::Header>) {
    watch_viewport(Box::new(move || {
        let Some(header) = header.try_get_untracked().flatten() else {
            return;
        };
        let hidden = web_sys::window()
            .and_then(|w| w.visual_viewport())
            .map_or(0.0, |visual| visual.offset_top());
        let style = web_sys::HtmlElement::style(&header);
        let _ = if hidden > 0.0 {
            style.set_property("top", &format!("{hidden}px"))
        } else {
            style.remove_property("top").map(drop)
        };
        let _ = header
            .class_list()
            .toggle_with_force("ambre-header-lowered", hidden > 0.0);
    }));
}

/// Take the focus off the element that holds it. A text pipe holds it while
/// the person types, so the system keyboard hides.
pub fn hide_keyboard() {
    let focused = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element())
        .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok());
    if let Some(el) = focused {
        let _ = el.blur();
    }
}

#[cfg(test)]
#[path = "keyboard_tests.rs"]
mod tests;
