// ambre-trame/src/chrome/sort_dialog.rs
// ============================================================================
// The multi-column Sort dialog (`trame-sort`, "Sort range..."), the view of
// `ui::sort_form_state`. A small DOM dialog listing ordered sort levels
// (primary, secondary, ...), each a column picker + ascending/descending
// direction. It also carries a "data has header row" toggle and add/remove
// level. Applying emits a `SortApply` the launcher forwards as
// [`crate::message::TrameCommand::SortSelectionMulti`], over the
// selection. The Logic thread sorts the rows lexicographically by the
// keys (`trame-sort`) and replies `SortComplete`.
//
// The dialog is opened over a snapshot of the current selection bounds,
// published by the canvas view. The columns it offers are exactly the
// selection's columns. Each `SortKey::col` it emits is range-relative
// (`0` = the selection's left column), matching the `SortSelectionMulti` contract.
// ============================================================================

use ambre_bus::Col;
use ambre_chrome::For;
use ambre_core::Flag as _;
use ambre_core::index::Len;
use leptos::prelude::*;
use leptos_icons::Icon;

use crate::message::{HeaderRow, SortOrder};
use crate::render::col_label;
use crate::ui::sort_form_state::{Ask, Level, Msg, State};
pub use crate::ui::sort_form_state::{SortApply, SortDialogState};

/// The multi-column sort dialog. `state` carries the selection snapshot the sort
/// targets (set by the launcher when "Sort range..." is invoked); `on_apply`
/// emits the chosen levels.
#[component]
pub fn SortDialog(
    state: RwSignal<Option<SortDialogState>>,
    on_apply: Callback<SortApply>,
) -> impl IntoView {
    // The first page already shows a dialog open at the mount.
    let form = RwSignal::new(State::placed(state.get_untracked()));
    let send = move |msg: Msg| {
        let asks = form.try_update(|form| form.update(msg));
        for ask in asks.into_iter().flatten() {
            match ask {
                Ask::Sort(request) => on_apply.run(request),
                Ask::Close => state.set(None),
            }
        }
    };
    // The shared modal traps the focus and leaves the sheet inert
    // (`CHROME-028`, `CHROME-068`). Its signal follows the snapshot, and a
    // native close, Escape or the backdrop, clears the snapshot.
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    Effect::new(move |_| {
        let range = state.get();
        send(Msg::Placed(range));
        open.set(ambre_chrome::Openness::from_bool(range.is_some()));
    });

    // Each builds a part of the page, so a pick must not run it.
    let shown = Memo::new(move |_| state.with(Option::is_some));
    let levels = Memo::new(move |_| {
        form.with(|form| form.levels().iter().map(|l| l.id).collect::<Vec<_>>())
    });

    let level_row = move |id| {
        let key = move || form.with(|form| form.level(id)).map(|level| level.key);
        let order_is = move |order| key().is_some_and(|key| key.order == order);
        let first =
            move || form.with(|form| form.levels().first().map(|l: &Level| l.id) == Some(id));
        view! {
            <div class="ambre-sort-level">
                <span class="ambre-sort-rank">
                    {move || if first() { ambre_commands::tr!("Sort by") } else { ambre_commands::tr!("then by") }}
                </span>
                <select
                    class="ambre-sort-col"
                    aria-label=ambre_commands::tr!("Sort column")
                    on:change=move |ev| {
                        if let Ok(col) = event_target_value(&ev).parse::<u32>() {
                            send(Msg::ColumnPicked(id, Len::<Col>::new(col)));
                        }
                    }
                >
                    {move || state.get().into_iter().flat_map(SortDialogState::columns).map(|(offset, at)| view! {
                        <option
                            value=offset.get().to_string()
                            prop:selected=move || key().is_some_and(|key| key.col == offset)
                        >
                            {ambre_commands::trf!("Column {label}", label = col_label(at))}
                        </option>
                    }).collect::<Vec<_>>()}
                </select>
                <select
                    class="ambre-sort-dir"
                    aria-label=ambre_commands::tr!("Sort order")
                    on:change=move |ev| {
                        let order = if event_target_value(&ev) == "asc" {
                            SortOrder::Ascending
                        } else {
                            SortOrder::Descending
                        };
                        send(Msg::OrderPicked(id, order));
                    }
                >
                    <option value="asc" prop:selected=move || order_is(SortOrder::Ascending)>{ambre_commands::tr!("Ascending")}</option>
                    <option value="desc" prop:selected=move || order_is(SortOrder::Descending)>{ambre_commands::tr!("Descending")}</option>
                </select>
                <button
                    r#type="button"
                    class="ambre-sort-remove"
                    aria-label=ambre_commands::tr!("Remove sort level")
                    prop:disabled=move || !form.with(State::can_remove)
                    on:click=move |_| send(Msg::RemovePressed(id))
                >
                    <Icon icon=icondata::LuTrash />
                </button>
            </div>
        }
    };

    let body = move || {
        shown.get().then(|| view! {
            <div class="ambre-sort-dialog">
                <div class="ambre-sort-title">
                    <span class="ambre-sort-heading">{ambre_commands::tr!("Sort range")}</span>
                    <button r#type="button" class="ambre-sort-close" aria-label=ambre_commands::tr!("Close") on:click=move |_| send(Msg::Dismissed)>
                        <Icon icon=icondata::LuX />
                    </button>
                </div>

                <label class="ambre-sort-header-toggle">
                    <input
                        type="checkbox"
                        prop:checked=move || form.with(State::header) == HeaderRow::Present
                        on:change=move |_| send(Msg::HeaderToggled)
                    />
                    <span>{ambre_commands::tr!("Data has header row")}</span>
                </label>

                <div class="ambre-sort-levels">
                    <For each=move || levels.get() key=|id| *id children=level_row />
                </div>

                <div class="ambre-sort-actions">
                    <button
                        r#type="button"
                        class="ambre-sort-add"
                        prop:disabled=move || !form.with(State::can_add)
                        on:click=move |_| send(Msg::AddPressed)
                    >
                        <Icon icon=icondata::LuPlus />
                        <span>{ambre_commands::tr!("Add sort level")}</span>
                    </button>
                    <span class="ambre-sort-spacer"></span>
                    <button r#type="button" class="ambre-sort-cancel" on:click=move |_| send(Msg::Dismissed)>{ambre_commands::tr!("Cancel")}</button>
                    <button r#type="button" class="ambre-sort-apply" on:click=move |_| send(Msg::SortPressed)>{ambre_commands::tr!("Sort")}</button>
                </div>
            </div>
        })
    };

    view! {
        <ambre_chrome::Dialog
            open=open
            class={ambre_core::StaticKey::<ambre_core::CssClasses>::new("ambre-sort-modal")}
            label=ambre_commands::tr!("Sort range")
            on_close=Callback::new(move |()| send(Msg::Dismissed))
        >
            {body}
        </ambre_chrome::Dialog>
    }
}
