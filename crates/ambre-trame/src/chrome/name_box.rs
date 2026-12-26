// ambre-trame/src/chrome/name_box.rs
// ============================================================================
// The box on the left of the formula bar, wasm-only. It reads the selection
// or its name, goes to a cell or a name, and names the selection
// (`features/ambre-spec-trame-named-ranges.md` section 4).
//
// The box draws `ui::name_box_form_state` and decides nothing.
// ============================================================================

use ambre_core::Flag as _;
use ambre_core::id::{Id, Sheet};
use leptos::prelude::*;

use crate::message::TrameCommand;
use crate::ui::name_box_form_state::{Around, Msg, Read, State, Writes};
use crate::ui::names::NameList;

/// The name box. `cell_ref` is the reference of the selection, such as
/// `B2:D5` (`TRAME-UI-091`). `on_leave` gives the focus back to the grid.
#[component]
pub fn NameBox(
    cell_ref: RwSignal<String>,
    names: RwSignal<NameList>,
    /// The sheet on screen, whose names the box reads.
    sheet: RwSignal<Id<Sheet>>,
    on_command: Callback<TrameCommand>,
    on_leave: Callback<()>,
) -> impl IntoView {
    let access = ambre_chrome::PageAccess::here();
    let state = RwSignal::new(State::default());
    let label = Memo::new(move |_| {
        names.with(|names| sheet.with(|sheet| cell_ref.with(|shown| names.label(sheet, shown))))
    });
    let unknown = move || state.with(|s| s.read() == Read::Unknown);
    let enter = move || {
        let around = Around {
            names: names.get_untracked(),
            selection: cell_ref.get_untracked(),
            writes: Writes::from_bool(access.writing() == ambre_chrome::Writing::Allowed),
        };
        if let Some(Some(command)) = state.try_update(|s| s.update(Msg::Entered(around))) {
            on_command.run(command);
            on_leave.run(());
        }
    };
    let leave = move || {
        state.update(|s| {
            s.update(Msg::Left);
        });
    };
    let press = move |ev: web_sys::KeyboardEvent| match ev.key().as_str() {
        "Enter" if !ev.is_composing() => {
            ev.prevent_default();
            enter();
        }
        "Escape" => {
            ev.prevent_default();
            leave();
            on_leave.run(());
        }
        _ => {}
    };
    let select =
        move |ev: web_sys::FocusEvent| event_target::<web_sys::HtmlInputElement>(&ev).select();
    let shown = move || state.with(|s| s.text(label.get()));
    let why = move || unknown().then(|| ambre_commands::tr!("No such cell or name."));
    view! {
        <input
            type="text"
            class="name-box"
            aria-label=ambre_commands::tr!("Cell or name")
            aria-invalid=move || unknown().to_string()
            title=why
            autocomplete="off"
            spellcheck="false"
            prop:value=shown
            on:focus=select
            on:input=move |ev| {
                state.update(|s| {
                    s.update(Msg::Typed(event_target_value(&ev)));
                });
            }
            on:blur=move |_| leave()
            on:keydown=press
        />
    }
}
