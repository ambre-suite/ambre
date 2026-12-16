//! What the host reads off the page. It reads where a pointer landed, the
//! width of the window and the margins of a composer. It also reads whether
//! a key went to an editable element other than the pipe.

use wasm_bindgen::JsCast;

use ambre_core::{Px, View};

/// Where a finger is in its gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    Down,
    Move,
    Up,
    /// The browser took the gesture over (`KINETIC-010`).
    Cancel,
}

/// Where a mouse, pointer or drag event landed on its canvas. The DOM
/// reports the offset in whole CSS px, which a view lays out in
/// (`CANVAS-032`).
pub(crate) fn offset_of(event: &web_sys::MouseEvent) -> ambre_core::Point<Px<View>> {
    ambre_core::Point::new(
        Px::<View>::new(event.offset_x() as f32),
        Px::<View>::new(event.offset_y() as f32),
    )
}

/// The window is as wide as a desktop. The stylesheet decides, so a chord
/// shows on the canvas exactly where the shell shows one (`CHROME-057`).
pub(crate) fn desktop() -> bool {
    web_sys::window().is_some_and(|w| desktop_in(&w))
}

/// [`desktop`] for a given window, so a test can ask a frame of its own width.
/// It reads the sheet's `--desktop` token, which holds 1 at the desktop width.
pub(crate) fn desktop_in(window: &web_sys::Window) -> bool {
    let Some(root) = window.document().and_then(|d| d.document_element()) else {
        return false;
    };
    window
        .get_computed_style(&root)
        .ok()
        .flatten()
        .and_then(|style| style.get_property_value("--desktop").ok())
        .is_some_and(|value| value.trim() == "1")
}

/// The resize listener of a window, removed when dropped.
struct ResizeWatch {
    window: web_sys::Window,
    on_resize: wasm_bindgen::closure::Closure<dyn FnMut()>,
}

impl Drop for ResizeWatch {
    fn drop(&mut self) {
        let f = self.on_resize.as_ref().unchecked_ref();
        let _ = self.window.remove_event_listener_with_callback("resize", f);
    }
}

/// The width of `window`, kept as it resizes. The sheet's `--desktop` token
/// decides it, so no width lives outside the sheet (`CHROME-056`). The watch
/// ends with the reactive owner that called it.
pub(crate) fn window_width_signal(
    window: web_sys::Window,
) -> leptos::prelude::ReadSignal<ambre_murmure::ui::view::WindowWidth> {
    use ambre_murmure::ui::view::WindowWidth;
    use leptos::prelude::{Dispose, Set, StoredValue, on_cleanup, signal};
    let (width, set_width) = signal(WindowWidth::desktop_if(desktop_in(&window)));
    let watched = window.clone();
    let on_resize = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
        set_width.try_set(WindowWidth::desktop_if(desktop_in(&watched)));
    });
    let _ = window.add_event_listener_with_callback("resize", on_resize.as_ref().unchecked_ref());
    let watch = StoredValue::new_local(ResizeWatch { window, on_resize });
    on_cleanup(move || watch.dispose());
    width
}

/// The margins of the frame of a Murmure channel's composer, from the sheet's
/// `--composer-side` and `--composer-under` tokens. The sheet sets them per
/// width, and lays the controls of the composer by them. So no width lives
/// outside it (the Murmure composer spec, the frame).
pub(crate) fn composer_margins() -> Option<ambre_murmure::ui::composer::FrameMargins> {
    let window = web_sys::window()?;
    let root = window.document()?.document_element()?;
    let style = window.get_computed_style(&root).ok().flatten()?;
    let token = |name: &str| {
        let value = style.get_property_value(name).ok()?;
        let px = value.trim().strip_suffix("px")?.parse::<f32>().ok()?;
        Some(ambre_core::Px::<ambre_core::View>::new(px))
    };
    Some(ambre_murmure::ui::composer::FrameMargins {
        side: token("--composer-side")?,
        under: token("--composer-under")?,
    })
}

/// True when keydown `target` is an editable DOM element OTHER than the canvas
/// text `pipe`: an `<input>` / `<textarea>` / `<select>`, or a contenteditable
/// host. Such elements own their own keyboard, so the grid's document-level
/// keydown listener must not also process the event. The pipe itself is exempt:
/// the grid intentionally reads navigation/edit keys from it via this listener.
///
/// Any element inside an open `<dialog>` counts too. A modal makes the page
/// inert to the pointer, but a document listener still hears its keys. An
/// arrow key on a dialog button would otherwise move the selection behind it.
///
/// An element inside an open menu counts for the same reason. The menu moves
/// its focus on the arrows and runs an entry on Enter. The view would
/// otherwise move its own selection under the menu.
pub(super) fn is_other_editable(
    target: &web_sys::EventTarget,
    pipe: &web_sys::HtmlTextAreaElement,
) -> bool {
    if target
        .dyn_ref::<web_sys::HtmlTextAreaElement>()
        .is_some_and(|ta| ta == pipe)
    {
        return false;
    }
    match target.dyn_ref::<web_sys::HtmlElement>() {
        Some(el) => {
            matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
                || el.is_content_editable()
                || el.closest("dialog[open]").ok().flatten().is_some()
                || el.closest("[role=menu]").ok().flatten().is_some()
        }
        None => false,
    }
}
