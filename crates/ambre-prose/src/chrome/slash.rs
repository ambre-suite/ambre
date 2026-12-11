//! The slash menu as the view published it
//! (`features/ambre-spec-prose-slash-command.md section 4`).

use ambre_core::{Css, Px};
use leptos::prelude::*;

use super::signals::ProseSignals;

/// How far below the slash's line the menu sits, in CSS pixels.
const MENU_DROP: Px<Css> = Px::<Css>::new(4.0);

/// The slash menu under the caret
/// (`features/ambre-spec-prose-slash-command.md section 4`).
///
/// It renders what the view published. A picked item goes back to the view
/// by its place in the list: the menu sends nothing itself (`PROSE-UI-088`,
/// `PROSE-UI-089`).
#[component]
pub fn ProseSlashMenu(signals: ProseSignals) -> impl IntoView {
    move || {
        let menu = signals.slash.get();
        let at = menu.anchor?.on_page(signals.canvas_origin.get());
        let left = format!("{}px", at.x.get());
        let top = format!("{}px", (at.y + MENU_DROP).get());
        let items = menu.items.iter_enumerated().map(|(index, label)| {
            let selected = if index == menu.selected {
                "true"
            } else {
                "false"
            };
            view! {
                <li
                    class="ambre-prose-slash-item"
                    role="option"
                    aria-selected=selected
                    on:mousedown=|ev: web_sys::MouseEvent| ev.prevent_default()
                    on:click=move |_| signals.slash_pick.set(Some(index))
                >
                    {*label}
                </li>
            }
        });
        Some(view! {
            <ul
                class="ambre-prose-slash-menu"
                style:position="fixed"
                style:left=left
                style:top=top
                style:z-index="62"
                role="listbox"
                aria-label=ambre_commands::tr!("Insert", "Ins\u{e9}rer")
            >
                {items.collect_view()}
            </ul>
        })
    }
}
