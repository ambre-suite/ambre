//! A file dropped on a page: where the application does not take it, the
//! browser must not open it in place of the document.

use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;

/// Refuse the file drag that no listener of the page took (`CHROME-706`). It
/// is attached after those of the application, and hears the event last.
pub(crate) fn install_file_drop_guard() {
    let document = leptos::prelude::document();
    let cb = Closure::<dyn FnMut(web_sys::DragEvent)>::new(|e: web_sys::DragEvent| {
        if let Some(data) = files_dragged(&e)
            && !e.default_prevented()
        {
            e.prevent_default();
            // The pointer says that nothing takes the file here.
            data.set_drop_effect("none");
        }
    });
    for kind in ["dragover", "drop"] {
        let _ = document.add_event_listener_with_callback(kind, cb.as_ref().unchecked_ref());
    }
    cb.forget();
}

/// What a drag carries, when it carries files. A text dragged into a field of
/// the page keeps its default.
pub(crate) fn files_dragged(e: &web_sys::DragEvent) -> Option<web_sys::DataTransfer> {
    let data = e.data_transfer()?;
    data.types().includes(&"Files".into(), 0).then_some(data)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "file_drop_tests.rs"]
mod tests;
