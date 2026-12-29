//! The menu of a row, in the list of documents and in the trash. An entry is
//! plain data, so both menus draw through one view.

use super::*;

/// The classes of an entry that loses the document.
pub(super) const LOSES: &str = "ambre-menu-item ambre-home-delete";

/// One entry of the menu of a row.
pub(super) struct Entry {
    pub(super) icon: icondata::Icon,
    pub(super) words: &'static str,
    pub(super) class: &'static str,
    /// Whether it waits for the network, so shows unavailable.
    pub(super) waits: bool,
    /// Whether a separator stands over it.
    pub(super) parts: bool,
    pub(super) run: Callback<()>,
}

impl Entry {
    fn view(self, rows: Rows) -> impl IntoView {
        let run = self.run;
        view! {
            {self.parts.then(|| view! { <hr class="ambre-menu-sep" /> })}
            <button
                r#type="button"
                role="menuitem"
                class=self.class
                disabled=self.waits
                on:click=move |_| {
                    rows.menu_for.set(None);
                    run.run(());
                }
            >
                <Icon icon=self.icon />
                <span>{self.words}</span>
            </button>
        }
    }
}

/// The More control of the row of `name`, which opens and closes its menu.
/// The row of a document takes one stop of the Tab key, on its name
/// (`CHROME-517`), so it takes this control out of the order.
pub(super) fn more_button(
    rows: Rows,
    id: Id<Document>,
    name: ComposedName,
    tabindex: Option<&'static str>,
) -> AnyView {
    let open = move || rows.menu_for.get() == Some(id);
    view! {
        <button
            r#type="button"
            class="ambre-home-more"
            tabindex=tabindex
            aria-label=name.accessible_name(ambre_chrome::commands::tr!("more actions"))
            aria-haspopup="menu"
            aria-expanded=move || if open() { "true" } else { "false" }
            on:click=move |_| rows.menu_for.update(|m| *m = if *m == Some(id) { None } else { Some(id) })
        >
            <Icon icon=icondata::LuEllipsis />
        </button>
    }
    .into_any()
}

/// The menu of a row: its entries, then its notes. It opens as a popover, or
/// as a sheet on a phone. A press on an entry closes it.
pub(super) fn menu_frame(
    rows: Rows,
    id: Id<Document>,
    kind: DocType,
    name: ComposedName,
    entries: Vec<Entry>,
    notes: Vec<&'static str>,
) -> AnyView {
    let menu_ref = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if let Some(menu) = menu_ref.get() {
            ambre_chrome::focus_first_item(&menu);
        }
    });
    let close = move || rows.menu_for.set(None);
    let head_id = format!("ambre-home-menu-{id}");
    let labelled_by = head_id.clone();
    view! {
        <div class="ambre-home-scrim ambre-home-menu-scrim" on:click=move |_| close()></div>
        <div
            class="ambre-home-rowmenu"
            role="menu"
            aria-labelledby=labelled_by
            node_ref=menu_ref
            on:keydown=move |ev| {
                if let Some(menu) = menu_ref.get_untracked() {
                    ambre_chrome::on_menu_keydown(&ev, &menu, close);
                }
            }
        >
            // A phone lays the menu out as a sheet: a grab bar, then a head
            // with a close button (`CHROME-613`). A popover shows neither.
            <span class="ambre-sheet-grab" aria-hidden="true"></span>
            <div class="ambre-home-sheet-head">
                {tile(kind)}
                <b id=head_id>{name.into_view()}</b>
                <button
                    r#type="button"
                    class="ambre-home-sheet-close"
                    aria-label=ambre_chrome::commands::tr!("Close")
                    on:click=move |_| close()
                >
                    <Icon icon=icondata::LuX />
                </button>
            </div>
            {entries.into_iter().map(|entry| entry.view(rows)).collect_view()}
            {notes.into_iter().map(|note| view! { <p class="ambre-home-menu-note">{note}</p> }).collect_view()}
        </div>
    }
    .into_any()
}
