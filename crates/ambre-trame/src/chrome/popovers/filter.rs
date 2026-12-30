// ambre-trame/src/chrome/popovers/filter.rs
// The shared autofilter popover: the view of `ui::filter_form_state`.

use super::*;
use crate::message::ViewCriterion;
use ambre_chrome::{ChoiceRow, ChoiceView, For, PageAccess, Show, Writing};
use ambre_core::index::Pos;
use ambre_core::{Commands, StaticKey};

pub use crate::ui::commands::SheetFilter;
pub use crate::ui::filter_form_state::FilterPopoverState;
use crate::ui::filter_form_state::{Ask, Audience, FilterMode, Msg, State};

/// The condition operators offered by the popover, paired with their labels.
/// The row of the list maps back to the [`FilterOp`] of a pick.
const FILTER_OPS: &[(FilterOp, ambre_commands::TitleWords)] = &[
    (FilterOp::Eq, ambre_commands::words!("equals")),
    (FilterOp::Ne, ambre_commands::words!("not equals")),
    (FilterOp::Gt, ambre_commands::words!("greater than")),
    (FilterOp::Lt, ambre_commands::words!("less than")),
    (FilterOp::Gte, ambre_commands::words!("greater or equal")),
    (FilterOp::Lte, ambre_commands::words!("less or equal")),
    (FilterOp::Contains, ambre_commands::words!("contains")),
    (
        FilterOp::NotContains,
        ambre_commands::words!("does not contain"),
    ),
    (FilterOp::StartsWith, ambre_commands::words!("starts with")),
    (FilterOp::IsEmpty, ambre_commands::words!("is empty")),
    (FilterOp::IsNotEmpty, ambre_commands::words!("is not empty")),
];

/// The operators as the rows of the list, in the language of the page.
fn operators() -> Vec<ChoiceView> {
    let shown = |(_, label): &(FilterOp, _)| ChoiceView::text(ambre_commands::shown(label));
    FILTER_OPS.iter().map(shown).collect()
}

/// The row of `op` in the list.
fn row_of(op: FilterOp) -> Option<Pos<ChoiceRow>> {
    let at = FILTER_OPS.iter().position(|(one, _)| *one == op);
    at.map(Pos::from_usize)
}

/// The shared filter popover (`trame-shared-filter`), anchored under the active
/// column header. It offers a "by values" mode (a checkbox list of the column's
/// distinct visible values) and a minimal "by condition" mode (operator + value).
/// "For everyone" fires `on_apply` with the chosen [`FilterKind`], and "Only for
/// me" fires `on_own`. A reader sees the second alone (`TRAME-UI-328`). "Clear filter"
/// routes through `on_command`, the shared command path. `values` is fed by the
/// launcher from [`crate::message::TrameEvent::ColumnValues`].
#[component]
pub fn FilterPopover(
    state: RwSignal<Option<FilterPopoverState>>,
    values: RwSignal<Vec<String>>,
    on_apply: Callback<FilterKind>,
    on_own: Callback<ViewCriterion>,
    on_command: Callback<StaticKey<Commands>>,
) -> impl IntoView {
    // The first page already shows a popover open at the mount.
    let form = RwSignal::new(State::placed(state.get_untracked()));
    let send = move |msg: Msg| {
        let asks = form.try_update(|form| form.update(msg));
        for ask in asks.into_iter().flatten() {
            match ask {
                Ask::Apply(Audience::Everyone, kind) => on_apply.run(kind),
                Ask::Apply(Audience::Me, kind) => {
                    if let Some(place) = state.get_untracked() {
                        on_own.run(ViewCriterion {
                            col: place.col,
                            kind,
                        });
                    }
                }
                Ask::Clear => on_command.run(CLEAR_FILTER),
                Ask::Close => state.set(None),
            }
        }
    };
    Effect::new(move |_| send(Msg::Placed(state.get())));
    Effect::new(move |_| send(Msg::Listed(values.get())));

    // The list builds rows, so a letter typed in the condition must not run it.
    let listed = Memo::new(move |_| form.with(|form| form.listed().to_vec()));
    let access = PageAccess::here();
    let writes = move || access.writing() == Writing::Allowed;
    let mode_is = move |mode| form.with(|form| form.mode() == mode);

    view! {
        <Show when=move || state.with(Option::is_some)>
            <div
                class="ambre-filter-popover"
                style:position="fixed"
                style:left=move || state.get().map(|place| format!("{}px", place.at.x.get()))
                style:top=move || state.get().map(|place| format!("{}px", place.at.y.get()))
                style:z-index="50"
            >
                <div class="ambre-filter-head">
                    {move || state.get().map(|place| {
                        ambre_commands::trf!("Filter column {}", crate::render::col_label(place.col))
                    })}
                </div>
                <div class="ambre-filter-modes">
                    <button
                        r#type="button"
                        class="mode"
                        aria-pressed=move || ambre_chrome::Pressed::from_bool(mode_is(FilterMode::Values)).aria()
                        on:click=move |_| send(Msg::ModePicked(FilterMode::Values))
                    >
                        {ambre_commands::tr!("By values")}
                    </button>
                    <button
                        r#type="button"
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
                            <ambre_chrome::Select
                                label=ambre_commands::tr!("Condition")
                                choices=operators()
                                selected=Signal::derive(move || form.with(|form| row_of(form.op())))
                                on_pick=Callback::new(move |row: Pos<ChoiceRow>| {
                                    let picked = row.to_index().and_then(|at| FILTER_OPS.get(at));
                                    if let Some(&(op, _)) = picked {
                                        send(Msg::OperatorPicked(op));
                                    }
                                })
                            />
                            <input
                                type="text"
                                aria-label=ambre_commands::tr!("Value")
                                placeholder=ambre_commands::tr!("Value")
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
                    {move || writes().then(|| view! {
                        <button r#type="button" class="primary" on:click=move |_| send(Msg::ApplyPressed(Audience::Everyone))>
                            {ambre_commands::tr!("For everyone")}
                        </button>
                    })}
                    <button
                        r#type="button"
                        class:primary=move || !writes()
                        on:click=move |_| send(Msg::ApplyPressed(Audience::Me))
                    >
                        {ambre_commands::tr!("Only for me")}
                    </button>
                    {move || writes().then(|| view! {
                        <button r#type="button" on:click=move |_| send(Msg::ClearPressed)>
                            {ambre_commands::tr!("Clear filter")}
                        </button>
                    })}
                    <button r#type="button" on:click=move |_| send(Msg::CancelPressed)>
                        {ambre_commands::tr!("Cancel")}
                    </button>
                </div>
            </div>
        </Show>
    }
}
