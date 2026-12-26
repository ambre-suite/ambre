// ambre-trame/src/chrome/names_panel.rs
// ============================================================================
// The names section of the sheet's context panel, wasm-only
// (`features/ambre-spec-trame-named-ranges.md` section 4).
//
// The section draws `ui::name_form_state` and decides nothing.
// ============================================================================

use ambre_chrome::{Field, For, IconButton, IconLook, WriterOnly};
use ambre_core::{Count, Validated};
use leptos::prelude::*;

use super::data_panel::DataSignals;
use super::panel::reach;
use crate::message::{DefinedName, Formulas, NameEntry, TrameCommand};
use crate::ui::data_forms::a1;
use crate::ui::name_form_state::{Draft, Msg, Open, Refused, State};
use crate::ui::panel;

/// Which part of the section stands under its lines. The fields are built
/// again on another part, never on a letter.
#[derive(Clone, PartialEq)]
enum Part {
    Add,
    Fields,
    Leaving(Validated<DefinedName>, Option<Count<Formulas>>),
}

/// The body of the section: one line per name of the workbook. The form of the
/// one being written follows, or the button that starts one.
pub fn names_section(data: DataSignals, on_data: Callback<TrameCommand>) -> AnyView {
    let form = RwSignal::new(State::default());
    let send = Callback::new(move |msg: Msg| {
        for command in form.try_update(|form| form.update(msg)).unwrap_or_default() {
            // The count told before this question answers another one.
            if matches!(command, TrameCommand::CountNameUses { .. }) {
                data.names.update(|names| names.uses = None);
            }
            on_data.run(command);
        }
    });
    let listed = Memo::new(move |_| data.names.get());
    Effect::new(move |_| send.run(Msg::Listed(listed.get())));
    let lines = Memo::new(move |_| form.with(State::lines));
    let part = Memo::new(move |_| {
        form.with(|s| match s.open() {
            Open::Nothing => Part::Add,
            Open::Draft(_) => Part::Fields,
            Open::Leaving(name, uses) => Part::Leaving(name.clone(), *uses),
        })
    });
    let selected = Memo::new(move |_| data.rules.with(|r| r.selection.map(a1)));
    view! {
        <For
            each=move || lines.get()
            key=|entry| (entry.name.clone(), entry.reference.clone())
            children=move |entry| line_view(entry, send)
        />
        <WriterOnly>
            {move || match part.get() {
                Part::Fields => fields(form, send),
                Part::Leaving(name, uses) => leaving(&name, uses, send),
                Part::Add => selected.get().map(|cells| {
                    let words = ambre_commands::trf!("Name {range}", range = &cells);
                    view! {
                        <button
                            type="button"
                            class="ambre-btn-secondary ambre-trame-protect-add"
                            data-reach=reach(panel::NAMES_LISTED)
                            on:click=move |_| send.run(Msg::AddPressed(cells.clone()))
                        >
                            {words}
                        </button>
                    }
                }).into_any(),
            }}
        </WriterOnly>
    }
    .into_any()
}

/// One name: the press that goes to its cells, then the two buttons of a user
/// who writes.
fn line_view(entry: NameEntry, send: Callback<Msg>) -> impl IntoView {
    let name = entry.name;
    let cells = match entry.place {
        Some(_) => entry.reference,
        None => ambre_commands::tr!("Its cells are gone").to_owned(),
    };
    let broken = entry.place.is_none();
    let (gone, edited, removed) = (name.clone(), name.clone(), name.clone());
    view! {
        <div class="ambre-trame-rule" data-reach=reach(panel::NAMES_LISTED)>
            <button
                type="button"
                class="ambre-trame-name-go"
                title=ambre_commands::tr!("Go to its cells")
                disabled=broken
                on:click=move |_| send.run(Msg::GoPressed(gone.clone()))
            >
                <strong>{name.as_str().to_owned()}</strong>
                <small>{cells}</small>
            </button>
            <WriterOnly>
                {
                    let (edited, removed) = (edited.clone(), removed.clone());
                    view! {
                        <IconButton
                            look=IconLook::Ghost
                            icon=icondata::LuPencil
                            label=ambre_commands::tr!("Change the name")
                            on_press=Callback::new(move |()| send.run(Msg::EditPressed(edited.clone())))
                            class="ambre-trame-rule-act"
                        />
                        <IconButton
                            look=IconLook::Ghost
                            icon=icondata::LuTrash2
                            label=ambre_commands::tr!("Delete the name")
                            on_press=Callback::new(move |()| send.run(Msg::DeletePressed(removed.clone())))
                            class="ambre-trame-rule-act"
                        />
                    }
                }
            </WriterOnly>
        </div>
    }
}

