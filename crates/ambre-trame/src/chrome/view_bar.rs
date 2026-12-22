// ambre-trame/src/chrome/view_bar.rs
// The bar of an open filter view, above the grid.
//
// While this reader has a filter view open, a slim bar names it. The bar
// offers a menu and a labelled Leave (`TRAME-UI-260`), as the mockup draws it.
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
    let menu = RwSignal::new(Openness::Closed);
    let send = move |command: Option<TrameCommand>| {
        menu.set(Openness::Closed);
        if let Some(command) = command {
            on_data.run(command);
        }
    };
    move || {
        let open = views.with(ViewList::open_view)?;
        let name = match open {
            OpenView::Saved { name, .. } => name,
            OpenView::Temporary => {
                ambre_commands::tr!("Temporary view", "Vue temporaire").to_owned()
            }
        };
        let action = views.with_untracked(ViewList::bar_action);
        let entry = action.map(|action| {
            let words = match action {
                BarAction::Delete => ambre_commands::tr!("Delete the view", "Supprimer la vue"),
                BarAction::Save => {
                    ambre_commands::tr!(
                        "Save as a filter view",
                        "Enregistrer comme vue filtr\u{e9}e"
                    )
                }
            };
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
                        on:click=move |_| send(views.with_untracked(|v| v.bar_command(action)))
                    >
                        {words}
                    </button>
                </div>
            }
        });
        Some(view! {
            <div
                class="ambre-trame-view-bar"
                role="toolbar"
                aria-label=ambre_commands::tr!("Filter view", "Vue filtr\u{e9}e")
                title=ambre_commands::tr!(
                    "Your view alone: nothing changes for the others.",
                    "Votre vue seule : rien ne change pour les autres."
                )
            >
                <leptos_icons::Icon icon=icondata::LuFunnel />
                <span class="ambre-trame-view-name">{name}</span>
                <span class="ambre-trame-view-anchor">
                    <IconButton
                        look=IconLook::Ghost
                        icon=icondata::LuChevronDown
                        label=ambre_commands::tr!("View options", "Options de la vue")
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
                </span>
                <button
                    type="button"
                    class="ambre-trame-view-leave"
                    title=ambre_commands::tr!(
                        "Show the sheet as the others see it",
                        "Afficher la feuille comme les autres la voient"
                    )
                    on:click=move |_| send(views.with_untracked(ViewList::leave))
                >
                    {ambre_commands::tr!("Leave", "Quitter")}
                </button>
            </div>
        })
    }
}
