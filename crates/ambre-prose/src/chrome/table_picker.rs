//! The size picker of a new table
//! (`features/ambre-spec-prose-table-configuration.md section 4`, the size
//! picker).
//!
//! The table entry of the creation bar opens it as a list under the entry.
//! The slash item and the palette open the same body under the caret. A
//! pick hands the view one size, and the view sends the one command.

use ambre_bus::app::grid::{Col, Row};
use ambre_chrome::commands::Reach;
use ambre_chrome::{Availability, IconButton, Openness, Step, Stepper};
use ambre_core::index::Len;
use ambre_core::{CssClasses, StaticKey};
use leptos::html;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

use super::ProseSignals;
use crate::ui::commands::INSERT_TABLE;
use crate::ui::table_picker::{
    GRID_COLS, GRID_ROWS, NO_BLOCK_IN_A_BAND, NO_TABLE_IN_A_CELL, START_SIZE, TableBound,
    TablePick, TableRoom,
};

/// The classes of the table entry, as the creation bar draws an entry.
const ENTRY_CLASSES: StaticKey<CssClasses> = StaticKey::new("ambre-prose-table-entry");

/// A count a stepper shows, stepped by one and never under one.
fn stepped<A: ambre_core::index::Axis>(count: Len<A>, step: Step) -> Len<A> {
    Len::new(match step {
        Step::Down => count.get().saturating_sub(1).max(1),
        Step::Up => count.get().saturating_add(1),
    })
}

/// One stepper of the picker, over a count of rows or of columns
/// (`PROSE-UI-487`).
fn stepper<A: ambre_core::index::Axis + Send + Sync + 'static>(
    label: &'static str,
    count: RwSignal<Len<A>>,
) -> impl IntoView {
    view! {
        <Stepper
            label=label
            text=Signal::derive(move || Some(count.get().get().to_string()))
            unit=""
            on_step=Callback::new(move |step| count.update(|n| *n = stepped(*n, step)))
            on_text=Callback::new(move |text: String| {
                if let Ok(n) = text.trim().parse() {
                    count.set(Len::new(n));
                }
            })
        />
    }
}

/// The body of the picker: the grid of 10 by 8, the size it names, then
/// the two steppers and Insert (`PROSE-UI-485`, `PROSE-UI-487`). A size
/// past the bounds is named, and Insert writes nothing (`PROSE-FEAT-440`).
fn picker_body(signals: ProseSignals) -> impl IntoView {
    let shaded = RwSignal::new((0_u32, 0_u32));
    let rows = RwSignal::new(START_SIZE.0);
    let cols = RwSignal::new(START_SIZE.1);
    // The size Enter takes: the one the grid names, or the steppers'
    // (`PROSE-UI-501`).
    Effect::new(move |_| {
        let size = match shaded.get() {
            (0, _) => (rows.get(), cols.get()),
            (r, c) => (Len::new(r), Len::new(c)),
        };
        signals.picker_size.set(Some(size));
    });
    on_cleanup(move || signals.picker_size.set(None));
    let hand = move |r: u32, c: u32| {
        signals.table_pick.set(Some(TablePick::Size(
            Len::<Row>::new(r),
            Len::<Col>::new(c),
        )));
    };
    let cells = (1..=GRID_ROWS.get())
        .flat_map(|r| (1..=GRID_COLS.get()).map(move |c| (r, c)))
        .map(|(r, c)| {
            let lit = move || {
                let (sr, sc) = shaded.get();
                if r <= sr && c <= sc { "true" } else { "false" }
            };
            let label = format!("{r} x {c}");
            view! {
                <button
                    r#type="button"
                    class="ambre-prose-picker-cell"
                    role="gridcell"
                    aria-label=label
                    data-shaded=lit
                    on:mousedown=move |ev| ev.prevent_default()
                    on:pointerenter=move |_| shaded.set((r, c))
                    on:focus=move |_| shaded.set((r, c))
                    on:click=move |_| hand(r, c)
                ></button>
            }
        })
        .collect_view();
    let named = move || {
        let (r, c) = shaded.get();
        if r == 0 {
            String::new()
        } else {
            format!("{r} x {c}")
        }
    };
    let bound = move || {
        TableBound::of(rows.get(), cols.get())
            .map(|bound| ambre_commands::shown(&bound.words()).to_owned())
    };
    let insert = move || {
        signals.table_pick.set(Some(TablePick::Size(
            rows.get_untracked(),
            cols.get_untracked(),
        )));
    };
    // Enter in the field of a stepper takes the count typed, then the table.
    // Losing the focus is what makes a field hand its count.
    let enter = move |ev: leptos::ev::KeyboardEvent| {
        let field = ev
            .target()
            .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok());
        if ambre_chrome::typed_key(&ev) == "Enter"
            && let Some(field) = field
        {
            ev.prevent_default();
            let _ = field.blur();
            insert();
        }
    };
    view! {
        <div class="ambre-prose-table-picker" role="group" aria-label=ambre_commands::tr!("Table size")>
            <div
                class="ambre-prose-picker-grid"
                role="grid"
                on:pointerleave=move |_| shaded.set((0, 0))
            >
                {cells}
            </div>
            <div class="ambre-prose-picker-size" aria-live="polite">{named}</div>
            <div class="ambre-prose-picker-steppers" on:keydown=enter>
                {stepper(ambre_commands::tr!("Rows"), rows)}
                {stepper(ambre_commands::tr!("Columns"), cols)}
                <button
                    r#type="button"
                    class="ambre-action ambre-action-text ambre-prose-picker-insert"
                    on:mousedown=move |ev| ev.prevent_default()
                    on:click=move |_| insert()
                >
                    {ambre_commands::tr!("Insert")}
                </button>
            </div>
            <div class="ambre-prose-picker-bound" role="status">{bound}</div>
        </div>
    }
}

