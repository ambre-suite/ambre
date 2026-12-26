// ambre-trame/src/chrome/protection_panel.rs
// ============================================================================
// The protection section of the sheet's context panel, wasm-only
// (`features/ambre-spec-trame-cell-editing.md` section 3).
//
// The section draws `ui::protection_form_state` and decides nothing.
// ============================================================================

use ambre_chrome::{Field, For, IconButton, IconLook, WriterOnly};
use leptos::prelude::*;

use super::data_panel::DataSignals;
use super::panel::reach;
use crate::message::{ProtectionHold, TrameCommand};
use crate::ui::data_forms::a1;
use crate::ui::panel;
use crate::ui::protection_form_state::{CellsRead, Draft, Line, Msg, State};

/// The body of the section: one line per protection of the sheet. The form of
/// the one being written follows, or the button that starts one.
pub fn protection_section(data: DataSignals, on_data: Callback<TrameCommand>) -> AnyView {
    let form = RwSignal::new(State::default());
    let send = Callback::new(move |msg: Msg| {
        if let Some(Some(write)) = form.try_update(|form| form.update(msg)) {
            on_data.run(TrameCommand::Protection(write));
        }
    });
    // The relay writes the rules at every event of the workbook, so the memo
    // lets through another sheet or another list alone.
    let listed = Memo::new(move |_| {
        data.rules
            .with(|r| (r.sheet_id.clone(), r.protections.clone()))
    });
    Effect::new(move |_| {
        let (sheet, protections) = listed.get();
        send.run(Msg::Listed(sheet, protections));
    });
    let lines = Memo::new(move |_| form.with(State::lines));
    // The fields are built again on another form, never on a letter.
    let writing = Memo::new(move |_| form.with(|s| s.draft().is_some()));
    let selected = move || data.rules.with(|r| r.selection);
    let add = Callback::new(move |()| {
        if let Some(range) = data.rules.with_untracked(|r| r.selection) {
            send.run(Msg::AddPressed(range));
        }
    });
    view! {
        <For each=move || lines.get() key=Line::clone children=move |line| line_view(line, send) />
        <WriterOnly>
            {move || if writing.get() {
                fields(form, send)
            } else {
                selected().map(|range| view! {
                    <button
                        type="button"
                        class="ambre-btn-secondary ambre-trame-protect-add"
                        data-reach=reach(panel::PROTECTIONS_LISTED)
                        on:click=move |_| add.run(())
                    >
                        {ambre_commands::trf!("Protect {range}", range = a1(range))}
                    </button>
                }).into_any()
            }}
        </WriterOnly>
        <p class="ambre-trame-protect-note">
            {ambre_commands::tr!("This guards against a mistake. It is no access right. To keep a person from writing, make them a reader.")}
        </p>
    }
    .into_any()
}

/// One protection: its cells, its reason, who writes, and the two buttons of
/// a user who may change it (`TRAME-FEAT-105`).
fn line_view(line: Line, send: Callback<Msg>) -> impl IntoView {
    let writes = ambre_commands::trf!("Writes: {names}", names = line.writers.join(", "));
    let (edited, removed) = (line.id.clone(), line.id);
    let edits = line.hold == ProtectionHold::Edits;
    view! {
        <div class="ambre-trame-rule" data-reach=reach(panel::PROTECTIONS_LISTED)>
            <span class="ambre-trame-protect-line">
                <strong>{line.cells}</strong>
                {(!line.reason.is_empty()).then(|| view! { <small>{line.reason}</small> })}
                {(!line.writers.is_empty()).then(|| view! { <small>{writes}</small> })}
            </span>
            <WriterOnly>
                {edits.then(|| {
                    let (edited, removed) = (edited.clone(), removed.clone());
                    view! {
                        <IconButton
                            look=IconLook::Ghost
                            icon=icondata::LuPencil
                            label=ambre_commands::tr!("Change the protection")
                            on_press=Callback::new(move |()| send.run(Msg::EditPressed(edited.clone())))
                            class="ambre-trame-rule-act"
                        />
                        <IconButton
                            look=IconLook::Ghost
                            icon=icondata::LuTrash2
                            label=ambre_commands::tr!("Remove the protection")
                            on_press=Callback::new(move |()| send.run(Msg::RemovePressed(removed.clone())))
                            class="ambre-trame-rule-act"
                        />
                    }
                })}
            </WriterOnly>
        </div>
    }
}

/// The form of the protection being written.
fn fields(form: RwSignal<State>, send: Callback<Msg>) -> AnyView {
    let shown =
        move |read: fn(&Draft) -> String| form.with(|s| s.draft().map(read).unwrap_or_default());
    let unread = move || {
        form.with(|s| {
            s.draft()
                .is_some_and(|d| d.cells_read == CellsRead::Unreadable)
        })
    };
    let candidates = Memo::new(move |_| form.with(State::candidates));
    view! {
        <Field label=ambre_commands::tr!("Cells")>
            <input
                class="ambre-kit-text"
                type="text"
                aria-label=ambre_commands::tr!("Cells")
                aria-invalid=move || unread().to_string()
                prop:value=move || shown(|d| d.cells.clone())
                on:input=move |ev| send.run(Msg::CellsTyped(event_target_value(&ev)))
            />
        </Field>
        {move || unread().then(|| view! {
            <p class="ambre-trame-protect-note" role="alert">
                {ambre_commands::tr!("These cells do not exist. Write them as C2:C8.")}
            </p>
        })}
        <Field label=ambre_commands::tr!("Reason")>
            <input
                class="ambre-kit-text"
                type="text"
                aria-label=ambre_commands::tr!("Reason, shown to the others")
                placeholder=ambre_commands::tr!("Shown to the others")
                prop:value=move || shown(|d| d.reason.clone())
                on:input=move |ev| send.run(Msg::ReasonTyped(event_target_value(&ev)))
            />
        </Field>
        <For
            each=move || candidates.get()
            key=|m| (m.user_id, m.name.clone())
            children=move |member| {
                let user = member.user_id;
                view! {
                    <label class="ambre-trame-protect-who">
                        <input
                            type="checkbox"
                            prop:checked=move || form.with(|s| s.draft().is_some_and(|d| d.allowed.contains(&user)))
                            on:change=move |_| send.run(Msg::MemberToggled(user))
                        />
                        <span>{ambre_commands::trf!("{name} may write too", name = member.name.as_str())}</span>
                    </label>
                }
            }
        />
        <div class="ambre-trame-rule-actions">
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuCheck
                label=ambre_commands::tr!("Save the protection")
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
