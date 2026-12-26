//! The parts the lists of the account settings share: a row, a button and a
//! line of text. Each one is a single view type, so a list that uses it adds
//! a call to the Main module, not a copy of the view code. Leptos compiles
//! one copy per handler type, and a button alone weighs about 1 KB.

use leptos::attr::AttributeValue;
use leptos::prelude::*;
use leptos_icons::Icon;

/// The look of a button that changes nothing for good.
pub(super) const QUIET: &str = "ambre-btn-secondary";
/// The look of a button that ends or erases something.
pub(super) const DANGER: &str = "ambre-btn-danger";

/// A button that reads `label` and runs `press`.
pub(super) fn button(
    look: &'static str,
    label: impl Into<String>,
    press: impl Fn() + 'static,
) -> AnyView {
    named_button(look, label, None::<String>, false, press)
}

/// A [`button`] whose accessible name also says what it acts on. It takes no
/// press while `idle`.
pub(super) fn named_button<N: AttributeValue + Send>(
    look: &'static str,
    label: impl Into<String>,
    name: Option<N>,
    idle: bool,
    press: impl Fn() + 'static,
) -> AnyView {
    fn draw<N: AttributeValue + Send>(
        look: &'static str,
        label: String,
        name: Option<N>,
        idle: bool,
        press: Box<dyn Fn()>,
    ) -> AnyView {
        view! {
            <button type="button" class=look aria-label=name disabled=idle on:click=move |_| press()>
                {label}
            </button>
        }
        .into_any()
    }
    draw(look, label.into(), name, idle, Box::new(press))
}

/// One row of a list: a picture, a name over a detail, then `end`.
pub(super) fn row(
    icon: icondata::Icon,
    name: impl IntoView + 'static,
    detail: String,
    end: AnyView,
) -> AnyView {
    view! {
        <li class="ambre-settings-session">
            <Icon icon=icon />
            <span class="ambre-settings-session-text">
                <b>{name}</b>
                <small>{detail}</small>
            </span>
            {end}
        </li>
    }
    .into_any()
}

/// What a row says at its end in place of a button.
pub(super) fn row_note(text: impl Into<String>) -> AnyView {
    view! { <span class="ambre-settings-session-here">{text.into()}</span> }.into_any()
}

/// A line of text. `role` is `status` for a wait and `alert` for a failure.
pub(super) fn line(role: Option<&'static str>, text: impl Into<String>) -> AnyView {
    styled_line("", role, text)
}

/// A [`line`] of the class `class`.
pub(super) fn styled_line(
    class: &'static str,
    role: Option<&'static str>,
    text: impl Into<String>,
) -> AnyView {
    view! { <p class=class role=role>{text.into()}</p> }.into_any()
}

/// The buttons that end a question.
pub(super) fn actions(buttons: Vec<AnyView>) -> AnyView {
    view! { <div class="ambre-confirm-actions">{buttons}</div> }.into_any()
}
