//! The four combinations of shapes, as the bar and the panel show them
//! (`TOILE-FEAT-018`). Below two closed shapes they show disabled, with the
//! reason (`TOILE-UI-573`).

use ambre_chrome::commands::{Reach, find};
use ambre_chrome::{ActionButton, ActionFlow, Availability, Openness, Show};
use ambre_core::{Commands, StaticKey};
use leptos::html;
use leptos::prelude::*;

use super::icon_of;
use crate::ui::combine::{ALL, Combinable};
use crate::ui::commands::COMMANDS;
use crate::ui::panel;
use crate::ui::style::StyleModel;

/// The four entries, and why they are out of reach when they are.
pub(super) fn entries(
    model: RwSignal<Option<StyleModel>>,
    on_command: Callback<StaticKey<Commands>>,
) -> AnyView {
    let combines =
        Memo::new(move |_| model.with(|m| m.as_ref().map_or(Combinable::No, |m| m.combines)));
    let availability = Signal::derive(move || match combines.get() {
        Combinable::Yes => Availability::Enabled,
        Combinable::No => Availability::Disabled,
    });
    let buttons = ALL
        .iter()
        .filter_map(|&id| find(COMMANDS, id))
        .map(|command| {
            view! {
                <ActionButton
                    command=command
                    icon_of=icon_of
                    on_command=on_command
                    availability=availability
                />
            }
        })
        .collect_view();
    view! {
        <ActionFlow>{buttons}</ActionFlow>
        {move || (combines.get() == Combinable::No).then(|| view! {
            <p class="toile-hint">
                {ambre_commands::tr!("Combine needs two closed shapes.")}
            </p>
        })}
    }
    .into_any()
}

/// The Combine entry of the bar: a button that opens the four.
pub(super) fn combine_button(
    model: RwSignal<Option<StyleModel>>,
    on_command: Callback<StaticKey<Commands>>,
) -> AnyView {
    let open = RwSignal::new(Openness::Closed);
    let root = NodeRef::<html::Span>::new();
    ambre_chrome::close_outside(open, root);
    let popover = NodeRef::<html::Div>::new();
    ambre_chrome::place_on_open(root, popover);
    let choose = Callback::new(move |id| {
        on_command.run(id);
        open.set(Openness::Closed);
    });
    view! {
        <span class="ambre-color" node_ref=root data-reach=Reach::Property(panel::COMBINE).marker()>
            <ambre_chrome::IconButton
                icon=icondata::LuCombine
                label=ambre_commands::shown(&panel::property(panel::COMBINE).title)
                expanded=Some(open.into())
                size=ambre_chrome::ControlSize::Large
                look=ambre_chrome::IconLook::Ghost
                on_press=Callback::new(move |()| open.update(|o| *o = o.toggled()))
            />
            <Show when=move || open.get() == Openness::Open fallback=|| ()>
                <div class="ambre-color-popover toile-combine-popover" node_ref=popover>{entries(model, choose)}</div>
            </Show>
        </span>
    }
    .into_any()
}