/// The question a delete asks once the formulas are counted
/// (`TRAME-UI-315`).
fn leaving(
    name: &Validated<DefinedName>,
    uses: Option<Count<Formulas>>,
    send: Callback<Msg>,
) -> AnyView {
    let Some(uses) = uses else {
        return ().into_any();
    };
    let words = ambre_commands::trn!(
        "{count} formula uses {name}, and will show an error.",
        "{count} formulas use {name}, and will show an error.",
        uses.get(),
        name = name.as_str()
    );
    view! {
        <p class="ambre-trame-protect-note" role="alert">{words}</p>
        <div class="ambre-trame-name-ask">
            <button
                type="button"
                class="ambre-btn-danger ambre-trame-protect-add"
                on:click=move |_| send.run(Msg::DeleteConfirmed)
            >
                {ambre_commands::tr!("Delete the name")}
            </button>
            <button
                type="button"
                class="ambre-btn-secondary ambre-trame-protect-add"
                on:click=move |_| send.run(Msg::CancelPressed)
            >
                {ambre_commands::tr!("Keep it")}
            </button>
        </div>
    }
    .into_any()
}

/// The words of a refusal, none while the form reads.
fn refusal(why: Refused) -> Option<&'static str> {
    match why {
        Refused::No => None,
        Refused::Name => Some(ambre_commands::tr!(
            "A name starts with a letter, holds no space, and is not a cell such as A1."
        )),
        Refused::Taken => Some(ambre_commands::tr!("Another range already has that name.")),
        Refused::Cells => Some(ambre_commands::tr!(
            "These cells do not exist. Write them as C2:C8."
        )),
    }
}

/// The form of the name being written.
fn fields(form: RwSignal<State>, send: Callback<Msg>) -> AnyView {
    let shown = move |read: fn(&Draft) -> &str| {
        form.with(|s| s.draft().map(|d| read(d).to_owned()).unwrap_or_default())
    };
    let refused = Memo::new(move |_| form.with(|s| s.draft().map_or(Refused::No, |d| d.refused)));
    let wrong_name = move || matches!(refused.get(), Refused::Name | Refused::Taken);
    let wrong_cells = move || refused.get() == Refused::Cells;
    view! {
        <Field label=ambre_commands::tr!("Name")>
            <input
                class="ambre-kit-text"
                type="text"
                aria-label=ambre_commands::tr!("Name")
                aria-invalid=move || wrong_name().to_string()
                prop:value=move || shown(|d| &d.name)
                on:input=move |ev| send.run(Msg::NameTyped(event_target_value(&ev)))
            />
        </Field>
        <Field label=ambre_commands::tr!("Cells")>
            <input
                class="ambre-kit-text"
                type="text"
                aria-label=ambre_commands::tr!("Cells")
                aria-invalid=move || wrong_cells().to_string()
                prop:value=move || shown(|d| &d.cells)
                on:input=move |ev| send.run(Msg::CellsTyped(event_target_value(&ev)))
            />
        </Field>
        {move || refusal(refused.get()).map(|words| view! {
            <p class="ambre-trame-protect-note" role="alert">{words}</p>
        })}
        <div class="ambre-trame-rule-actions">
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuCheck
                label=ambre_commands::tr!("Save the name")
                on_press=Callback::new(move |()| send.run(Msg::SavePressed))
            />
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuX
                label=ambre_commands::tr!("Cancel")
                on_press=Callback::new(move |()| send.run(Msg::CancelPressed))
            />
        </div>
    }
    .into_any()
}
