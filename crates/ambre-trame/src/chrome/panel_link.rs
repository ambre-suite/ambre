//! The link field of the format section of the panel: the link of the
//! active cell, as the link of Prose's format bar is (`TRAME-UI-227`).

use ambre_chrome::Field;
use leptos::prelude::*;

use super::panel::{label, reach, title};
use super::style::StyleState;
use crate::ui::panel;

/// The field that shows the link of the active cell and sets it. An address
/// the host opens not keeps its reason on the field and writes nothing.
pub(super) fn link_field(
    style: StyleState,
    on_link: Callback<Option<ambre_core::LinkUrl>>,
) -> impl IntoView {
    view! {
        <Field label=title(panel::LINK)>
            <input
                class="ambre-kit-text"
                type="url"
                aria-label=label(panel::LINK)
                data-reach=reach(panel::LINK)
                placeholder=ambre_commands::tr!(
                    "Paste or type an address",
                    "Collez ou saisissez une adresse"
                )
                prop:value=move || {
                    style.link.with(|link| link.as_ref().map(|l| l.as_str().to_owned()).unwrap_or_default())
                }
                on:change=move |ev| {
                    let input = event_target::<web_sys::HtmlInputElement>(&ev);
                    match panel::link_entry(&input.value()) {
                        Ok(link) => {
                            let _ = input.remove_attribute("aria-invalid");
                            input.set_title("");
                            on_link.run(link);
                        }
                        Err(reason) => {
                            input.set_title(reason);
                            let _ = input.set_attribute("aria-invalid", "true");
                        }
                    }
                }
            />
        </Field>
    }
}
