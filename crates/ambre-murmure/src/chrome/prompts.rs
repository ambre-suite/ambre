//! The prompts that name a new channel or invite a member: their words, the
//! control that opens one, and the form.

use crate::message::LogicCommand;
use ambre_chrome::Show;
use ambre_core::StaticKey;
use ambre_core::{Name, Validated};
use leptos::prelude::*;

/// The name typed in a field, trimmed. A blank one names nothing, though an
/// empty `Name` parses.
pub(super) fn name_typed(text: &str) -> Option<Validated<Name>> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    Validated::<Name>::parse(text).ok()
}

/// The heading of a space whose catalogue names none yet.
pub(super) const UNNAMED_SPACE: ambre_commands::TitleWords =
    ambre_commands::words!("Unnamed space", "Espace sans nom");

/// The words and the class of one control that asks for a line of text.
#[derive(Clone, Copy)]
pub(super) struct PromptWords {
    /// The class of the form. The toggle and the field add `-toggle` and
    /// `-field` to it.
    class: StaticKey<ambre_core::CssClasses>,
    /// The words of the toggle.
    pub(super) toggle: ambre_commands::TitleWords,
    /// The accessible name of the field.
    label: ambre_commands::TitleWords,
    /// The words of the submit button.
    submit: ambre_commands::TitleWords,
}

pub(super) const NEW_CHANNEL: PromptWords = PromptWords {
    class: StaticKey::new("murmure-new-channel"),
    toggle: ambre_commands::words!("Create a channel", "Cr\u{e9}er un canal"),
    label: ambre_commands::words!("Name of the new channel", "Nom du nouveau canal"),
    submit: ambre_commands::words!("Create", "Cr\u{e9}er"),
};

/// The form the `+` of a category head opens (`MURMURE-847`).
pub(super) const SECTION_NEW_CHANNEL: PromptWords = PromptWords {
    class: StaticKey::new("murmure-section-new-channel"),
    ..NEW_CHANNEL
};

/// The form `Invite people` of the space switcher opens (`MURMURE-848`).
pub(super) const SWITCHER_INVITE: PromptWords = PromptWords {
    class: StaticKey::new("murmure-switch-invite"),
    ..INVITE_TO_SPACE
};

pub(super) const INVITE_TO_SPACE: PromptWords = PromptWords {
    class: StaticKey::new("murmure-space-invite"),
    toggle: ambre_commands::words!("Invite people", "Inviter des personnes"),
    label: ambre_commands::words!(
        "Email of the user to invite",
        "Adresse e-mail de la personne \u{e0} inviter"
    ),
    submit: ambre_commands::words!("Invite", "Inviter"),
};

/// A toggle that opens a form of one field. A submit hands the words typed
/// to `on_submit`, and sends the command it answers. A command sent closes
/// the form and clears the field; no command keeps both, so the user can
/// fix the words.
#[component]
pub(super) fn PromptControl(
    words: PromptWords,
    send: Callback<LogicCommand>,
    on_submit: Callback<String, Option<LogicCommand>>,
) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    let class = words.class.as_str();
    view! {
        <button
            r#type="button"
            class=format!("{class}-toggle")
            aria-expanded=move || open.get().aria()
            on:click=move |_| open.update(|o| *o = o.toggled())
        >
            <span class="murmure-toggle-icon" aria-hidden="true"></span>
            {ambre_commands::shown(&words.toggle)}
        </button>
        <PromptForm words=words send=send on_submit=on_submit open=open />
    }
}

/// The form of one field that a control opens, while `open` holds it open. A submit hands the
/// words typed to `on_submit`, and sends the command it answers. A command sent closes the form
/// and clears the field; no command keeps both. Escape closes it and sends nothing.
#[component]
pub(super) fn PromptForm(
    words: PromptWords,
    send: Callback<LogicCommand>,
    on_submit: Callback<String, Option<LogicCommand>>,
    open: RwSignal<ambre_chrome::Openness>,
) -> impl IntoView {
    let text = RwSignal::new(String::new());
    let class = words.class.as_str();
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if let Some(command) = on_submit.run(text.get_untracked()) {
            send.run(command);
            text.set(String::new());
            open.set(ambre_chrome::Openness::Closed);
        }
    };
    let on_keydown = move |ev: leptos::ev::KeyboardEvent| {
        if ev.key() == "Escape" {
            open.set(ambre_chrome::Openness::Closed);
        }
    };
    view! {
        <Show when=move || open.get() == ambre_chrome::Openness::Open>
            <form class=class on:submit=submit on:keydown=on_keydown>
                <input
                    class=format!("{class}-field")
                    r#type="text"
                    aria-label=ambre_commands::shown(&words.label)
                    placeholder=ambre_commands::shown(&words.label)
                    prop:value=move || text.get()
                    on:input=move |ev| text.set(event_target_value(&ev))
                />
                <button r#type="submit">{ambre_commands::shown(&words.submit)}</button>
            </form>
        </Show>
    }
}
