// ambre-chrome/src/options_dialog.rs
// ============================================================================
// The options dialog of an export (`CHROME-303`, `CHROME-452` to
// `CHROME-454`).
//
// A row of the Export submenu whose label ends on an ellipsis answers an
// `OptionsAsk`. This one dialog draws it for every application. It shows a
// heading, the lines that state what the file holds, one list per question,
// and Cancel and Export. It is the shared modal of the chrome, so it holds the
// frame loop and closes on Escape and on the backdrop (`CHROME-011`,
// `CHROME-088`). Nothing leaves it before Export.
// ============================================================================

use ambre_commands::options::{Answers, Choices, OptionsAsk, Questions};
use ambre_core::index::{Len, Pos};
use leptos::prelude::*;

use crate::{ChoiceRow, ChoiceView, Dialog, Openness, Select};

/// The options dialog of an export. `ask` holds the open request, `None` once
/// the dialog closes; `on_answer` takes the command a press on Export builds
/// (`CHROME-453`).
#[component]
pub fn OptionsDialog<C: 'static>(
    /// The request the dialog shows. The dialog clears it when it closes.
    ask: RwSignal<Option<OptionsAsk<C>>, LocalStorage>,
    /// The command the answers become, on Export alone.
    on_answer: Callback<C>,
) -> impl IntoView {
    let open = RwSignal::new(Openness::Closed);
    let answers = RwSignal::new(Answers::first(&ambre_core::index::IdxVec::new()));
    // Each opening starts on the first choice of each question
    // (`CHROME-454`).
    Effect::new(move |_| {
        let first = ask.with(|asked| asked.as_ref().map(|a| Answers::first(&a.questions)));
        match first {
            Some(first) => {
                answers.set(first);
                open.set(Openness::Open);
            }
            None => open.set(Openness::Closed),
        }
    });
    // Escape, the backdrop and Cancel drop the request: no file is written
    // (`CHROME-452`).
    let drop_ask = move || {
        if ask.with_untracked(Option::is_some) {
            ask.set(None);
        }
    };
    let export = move |_| {
        let Some(asked) = ask.try_update(Option::take).flatten() else {
            return;
        };
        if let Some(command) = (asked.build)(&answers.get_untracked()) {
            on_answer.run(command);
        }
    };
    let said = |words: &ambre_commands::TitleWords| words.pick(&crate::language()).into_string();
    let body = move || {
        ask.with(|asked| {
            asked.as_ref().map(|asked| {
                let notes = asked
                    .notes
                    .iter()
                    .map(|note| view! { <p class="ambre-options-note">{said(note)}</p> })
                    .collect_view();
                let questions = asked
                    .questions
                    .iter_enumerated()
                    .map(|(at, question)| {
                        let choices: Vec<ChoiceView> = question
                            .choices
                            .iter()
                            .map(|words| ChoiceView::text(said(words)))
                            .collect();
                        let label = question.label;
let rows = Len::<ChoiceRow>::of(choices.len());
                        let selected =
                            Signal::derive(move || row_of(answers.with(|a| a.pick(at)), rows));
                        let on_pick = Callback::new(move |row: Pos<ChoiceRow>| {
                            answers.update(|a| a.set(at, choice_of(row)));
                        });
                        view! { <OptionField at=at label=label choices=choices selected=selected on_pick=on_pick /> }
                    })
                    .collect_view();
                view! {
                    <h2>{said(&asked.title)}</h2>
                    {notes}
                    <div class="ambre-options-fields">{questions}</div>
                }
            })
        })
    };
    view! {
        <Dialog
            open=open
            class={ambre_core::StaticKey::<ambre_core::CssClasses>::new("ambre-options")}
            on_close=Callback::new(move |()| drop_ask())
        >
            {body}
            <div class="ambre-dialog-actions">
                <button r#type="button" class="ambre-options-cancel" on:click=move |_| drop_ask()>
                    {crate::commands::tr!("Cancel")}
                </button>
                <button r#type="button" class="ambre-options-export ambre-btn-primary" on:click=export>
                    {crate::commands::tr!("Export")}
                </button>
            </div>
        </Dialog>
    }
}

/// One question: its label before the list of its choices.
#[component]
fn OptionField(
    at: Pos<Questions>,
    label: ambre_commands::TitleWords,
    choices: Vec<ChoiceView>,
    selected: Signal<Option<Pos<ChoiceRow>>>,
    on_pick: Callback<Pos<ChoiceRow>>,
) -> impl IntoView {
    let label = label.pick(&crate::language()).into_string();
    view! {
        <div class="ambre-options-field" data-question=at.get()>
            <span class="ambre-options-label">{label.clone()}</span>
            <Select label=label choices=choices selected=selected on_pick=on_pick />
        </div>
    }
}

/// The row of a [`Select`] that shows `choice`. The list holds the choices
/// of one question in their order, so the two axes count from one place.
fn row_of(choice: Pos<Choices>, rows: Len<ChoiceRow>) -> Option<Pos<ChoiceRow>> {
    rows.span()
        .into_iter()
        .find(|row| row.as_axis::<Choices>() == choice)
}

/// The choice a pick of `row` of a [`Select`] names.
fn choice_of(row: Pos<ChoiceRow>) -> Pos<Choices> {
    row.as_axis()
}
