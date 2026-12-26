// ambre-trame/src/chrome/popovers/filter.rs
// The shared autofilter popover: the view of `ui::filter_form_state`.

use super::*;
use ambre_chrome::{For, Show};
use ambre_core::{Commands, StaticKey};

pub use crate::ui::commands::SheetFilter;
pub use crate::ui::filter_form_state::FilterPopoverState;
use crate::ui::filter_form_state::{Ask, FilterMode, Msg, State};

/// The condition operators offered by the popover, paired with their labels.
/// The `<select>` index maps back to the [`FilterOp`] of a pick.
const FILTER_OPS: &[(FilterOp, &str)] = &[
    (FilterOp::Eq, "equals"),
    (FilterOp::Ne, "not equals"),
    (FilterOp::Gt, "greater than"),
    (FilterOp::Lt, "less than"),
    (FilterOp::Gte, "greater or equal"),
    (FilterOp::Lte, "less or equal"),
    (FilterOp::Contains, "contains"),
    (FilterOp::NotContains, "does not contain"),
    (FilterOp::StartsWith, "starts with"),
    (FilterOp::IsEmpty, "is empty"),
    (FilterOp::IsNotEmpty, "is not empty"),
];

/// The shared filter popover (`trame-shared-filter`), anchored under the active
/// column header. It offers a "by values" mode (a checkbox list of the column's
/// distinct visible values) and a minimal "by condition" mode (operator + value).
/// Applying fires `on_apply` with the chosen [`FilterKind`]; "Clear filter"
/// routes through `on_command`, the shared command path. `values` is fed by the
/// launcher from [`crate::message::TrameEvent::ColumnValues`].
#[component]
pub fn FilterPopover(
    state: RwSignal<Option<FilterPopoverState>>,
    values: RwSignal<Vec<String>>,
    on_apply: Callback<FilterKind>,
    on_command: Callback<StaticKey<Commands>>,
) -> impl IntoView {
    // The first page already shows a popover open at the mount.
    let form = RwSignal::new(State::placed(state.get_untracked()));
    let send = move |msg: Msg| {
        let asks = form.try_update(|form| form.update(msg));
        for ask in asks.into_iter().flatten() {
            match ask {
                Ask::Apply(kind) => on_apply.run(kind),
                Ask::Clear => on_command.run(CLEAR_FILTER),
                Ask::Close => state.set(None),
            }
        }
    };
    Effect::new(move |_| send(Msg::Placed(state.get())));
    Effect::new(move |_| send(Msg::Listed(values.get())));

    // The list builds rows, so a letter typed in the condition must not run it.
    let listed = Memo::new(move |_| form.with(|form| form.listed().to_vec()));
    let place = move || form.with(State::place);
    let mode_is = move |mode| form.with(|form| form.mode() == mode);

    view! {
        <Show when=move || place().is_some()>
            <div
                class="ambre-filter-popover"
                style:position="fixed"
                style:left=move || place().map(|place| format!("{}px", place.at.x.get()))
                style:top=move || place().map(|place| format!("{}px", place.at.y.get()))
                style:z-index="50"
            >
                <div class="ambre-filter-head">
                    {move || place().map(|place| {
                        ambre_commands::trf!("Filter column {}", crate::render::col_label(place.col))
                    })}
                </div>
                <div class="ambre-filter-modes">
                    <button
                        class="mode"
                        aria-pressed=move || ambre_chrome::Pressed::from_bool(mode_is(FilterMode::Values)).aria()
                        on:click=move |_| send(Msg::ModePicked(FilterMode::Values))
                    >
                        {ambre_commands::tr!("By values")}
                    </button>
                    <button
                        class="mode"
                        aria-pressed=move || ambre_chrome::Pressed::from_bool(mode_is(FilterMode::Condition)).aria()
                        on:click=move |_| send(Msg::ModePicked(FilterMode::Condition))
                    >
                        {ambre_commands::tr!("By condition")}
                    </button>
                </div>

                <Show
                    when=move || mode_is(FilterMode::Values)
                    fallback=move || view! {
                        <div class="ambre-filter-cond">
                            <select on:change=move |ev| {
                                let picked = event_target_value(&ev).parse::<usize>().ok();
                                if let Some(&(op, _)) = picked.and_then(|i| FILTER_OPS.get(i)) {
                                    send(Msg::OperatorPicked(op));
                                }
                            }>
                                {FILTER_OPS
                                    .iter()
                                    .enumerate()
                                    .map(|(i, &(op, label))| view! {
                                        <option
                                            value=i.to_string()
                                            prop:selected=move || form.with(|form| form.op() == op)
                                        >
                                            {label}
                                        </option>
                                    })
                                    .collect_view()}
                            </select>
                            <input
                                type="text"
                                placeholder="value"
                                prop:value=move || form.with(|form| form.operand().to_owned())
                                on:input=move |ev| send(Msg::OperandTyped(event_target_value(&ev)))
                            />
                        </div>
                    }
                >
                    <div class="ambre-filter-values">
                        <For
                            each=move || listed.get()
                            key=|v| v.clone()
                            children=move |v: String| {
                                let toggled = v.clone();
                                let shown = v.clone();
                                view! {
                                    <label class="ambre-filter-value">
                                        <input
                                            type="checkbox"
                                            prop:checked=move || form.with(|form| form.is_checked(&v))
                                            on:change=move |_| send(Msg::ValueToggled(toggled.clone()))
                                        />
                                        <span>{shown}</span>
                                    </label>
                                }
                            }
                        />
                    </div>
                </Show>

                <div class="ambre-filter-actions">
                    <button class="primary" on:click=move |_| send(Msg::ApplyPressed)>
                        {ambre_commands::tr!("Apply")}
                    </button>
                    <button on:click=move |_| send(Msg::ClearPressed)>
                        {ambre_commands::tr!("Clear filter")}
                    </button>
                    <button on:click=move |_| send(Msg::CancelPressed)>
                        {ambre_commands::tr!("Cancel")}
                    </button>
                </div>
            </div>
        </Show>
    }
}
