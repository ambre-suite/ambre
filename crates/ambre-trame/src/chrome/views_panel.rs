// ambre-trame/src/chrome/views_panel.rs
// ============================================================================
// The filter views of the sheet's context panel, wasm-only
// (`features/ambre-spec-trame-shared-filter.md` section 4).
//
// The section draws `ui::view_form_state` and decides nothing.
// ============================================================================

use ambre_chrome::{Field, For, IconButton, IconLook, WriterOnly};
use ambre_core::Id;
use ambre_core::id::FilterView;
use leptos::prelude::*;

use super::data_panel::DataSignals;
use super::panel::reach;
use crate::message::TrameCommand;
use crate::ui::data_tools::ViewOpen;
use crate::ui::panel;
use crate::ui::view_form_state::{Msg, Refused, Row, State};

/// The filter views of the sheet, under the sort and filter commands
/// (`TRAME-UI-241`). Each line opens or leaves its view, and a user who writes
/// renames or deletes it (`TRAME-UI-321`). A name field saves what the sheet
/// shows (`TRAME-UI-238`).
pub fn filter_views(data: DataSignals, on_data: Callback<TrameCommand>) -> AnyView {
    let form = RwSignal::new(State::default());
    let send = Callback::new(move |msg: Msg| {
        if let Some(Some(command)) = form.try_update(|form| form.update(msg)) {
            on_data.run(command);
        }
    });
    Effect::new(move |_| send.run(Msg::Listed(data.views.get())));
    let rows = Memo::new(move |_| form.with(State::rows));
    view! {
        <div class="ambre-trame-views" data-reach=reach(panel::FILTER_VIEWS)>
            <For
                each=move || rows.get()
                key=Row::clone
                children=move |row| match row {
                    Row::Line { id, name, open } => line_view(id, name, open, send).into_any(),
                    Row::Rename => rename_view(form, send).into_any(),
                }
            />
            <WriterOnly>
                <Field label=ambre_commands::tr!("New view")>
                    <input
                        class="ambre-kit-text"
                        type="text"
                        aria-label=ambre_commands::tr!("Name of the view")
                        placeholder=ambre_commands::tr!("Name, then Enter")
                        prop:value=move || form.with(|s| s.new_name().to_owned())
                        on:input=move |ev| send.run(Msg::NewNameTyped(event_target_value(&ev)))
                        on:keydown=move |ev: web_sys::KeyboardEvent| {
                            if ambre_chrome::typed_key(&ev) == "Enter" {
                                ev.prevent_default();
                                send.run(Msg::NewSaved);
                            }
                        }
                    />
                </Field>
            </WriterOnly>
        </div>
    }
    .into_any()
}

/// One saved view: its name, the eye that opens or leaves it, and the two
/// buttons of a user who writes.
fn line_view(
    id: Id<FilterView>,
    name: String,
    open: ViewOpen,
    send: Callback<Msg>,
) -> impl IntoView {
    let (icon, label) = match open {
        ViewOpen::Open => (icondata::LuEyeOff, ambre_commands::tr!("Close the view")),
        ViewOpen::Closed => (icondata::LuEye, ambre_commands::tr!("Open the view")),
    };
    let (renamed, gone) = (id.clone(), id.clone());
    view! {
        <div class="ambre-trame-rule" data-open=(open == ViewOpen::Open).to_string()>
            <span>{name}</span>
            <IconButton
                look=IconLook::Ghost
                icon=icon
                label=label
                on_press=Callback::new(move |()| send.run(Msg::ShowPressed(id.clone())))
                class="ambre-trame-rule-act"
            />
            <WriterOnly>
                {
                    let (renamed, gone) = (renamed.clone(), gone.clone());
                    view! {
                        <IconButton
                            look=IconLook::Ghost
                            icon=icondata::LuPencil
                            label=ambre_commands::tr!("Rename the view")
                            on_press=Callback::new(move |()| send.run(Msg::RenamePressed(renamed.clone())))
                            class="ambre-trame-rule-act"
                        />
                        <IconButton
                            look=IconLook::Ghost
                            icon=icondata::LuTrash2
                            label=ambre_commands::tr!("Delete the view")
                            on_press=Callback::new(move |()| send.run(Msg::DeletePressed(gone.clone())))
                            class="ambre-trame-rule-act"
                        />
                    }
                }
            </WriterOnly>
        </div>
    }
}

/// The field that renames a view. Enter saves, and Escape gives up.
fn rename_view(form: RwSignal<State>, send: Callback<Msg>) -> impl IntoView {
    let refused = Memo::new(move |_| form.with(|s| s.renamed().map_or(Refused::No, |d| d.refused)));
    let node = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if let Some(field) = node.get() {
            let _ = field.focus();
            field.select();
        }
    });
    let words = move || match refused.get() {
        Refused::No => None,
        Refused::Blank => Some(ambre_commands::tr!("Give the view a name.")),
        Refused::Gone => Some(ambre_commands::tr!("Somebody deleted this view.")),
    };
    view! {
        <WriterOnly>
            <div class="ambre-trame-rule">
                <input
                    class="ambre-kit-text"
                    type="text"
                    node_ref=node
                    aria-label=ambre_commands::tr!("New name of the view")
                    aria-invalid=move || (refused.get() != Refused::No).to_string()
                    prop:value=move || form.with(|s| s.renamed().map(|d| d.name.clone()).unwrap_or_default())
                    on:input=move |ev| send.run(Msg::NameTyped(event_target_value(&ev)))
                    on:keydown=move |ev: web_sys::KeyboardEvent| {
                        let msg = match ambre_chrome::typed_key(&ev).as_str() {
                            "Enter" => Msg::RenameSaved,
                            "Escape" => Msg::RenameCancelled,
                            _ => return,
                        };
                        ev.prevent_default();
                        ev.stop_propagation();
                        send.run(msg);
                    }
                />
                <IconButton
                    look=IconLook::Ghost
                    icon=icondata::LuCheck
                    label=ambre_commands::tr!("Save the name of the view")
                    on_press=Callback::new(move |()| send.run(Msg::RenameSaved))
                    class="ambre-trame-rule-act"
                />
                <IconButton
                    look=IconLook::Ghost
                    icon=icondata::LuX
                    label=ambre_commands::tr!("Cancel")
                    on_press=Callback::new(move |()| send.run(Msg::RenameCancelled))
                    class="ambre-trame-rule-act"
                />
            </div>
            {move || words().map(|words| view! {
                <p class="ambre-trame-protect-note" role="alert">{words}</p>
            })}
        </WriterOnly>
    }
}
