//! An entry of the creation bar that opens a menu of commands.

use ambre_commands::{Command, Reach};
use ambre_core::{Commands, StaticKey};
use leptos::html;
use leptos::prelude::*;

use crate::Openness;

/// One entry of the creation bar for several commands of one family. The
/// menu opens above the bar and takes the focus. A row closes it, then runs
/// its command (`CHROME-707`).
#[component]
pub fn CreationMenu(
    icon: icondata::Icon,
    label: &'static str,
    /// The command of the family that has a chord, which the tooltip of the
    /// button tells.
    #[prop(optional_no_strip)]
    named: Option<&'static Command>,
    /// The rows, in order.
    commands: Vec<&'static Command>,
    resolve: fn(&Command) -> Option<icondata::Icon>,
    run: Callback<StaticKey<Commands>>,
    /// The box of the button: a large ghost in the bar, another in a panel.
    #[prop(default = crate::ControlSize::Large)]
    size: crate::ControlSize,
    #[prop(default = crate::IconLook::Ghost)] look: crate::IconLook,
) -> impl IntoView {
    let open = RwSignal::new(Openness::Closed);
    let close = move || open.set(Openness::Closed);
    let root = NodeRef::<html::Span>::new();
    let list = NodeRef::<html::Div>::new();
    crate::close_outside(open, root);
    // An opened menu takes the focus, so the keys reach it (`CHROME-026`).
    Effect::new(move |_| {
        if let Some(list) = list.get() {
            crate::focus_first_item(&list);
        }
    });
    let row = move |command: &'static Command| {
        let id = command.id;
        view! {
            <button
                r#type="button"
                role="menuitem"
                class="ambre-menu-item"
                data-reach=Reach::Command(id).marker()
                on:click=move |_| {
                    close();
                    run.run(id);
                }
            >
                {resolve(command).map(|icon| view! { <leptos_icons::Icon icon=icon /> })}
                <span>{command.title.pick(&crate::language()).into_string()}</span>
                {command.chord().map(|binding| view! { <crate::Kbd binding=binding /> })}
            </button>
        }
    };
    view! {
        <span class="ambre-creation-menu" node_ref=root>
            <crate::IconButton
                icon=icon
                label=label
                chord=named.and_then(Command::chord)
                reach=named.map(|command| Reach::Command(command.id))
                expanded=Some(open.into())
                size=size
                look=look
                on_press=Callback::new(move |()| open.update(|o| *o = o.toggled()))
            >
                <span class="ambre-creation-arrow" aria-hidden="true">
                    <leptos_icons::Icon icon=icondata::LuChevronDown />
                </span>
            </crate::IconButton>
            // The list is drawn when it opens: a hidden one takes no focus.
            {move || {
                (open.get() == Openness::Open)
                    .then(|| {
                        view! {
                            <div
                                class="ambre-creation-menu-list"
                                role="menu"
                                aria-label=label
                                node_ref=list
                                on:keydown=move |ev| {
                                    if let Some(list) = list.get_untracked() {
                                        crate::on_menu_keydown(&ev, &list, close);
                                    }
                                }
                            >
                                {commands.iter().map(|command| row(command)).collect_view()}
                            </div>
                        }
                    })
            }}
        </span>
    }
    .into_any()
}