/// The table entry of the creation bar: an icon button that opens the
/// picker under it (`PROSE-UI-485`). With the caret in a cell it shows
/// disabled, its tooltip saying that a cell holds no table (`PROSE-UI-489`).
pub fn table_entry(signals: ProseSignals) -> ambre_chrome::CreationSlot {
    ambre_chrome::CreationSlot {
        command: INSERT_TABLE,
        view: ViewFn::from(move || {
            let open = RwSignal::new(Openness::Closed);
            let root = NodeRef::<html::Span>::new();
            ambre_chrome::close_outside(open, root);
            // A pick closes the list, as it closes the picker of the caret.
            Effect::new(move |_| {
                if signals.table_pick.with(Option::is_some) {
                    open.set(Openness::Closed);
                }
            });
            let allowed = move || signals.table_room.get() == TableRoom::Open;
            let label = Signal::derive(move || {
                let title =
                    ambre_chrome::commands::find(crate::ui::commands::COMMANDS, INSERT_TABLE)
                        .map(|c| c.title);
                match (allowed(), title) {
                    (true, Some(title)) => ambre_commands::shown(&title).to_owned(),
                    _ if signals.band.with(Option::is_some) => {
                        ambre_commands::shown(&NO_BLOCK_IN_A_BAND).to_owned()
                    }
                    _ => ambre_commands::shown(&NO_TABLE_IN_A_CELL).to_owned(),
                }
            });
            view! {
                <span class=ENTRY_CLASSES.as_str() node_ref=root>
                    <IconButton
                        icon=icondata::LuTable
                        label=label
                        expanded=Some(Signal::from(open))
                        availability=Signal::derive(move || {
                            if allowed() { Availability::Enabled } else { Availability::Disabled }
                        })
                        reach=Some(Reach::Command(INSERT_TABLE))
                        on_press=Callback::new(move |()| {
                            if allowed() {
                                open.update(|o| *o = o.toggled());
                            }
                        })
                    />
                    <ambre_chrome::Show when=move || open.get() == Openness::Open fallback=|| ()>
                        <div class="ambre-prose-table-list">{picker_body(signals)}</div>
                    </ambre_chrome::Show>
                </span>
            }
        }),
    }
}

/// The picker under the caret, which the slash item and the palette open
/// (`PROSE-UI-486`). It stays in the window, and is a sheet on a phone
/// (`PROSE-UI-756`). `None` draws nothing.
#[component]
pub fn ProseTablePicker(signals: ProseSignals) -> impl IntoView {
    move || {
        let at = signals.table_picker.get()?;
        let at = at.on_page(signals.canvas_origin.get());
        Some(view! {
            <div
                class="ambre-prose-table-float"
                style:left=format!("min({}px, 100vw - 320px)", at.x.get())
                style:top=format!("min({}px, 100dvh - 300px)", at.y.get() + 4.0)
                on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                    if ambre_chrome::typed_key(&ev) == "Escape" {
                        signals.table_pick.set(Some(TablePick::Close));
                    }
                }
            >
                {picker_body(signals)}
            </div>
        })
    }
}
