//! The parts the lists of the account settings share: a row, a button and a
//! line of text. Each one is a single view type. A list that uses it adds a
//! call to the Main module, not a copy of the view code. Leptos compiles one
//! copy per handler type, and a button alone weighs about 1 KB.

use leptos::attr::AttributeValue;
use leptos::prelude::*;
use leptos_icons::Icon;

/// What a press on a button costs, which its look says.
#[derive(Clone, Copy)]
pub(super) enum Look {
    /// It changes nothing for good.
    Quiet,
    /// It ends or erases something.
    Danger,
}

impl Look {
    pub(super) fn class(self) -> &'static str {
        match self {
            Self::Quiet => "ambre-btn-secondary",
            Self::Danger => "ambre-btn-danger",
        }
    }
}

/// What a screen reader does with a line that appears.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Voice {
    /// It reads the line at its turn: a wait.
    Status,
    /// It stops to read the line: a failure or a refusal.
    Alert,
}

impl Voice {
    pub(super) fn role(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Alert => "alert",
        }
    }
}

/// A button that reads `label` and runs `press`.
pub(super) fn button(look: Look, label: impl Into<String>, press: impl Fn() + 'static) -> AnyView {
    named_button(look.class(), label, None::<String>, false, press)
}

/// A [`button`] whose accessible name also says what it acts on. It takes no
/// press while `idle`. `class` is its look, then the class a test finds it by.
pub(super) fn named_button<N: AttributeValue + Send>(
    class: &'static str,
    label: impl Into<String>,
    name: Option<N>,
    idle: bool,
    press: impl Fn() + 'static,
) -> AnyView {
    fn draw<N: AttributeValue + Send>(
        class: &'static str,
        label: String,
        name: Option<N>,
        idle: bool,
        press: Box<dyn Fn()>,
    ) -> AnyView {
        view! {
            <button type="button" class=class aria-label=name disabled=idle on:click=move |_| press()>
                {label}
            </button>
        }
        .into_any()
    }
    draw(class, label.into(), name, idle, Box::new(press))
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

/// A line of text, which a screen reader reads aloud with a `voice`.
pub(super) fn line(voice: Option<Voice>, text: impl Into<String>) -> AnyView {
    styled_line("", voice, text)
}

/// A [`line`] of the class `class`.
pub(super) fn styled_line(
    class: &'static str,
    voice: Option<Voice>,
    text: impl Into<String>,
) -> AnyView {
    view! { <p class=class role=voice.map(Voice::role)>{text.into()}</p> }.into_any()
}

/// The buttons that end a question.
pub(super) fn actions(buttons: Vec<AnyView>) -> AnyView {
    view! { <div class="ambre-confirm-actions">{buttons}</div> }.into_any()
}
