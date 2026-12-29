// ambre-trame/src/chrome/formula_help.rs
// The help under the formula bar: the functions that complete the name being
// typed, then the arguments of the call the caret stands in.
//
// The focus never enters it. The cell or the bar keeps the caret, and its keys
// move the choice (`TRAME-UI-372`).

use ambre_core::index::Pos;
use leptos::prelude::*;

use crate::ui::completion::{AtCaret, FormulaHelp, LiveEdit, Offer, arguments, offer_at};
use crate::ui::functions::Function;

/// The id of the list, which the field names for a screen reader.
pub(crate) const LIST_ID: &str = "ambre-formula-offers";

/// The id of the option at `place`.
pub(crate) fn option_id(place: Pos<Offer>) -> String {
    format!("{LIST_ID}-{}", place.get())
}

/// The functions offered, or the arguments of the open call.
#[component]
pub(crate) fn FormulaHelpBox(
    /// What the open session of the grid holds.
    live: RwSignal<LiveEdit>,
    /// Take the function at a place of the list.
    on_take: Callback<Pos<Offer>>,
) -> impl IntoView {
    move || match live.get() {
        LiveEdit::Formula(FormulaHelp::Offers { offers, chosen }) => {
            let rows = offers
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(place, function)| offer(Pos::from_usize(place), function, chosen, on_take))
                .collect_view();
            // The cell editor takes no list for its own, so a reader hears the
            // chosen function from here.
            let said = offer_at(&offers, chosen)
                .map(|f| format!("{}. {}", f.name, ambre_commands::shown(&f.line)));
            view! {
                <div class="ambre-formula-help">
                    <div role="listbox" id=LIST_ID aria-label=ambre_commands::tr!("Functions")>
                        {rows}
                    </div>
                    <span class="ambre-a11y-live" role="status">{said}</span>
                </div>
            }
            .into_any()
        }
        LiveEdit::Formula(FormulaHelp::Call { function, argument }) => {
            let args = arguments(
                function.args.as_ref().map_or("", ambre_commands::shown),
                argument,
            );
            let last = args.len().saturating_sub(1);
            let args = args
                .into_iter()
                .enumerate()
                .map(|(nth, (part, on))| {
                    let mark = (on == AtCaret::Here).then_some("true");
                    let comma = (nth < last).then_some(", ");
                    view! { <span data-on=mark>{part}</span>{comma} }
                })
                .collect_view();
            view! {
                <div class="ambre-formula-help">
                    <div class="ambre-formula-call">{function.name}"("{args}")"</div>
                </div>
            }
            .into_any()
        }
        _ => ().into_any(),
    }
}

/// One function of the list: its name and its line.
fn offer(
    place: Pos<Offer>,
    function: &'static Function,
    chosen: Pos<Offer>,
    on_take: Callback<Pos<Offer>>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            role="option"
            id=option_id(place)
            class="ambre-formula-offer"
            tabindex="-1"
            aria-selected=if place == chosen { "true" } else { "false" }
            on:mousedown=move |ev| ev.prevent_default()
            on:click=move |_| on_take.run(place)
        >
            <b>{function.name}</b>
            <small>{ambre_commands::shown(&function.line)}</small>
        </button>
    }
}
