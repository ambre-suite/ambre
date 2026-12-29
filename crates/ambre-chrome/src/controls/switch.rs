//! A switch: one setting that is on or off, with its name beside it.

use ambre_commands::{Property, Reach};
use ambre_core::Flag as _;
use leptos::prelude::*;

use crate::Checked;

/// A line of a section that turns one property on or off. The whole line is
/// the button, so its name is a part of the target. It reads the state it is
/// handed and hands back the other one.
#[component]
pub fn Switch(
    property: &'static Property,
    #[prop(into)] on: Signal<bool>,
    on_turn: Callback<bool>,
) -> impl IntoView {
    view! {
        <button
            r#type="button"
            class="ambre-switch"
            role="switch"
            data-reach=Reach::Property(property.id).marker()
            aria-checked=move || Checked::from_bool(on.get()).aria()
            on:mousedown=move |ev| ev.prevent_default()
            on:click=move |_| on_turn.run(!on.get_untracked())
        >
            <span>{property.title.pick(&crate::language()).into_string()}</span>
            <span class="ambre-switch-track" aria-hidden="true"></span>
        </button>
    }
    .into_any()
}
