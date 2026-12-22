// ambre-trame/src/chrome/cell_list.rs
// The dropdown of a list cell, under the cell on a desktop and a sheet on a
// phone (`TRAME-UI-264`).
//
// The view raises the intent from the arrow of the cell or Alt+Down. The
// launcher asks the values, and the relay keeps the answer in `CellList`.
// The dropdown takes the focus on the value the cell holds. The shared menu
// keyboard moves it, Enter picks, and Escape closes (`CHROME-026`). A press
// outside closes it, so the grid under it does not move while it is open.

use ambre_chrome::{IconButton, IconLook};
use leptos::prelude::*;

use crate::message::TrameCommand;
use crate::ui::cell_list::CellList;

/// The dropdown of the active list cell, or nothing while it is closed.
#[component]
pub fn CellListPopover(
    /// The dropdown, as the relay keeps it.
    list: RwSignal<CellList>,
    /// Where a pick sends the write of its value.
    on_data: Callback<TrameCommand>,
) -> impl IntoView {
    let node = NodeRef::<leptos::html::Div>::new();
    let close = move || list.set(CellList::Closed);
    let pick = move |index: usize| {
        if let Some(command) = list.try_update(|l| l.pick(index)).flatten() {
            on_data.run(command);
        }
    };
    // An open dropdown takes the focus on the value the cell holds, or on
    // its first value. Escape gives it back to the grid.
    Effect::new(move |_| {
        if list.with(|l| l.shown().is_some())
            && let Some(el) = node.get()
        {
            ambre_chrome::focus_first_item(&el);
            if let Ok(Some(on)) = el.query_selector("[aria-checked=\"true\"]")
                && let Ok(on) = leptos::wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlElement>(on)
            {
                let _ = on.focus();
            }
        }
    });
    move || {
        let at = list.with(CellList::at)?;
        let shown = list.with(|l| l.shown().cloned())?;
        let (x, y) = (format!("{}px", at.x.get()), format!("{}px", at.y.get()));
        let items = shown
            .values
            .iter()
            .enumerate()
            .map(|(index, value)| {
                let on = ambre_chrome::Pressed::from_bool(*value == shown.current);
                view! {
                    <button
                        type="button"
                        role="menuitemradio"
                        class="ambre-trame-list-item"
                        aria-checked=on.aria()
                        on:click=move |_| pick(index)
                    >
                        <span class="ambre-trame-list-mark" aria-hidden="true">
                            {(on == ambre_chrome::Pressed::On)
                                .then(|| view! { <leptos_icons::Icon icon=icondata::LuCheck /> })}
                        </span>
                        {value.clone()}
                    </button>
                }
            })
            .collect_view();
        let title = ambre_commands::trf!("Values of {}", "Valeurs de {}", shown.cell_name());
        Some(view! {
            <div class="ambre-trame-list-backdrop" on:pointerdown=move |_| close()></div>
            <div class="ambre-trame-list" style:left=x style:top=y>
                <div class="ambre-sheet-grab" aria-hidden="true"></div>
                <div class="ambre-trame-list-head">
                    <span class="ambre-trame-list-title">
                        {shown.cell_name()}
                        <span class="ambre-trame-list-kind">
                            {ambre_commands::tr!("List of values", "Liste de valeurs")}
                        </span>
                    </span>
                    <IconButton
                        look=IconLook::Ghost
                        icon=icondata::LuX
                        label=ambre_commands::tr!("Close", "Fermer")
                        on_press=Callback::new(move |()| close())
                    />
                </div>
                <div
                    class="ambre-trame-list-menu"
                    role="menu"
                    aria-label=title
                    node_ref=node
                    on:keydown=move |ev: web_sys::KeyboardEvent| {
                        if let Some(el) = node.get_untracked() {
                            ambre_chrome::on_menu_keydown(&ev, &el, close);
                        }
                    }
                >
                    {items}
                </div>
            </div>
        })
    }
}
