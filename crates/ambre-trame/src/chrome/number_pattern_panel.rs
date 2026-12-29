// ambre-trame/src/chrome/number_pattern_panel.rs
// ============================================================================
// The number pattern of the sheet's context panel, wasm-only
// (`features/ambre-spec-trame-number-formats.md` section 3).
//
// The form draws `ui::number_pattern_form_state` and decides nothing.
// ============================================================================

use ambre_chrome::{Availability, Field};
use leptos::prelude::*;

use super::data_panel::DataSignals;
use super::panel::reach;
use super::style::StyleState;
use crate::message::{
    CellFormat, CellPos, CellRect, PatternMarks, PatternRefusal, PatternShown, TrameCommand,
};
use crate::ui::data_forms::a1;
use crate::ui::number_pattern_form_state::{Msg, OwnForm, READY, State};
use crate::ui::panel;

/// The state of the form and its sink, made once for the panel: the section
/// that draws them is built again.
#[derive(Clone, Copy)]
pub(super) struct PatternForm {
    form: RwSignal<State>,
    marks: RwSignal<PatternMarks>,
    send: Callback<Msg>,
}

impl PatternForm {
    /// The form over the active cell of `style`. `moved` tracks the
    /// selection.
    pub(super) fn new(
        style: StyleState,
        moved: Signal<CellPos>,
        data: DataSignals,
        on_data: Callback<TrameCommand>,
    ) -> Self {
        let form = RwSignal::new(State::default());
        let send = Callback::new(move |msg: Msg| {
            if let Some(Some(command)) = form.try_update(|form| form.update(msg)) {
                on_data.run(command);
            }
        });
        let marks = style.marks;
        Effect::new(move |_| send.run(Msg::MarksShown(marks.get())));
        Effect::new(move |_| {
            moved.track();
            send.run(Msg::CellShown(style.format.get()));
        });
        Effect::new(move |_| {
            if let Some(answer) = data.pattern.get() {
                send.run(Msg::Tried(answer));
            }
        });
        Self { form, marks, send }
    }

    /// Whether the form shows under the list (`TRAME-UI-385`).
    pub(super) fn shows(self) -> OwnForm {
        self.form.with(State::shows)
    }

    /// Take the row the user chose in the list, `None` for the last one.
    pub(super) fn pick(self, family: Option<CellFormat>) {
        self.send
            .run(family.map_or(Msg::OwnPicked, Msg::FamilyPicked));
    }

    /// The form, while it shows.
    pub(super) fn view(self) -> impl IntoView {
        let open = Memo::new(move |_| self.shows());
        move || (open.get() == OwnForm::Shown).then(|| self.fields())
    }

    /// The ready patterns, the field, its result and the two buttons.
    fn fields(self) -> impl IntoView {
        let Self { form, marks, send } = self;
        let ready = READY
            .into_iter()
            .zip(ready_words())
            .map(|(pattern, words)| {
                view! {
                    <button
                        type="button"
                        class="ambre-btn-secondary"
                        data-reach=reach(panel::NUMBER_FORMAT)
                        title=move || marks.with(|marks| marks.shown(pattern))
                        on:click=move |_| send.run(Msg::ReadyPressed(pattern))
                    >
                        {words}
                    </button>
                }
            })
            .collect_view();
        let refused = Memo::new(move |_| {
            form.with(|s| matches!(s.result(), Some((_, PatternShown::Refused(_)))))
        });
        view! {
            <div class="ambre-trame-form">
                <Field label=ambre_commands::tr!("Your own pattern")>
                    <input
                        class="ambre-kit-text ambre-trame-pattern"
                        type="text"
                        spellcheck="false"
                        autocomplete="off"
                        aria-label=ambre_commands::tr!("Your own pattern")
                        aria-invalid=move || refused.get().to_string()
                        data-reach=reach(panel::NUMBER_FORMAT)
                        prop:value=move || form.with(State::pattern)
                        on:input=move |ev| send.run(Msg::Typed(event_target_value(&ev)))
                        on:keydown=move |ev| {
                            if ambre_chrome::typed_key(&ev) == "Enter" {
                                send.run(Msg::ApplyPressed);
                            }
                        }
                    />
                </Field>
            </div>
            <p class="ambre-trame-protect-note ambre-trame-pattern-result" role="status">
                {move || form.with(result_words)}
            </p>
            <div class="ambre-trame-pattern-row">{ready}</div>
            <div class="ambre-trame-pattern-row">
                <button
                    type="button"
                    class="ambre-btn-primary"
                    data-reach=reach(panel::NUMBER_FORMAT)
                    disabled=move || form.with(State::apply) == Availability::Disabled
                    on:click=move |_| send.run(Msg::ApplyPressed)
                >
                    {ambre_commands::tr!("Apply")}
                </button>
                <button
                    type="button"
                    class="ambre-btn-secondary"
                    data-reach=reach(panel::NUMBER_FORMAT)
                    on:click=move |_| send.run(Msg::GeneralPressed)
                >
                    {ambre_commands::tr!("General")}
                </button>
            </div>
        }
    }
}

/// The names of the ready patterns, in their order.
fn ready_words() -> [&'static str; READY.len()] {
    [
        ambre_commands::tr!("Two places"),
        ambre_commands::tr!("Percent"),
        ambre_commands::tr!("With a unit"),
        ambre_commands::tr!("Brackets below zero"),
        ambre_commands::tr!("Number of a file"),
    ]
}

/// The line under the field: what the active cell would show, or why the
/// pattern does not read.
fn result_words(form: &State) -> String {
    if form.pattern().trim().is_empty() {
        return ambre_commands::tr!("Type a pattern to see the result.").to_owned();
    }
    let Some((at, shown)) = form.result() else {
        return String::new();
    };
    let cell = a1(CellRect::cell(at));
    match shown {
        PatternShown::Number(text) => {
            ambre_commands::trf!("{cell} shows {text}", cell = &cell, text = text.as_str())
        }
        PatternShown::Word(text) => ambre_commands::trf!(
            "{cell} shows {text}. This cell holds text, so the pattern changes nothing.",
            cell = &cell,
            text = text.as_str()
        ),
        PatternShown::Nothing => ambre_commands::trf!("{cell} is empty.", cell = &cell),
        PatternShown::Refused(why) => match why {
            PatternRefusal::OpenQuote => {
                ambre_commands::tr!("A quote is open. Close the text with \".")
            }
            PatternRefusal::TooManyParts => {
                ambre_commands::tr!("At most three parts: above zero, below zero, zero.")
            }
            PatternRefusal::NoPlace => {
                ambre_commands::tr!("No digit in the pattern. Write 0 or # where the number goes.")
            }
        }
        .to_owned(),
    }
}
