//! The find panel on the page. It shows its state and sends messages.

use ambre_core::{Availability, Flag as _, StepDirection};
use leptos::html;
use leptos::prelude::*;

use super::port::FindPort;
use super::state::{FindMode, FindMsg, FindState, FindToggle, ReplaceReach};
use crate::{IconButton, IconLook, Openness, PageAccess, Pressed};

/// The words of a refinement.
fn toggle_words(toggle: FindToggle) -> &'static str {
    match toggle {
        FindToggle::MatchCase => ambre_commands::tr!("Match case"),
        FindToggle::WholeWord => ambre_commands::tr!("Whole word"),
        FindToggle::WholeCell => ambre_commands::tr!("Whole cell"),
        FindToggle::InFormulas => ambre_commands::tr!("In formulas"),
        FindToggle::AllSheets => ambre_commands::tr!("All sheets"),
    }
}

/// The find panel, at the top right of the page.
#[component]
pub fn FindPanel(port: FindPort) -> impl IntoView {
    let state = port.state;
    let read = move |of: fn(&FindState) -> bool| Memo::new(move |_| state.with(of));
    let rows = Memo::new(move |_| port.rows());
    let shown = Memo::new(move |_| rows.get().is_some());
    let replacing = Memo::new(move |_| rows.get() == Some(FindMode::Replace));
    let may_replace = read(FindState::may_replace);
    let step = Signal::derive({
        let can = read(FindState::can_step);
        move || Availability::from_bool(can.get())
    });
    let can_replace = read(FindState::can_replace);
    let field = NodeRef::<html::Input>::new();

    let access = PageAccess::here();
    Effect::new(move |_| port.send(FindMsg::Access(access.writing())));
    // Each opening takes the keys to the query, its text selected.
    Effect::new(move |_| {
        port.opened.track();
        if let Some(input) = field.get()
            && state.with_untracked(|state| state.rows().is_some())
        {
            let _ = input.focus();
            input.select();
        }
    });

    let on_key =
        move |ev: web_sys::KeyboardEvent, enter: FindMsg| match crate::typed_key(&ev).as_str() {
            "Enter" => {
                ev.prevent_default();
                port.send(enter);
            }
            "Escape" => {
                ev.prevent_default();
                port.send(FindMsg::Close);
            }
            _ => {}
        };
    let step_button = move |direction, icon, words: &'static str, class| {
        view! {
            <IconButton
                look=IconLook::Ghost
                icon=icon
                label=words
                availability=step
                class=class
                on_press=Callback::new(move |()| port.send(FindMsg::Step(direction)))
            />
        }
    };
    let replace_button =
        move |reach, words: &'static str, name: &'static str, class: &'static str| {
            view! {
                <button
                    r#type="button"
                    class=format!("ambre-find-button {class}")
                    aria-label=name
                    title=name
                    disabled=move || !can_replace.get()
                    on:click=move |_| port.send(FindMsg::Replace(reach))
                >
                    {words}
                </button>
            }
        };
    let toggle_button = move |toggle: FindToggle| {
        view! {
            <button
                r#type="button"
                class="ambre-find-button ambre-find-option"
                aria-pressed=move || {
                    Pressed::from_bool(state.with(|state| state.is_on(toggle))).aria()
                }
                on:click=move |_| port.send(FindMsg::Turn(toggle))
            >
                {toggle_words(toggle)}
            </button>
        }
    };
    let toggles = Memo::new(move |_| state.with(|state| state.toggles().collect::<Vec<_>>()));

    let panel = move || {
        view! {
            <div class="ambre-find-panel" role="search">
                <div class="ambre-find-row">
                    <crate::Show when=move || may_replace.get()>
                        <IconButton
                            look=IconLook::Ghost
                            icon=Signal::derive(move || {
                                if replacing.get() {
                                    icondata::LuChevronDown
                                } else {
                                    icondata::LuChevronRight
                                }
                            })
                            label=Signal::derive(move || {
                                if replacing.get() {
                                    ambre_commands::tr!("Hide replace").to_owned()
                                } else {
                                    ambre_commands::tr!("Show replace").to_owned()
                                }
                            })
                            expanded=Some(Signal::derive(move || Openness::from_bool(replacing.get())))
                            class="ambre-find-toggle"
                            on_press=Callback::new(move |()| port.send(FindMsg::TurnReplace))
                        />
                    </crate::Show>
                    <span class="ambre-find-field">
                        <input
                            type="text"
                            class="ambre-find-input"
                            placeholder=ambre_commands::tr!("Find")
                            aria-label=ambre_commands::tr!("Find")
                            node_ref=field
                            prop:value=move || state.with(|state| state.query().to_owned())
                            on:input=move |ev| port.send(FindMsg::Query(event_target_value(&ev)))
                            on:keydown=move |ev: web_sys::KeyboardEvent| {
                                let direction = if ev.shift_key() {
                                    StepDirection::Backward
                                } else {
                                    StepDirection::Forward
                                };
                                on_key(ev, FindMsg::Step(direction));
                            }
                        />
                        <span class="ambre-find-count" role="status">
                            {move || state.with(FindState::count)}
                        </span>
                    </span>
                    {step_button(
                        StepDirection::Backward,
                        icondata::LuChevronUp,
                        ambre_commands::tr!("Previous match"),
                        "ambre-find-prev",
                    )}
                    {step_button(
                        StepDirection::Forward,
                        icondata::LuChevronDown,
                        ambre_commands::tr!("Next match"),
                        "ambre-find-next",
                    )}
                    <IconButton
                        look=IconLook::Ghost
                        icon=icondata::LuX
                        label=ambre_commands::tr!("Close")
                        class="ambre-find-close"
                        on_press=Callback::new(move |()| port.send(FindMsg::Close))
                    />
                </div>
                <crate::Show when=move || replacing.get()>
                    <div class="ambre-find-row ambre-find-indent">
                        <span class="ambre-find-field">
                            <input
                                type="text"
                                class="ambre-find-input"
                                placeholder=ambre_commands::tr!("Replace with")
                                aria-label=ambre_commands::tr!("Replace with")
                                prop:value=move || state.with(|state| state.replacement().to_owned())
                                on:input=move |ev| {
                                    port.send(FindMsg::Replacement(event_target_value(&ev)));
                                }
                                on:keydown=move |ev| {
                                    on_key(ev, FindMsg::Replace(ReplaceReach::Current));
                                }
                            />
                        </span>
                        {replace_button(
                            ReplaceReach::Current,
                            ambre_commands::tr!("Replace"),
                            ambre_commands::tr!("Replace"),
                            "ambre-find-replace",
                        )}
                        {replace_button(
                            ReplaceReach::Every,
                            ambre_commands::tr!("All"),
                            ambre_commands::tr!("Replace all"),
                            "ambre-find-replace-all",
                        )}
                    </div>
                </crate::Show>
                <div class="ambre-find-opts" class:ambre-find-indent=move || may_replace.get()>
                    {move || toggles.get().into_iter().map(toggle_button).collect_view()}
                </div>
            </div>
        }
    };
    view! { <crate::Show when=move || shown.get()>{panel()}</crate::Show> }
}
