// ambre-trame/src/chrome/view_bar.rs
// The bar of an open filter view, above the grid.
//
// While this reader has a filter view open, a slim bar names it. The bar
// deletes a saved view from its menu, saves a temporary one for everyone, and
// offers a labelled Leave (`TRAME-UI-244`).
// The view is this reader's alone: the bar reads the `FilterViews` answer the
// relay keeps, and no peer sees it (`TRAME-FEAT-014`).

use ambre_chrome::{IconButton, IconLook, Openness};
use leptos::prelude::*;

use crate::message::TrameCommand;
use crate::ui::data_forms::{BarAction, OpenView, ViewList};

/// The bar of the open view, or nothing while no view is open.
#[component]
pub fn FilterViewBar(
    /// The views of the active sheet and the one open, as the relay keeps them.
    views: RwSignal<ViewList>,
    /// Where the bar sends Leave and the entry of its menu.
    on_data: Callback<TrameCommand>,
) -> impl IntoView {
    let access = ambre_chrome::PageAccess::here();
    let menu = RwSignal::new(Openness::Closed);
    let send = move |command: Option<TrameCommand>| {
        menu.set(Openness::Closed);
        if let Some(command) = command {
            on_data.run(command);
        }
    };
    move || {
        let open = views.with(ViewList::open_view)?;
        // A saved view stands in the list of each member: what is private is
        // that it is open.
        let (name, note) = match open {
            OpenView::Saved { name, .. } => (name, ambre_commands::tr!("Open for you alone.")),
            OpenView::Temporary => (
                ambre_commands::tr!("Only for me").to_owned(),
                ambre_commands::tr!("Nobody else sees this filter."),
            ),
        };
        // A reader leaves the view, and saves or deletes none (`CHROME-696`).
        let action = views
            .with_untracked(ViewList::bar_action)
            .filter(|_| access.writing() == ambre_chrome::Writing::Allowed);
        let act = move |action| send(views.with_untracked(|v| v.bar_command(action)));
        let save = (action == Some(BarAction::Save)).then(|| {
            view! {
                <button
                    type="button"
                    class="ambre-trame-view-save"
                    on:click=move |_| act(BarAction::Save)
                >
                    {ambre_commands::tr!("Save for everyone")}
                </button>
            }
        });
        let entry = (action == Some(BarAction::Delete)).then(|| {
            // The shared menu keyboard: arrows, Enter and Escape
            // (`CHROME-026`). An opened menu takes the focus on its item.
            let node = NodeRef::<leptos::html::Div>::new();
            Effect::new(move |_| {
                if menu.get() == Openness::Open
                    && let Some(el) = node.get()
                {
                    ambre_chrome::focus_first_item(&el);
                }
            });
            view! {
                <div
                    class="ambre-trame-view-menu"
                    role="menu"
                    node_ref=node
                    data-open=move || menu.get().aria()
                    on:keydown=move |ev: web_sys::KeyboardEvent| {
                        if let Some(el) = node.get_untracked() {
                            ambre_chrome::on_menu_keydown(&ev, &el, || menu.set(Openness::Closed));
                        }
                    }
                >
                    <button
                        type="button"
                        role="menuitem"
                        on:click=move |_| act(BarAction::Delete)
                    >
                        {ambre_commands::tr!("Delete the view")}
                    </button>
                </div>
            }
        });
        Some(view! {
            <div
                class="ambre-trame-view-bar"
                role="toolbar"
                aria-label=ambre_commands::tr!("Filter view")
                title=ambre_commands::tr!(
                    "Your view alone: nothing changes for the others."
                )
            >
                <leptos_icons::Icon icon=icondata::LuFunnel />
                <span class="ambre-trame-view-name" title=name.clone()>{name.clone()}</span>
                <span class="ambre-trame-view-note">
                    {note}
                </span>
                {entry.map(|entry| view! { <span class="ambre-trame-view-anchor">
                    <IconButton
                        look=IconLook::Ghost
                        icon=icondata::LuChevronDown
                        label=ambre_commands::tr!("View options")
                        expanded=Some(Signal::derive(move || menu.get()))
                        on_press=Callback::new(move |()| {
                            menu.update(|m| {
                                *m = match m {
                                    Openness::Open => Openness::Closed,
                                    Openness::Closed => Openness::Open,
                                };
                            });
                        })
                    />
                    {entry}
                </span> })}
                {save}
                <button
                    type="button"
                    class="ambre-trame-view-leave"
                    title=ambre_commands::tr!(
                        "Show the sheet as the others see it"
                    )
                    on:click=move |_| send(views.with_untracked(ViewList::leave))
                >
                    {ambre_commands::tr!("Leave")}
                </button>
            </div>
        })
    }
}
