//! Where the keyboard focus lands when a command opens the context panel, and
//! when a picker gives it back to the page.

use ambre_chrome::commands::Reach;
use ambre_core::{PanelSections, Properties, StaticKey};
use leptos::prelude::request_animation_frame;

/// A control of a section of the panel.
#[derive(Clone, Copy)]
enum Control {
    /// The first button of the page section.
    PageFirst,
    /// The control of a property, in a section.
    Of(StaticKey<PanelSections>, StaticKey<Properties>),
    /// The field that takes the keys of the page.
    Text,
}

/// Move the keyboard focus to the first control of the page section
/// (`PROSE-UI-324`). A panel that shows no page section takes no focus.
pub(super) fn focus_page_first() {
    focus_on(Control::PageFirst);
}

/// Open the panel on `section`, then move the keyboard focus to its control of
/// `property`, once the panel draws it (`PROSE-UI-640`).
pub(super) fn show_control(section: StaticKey<PanelSections>, property: StaticKey<Properties>) {
    ambre_chrome::show_section(section);
    request_animation_frame(move || focus_on(Control::Of(section, property)));
}

/// Give the keys back to the page at once. A picker that waits for the next
/// frame to do so loses the letter typed right after Enter (`PROSE-UI-694`).
pub(super) fn focus_text() {
    focus_on(Control::Text);
}

fn focus_on(control: Control) {
    use leptos::wasm_bindgen::JsCast;
    let selector = match control {
        Control::PageFirst => format!(
            "[data-section=\"{}\"] .ambre-ctx-section-body button",
            crate::ui::panel::PAGE.as_str()
        ),
        Control::Text => ".ambre-input".to_owned(),
        // A field carries the marker on itself, and a row of choices on the
        // frame around its buttons.
        Control::Of(section, property) => {
            let section = section.as_str();
            let marker = Reach::Property(property).marker();
            format!(
                "[data-section=\"{section}\"] [data-reach=\"{marker}\"]:is(button,input,textarea), \
                 [data-section=\"{section}\"] [data-reach=\"{marker}\"] button"
            )
        }
    };
    let found = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector(&selector).ok().flatten())
        .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok());
    if let Some(found) = found {
        let _ = found.focus();
    }
}
