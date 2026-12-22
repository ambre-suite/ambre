//! Where the keyboard focus lands when the context panel opens on the page.

/// Move the keyboard focus to the first control of the page section
/// (`PROSE-UI-324`). A panel that shows no page section takes no focus.
pub(super) fn focus_page_first() {
    use leptos::wasm_bindgen::JsCast;
    let first = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| {
            d.query_selector(&format!(
                "[data-section=\"{}\"] .ambre-ctx-section-body button",
                crate::ui::panel::PAGE.as_str()
            ))
            .ok()
            .flatten()
        })
        .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok());
    if let Some(first) = first {
        let _ = first.focus();
    }
}
