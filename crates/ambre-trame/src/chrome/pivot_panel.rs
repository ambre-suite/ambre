// ambre-trame/src/chrome/pivot_panel.rs
// ============================================================================
// The pivot table section of the sheet's context panel, wasm-only
// (`features/ambre-spec-trame-pivot-tables.md` section 4).
//
// The section draws `ui::pivot_form_state` and decides nothing. The relay
// feeds the same state, since the answers of the Logic thread come whether
// the section shows or not.
// ============================================================================

use ambre_chrome::commands::Reach;
use ambre_chrome::{
    Availability, ChoiceRow, ChoiceView, Field, For, IconButton, IconLook, Select, Switch,
};
use ambre_core::Id;
use ambre_core::id::{PivotColumn, PivotValue, Sheet};
use ambre_core::index::Pos;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast as _;

use super::data_panel::DataSignals;
use super::panel::{property, reach};
use crate::message::{
    LabelKept, PivotArea, PivotBlocker, PivotColumnView, PivotField, PivotFigure, PivotPart,
    PivotShare, PivotStanding, PivotTotals, SheetTab, SourceGrows, TrameCommand,
};
use crate::ui::chart_panel::Named;
use crate::ui::data_forms::a1;
use crate::ui::panel::{self, PanelSelection};
use crate::ui::pivot_form_state::{Msg, Place, Refused, State, TypedSource, Way};
use crate::ui::pivot_words::{is_bare, left_out, orders, stopped};

impl DataSignals {
    /// Every sheet of the workbook, the hidden ones last.
    fn every_sheet(self) -> Vec<SheetTab> {
        let mut all = self.sheets.get();
        self.hidden_sheets
            .with(|hidden| all.extend_from_slice(hidden));
        all
    }

    /// Hand `msg` to the section, and keep what it asks for until
    /// [`follow`] sends it.
    pub(super) fn tell_pivot(&self, msg: Msg) {
        let sheets = untrack(|| self.every_sheet());
        let asks = self.pivot.try_update(|state| state.update(msg, &sheets));
        if let Some(asks) = asks.filter(|asks| !asks.is_empty()) {
            self.pivot_asks.update(|held| held.extend(asks));
        }
    }
}

/// Follow the active cell, and send what the section asks for.
pub(super) fn follow(
    data: DataSignals,
    selection: RwSignal<PanelSelection>,
    sheet: RwSignal<Id<Sheet>>,
    on_data: Callback<TrameCommand>,
) {
    let active = Memo::new(move |_| (sheet.get(), selection.with(|held| held.active)));
    Effect::new(move |_| {
        let (sheet, cell) = active.get();
        data.tell_pivot(Msg::Selected(sheet, cell));
    });
    Effect::new(move |_| {
        if data.pivot_asks.with(Vec::is_empty) {
            return;
        }
        let asks = data
            .pivot_asks
            .try_update_untracked(std::mem::take)
            .unwrap_or_default();
        for ask in asks {
            on_data.run(ask);
        }
    });
}

/// The state of the section, and the way a press reaches it.
#[derive(Clone, Copy)]
struct Wires {
    state: RwSignal<State>,
    sheets: Signal<Vec<SheetTab>>,
    send: Callback<Msg>,
}

impl Wires {
    /// What `of` reads of the state, told again only when it changes.
    fn read<T: PartialEq + Send + Sync + 'static>(
        self,
        of: impl Fn(&State) -> T + Send + Sync + 'static,
    ) -> Memo<T> {
        Memo::new(move |_| self.state.with(&of))
    }

    /// [`read`](Self::read), for a text that names a sheet.
    fn read_named<T: PartialEq + Send + Sync + 'static>(
        self,
        of: impl Fn(&State, &[SheetTab]) -> T + Send + Sync + 'static,
    ) -> Memo<T> {
        Memo::new(move |_| {
            let sheets = self.sheets.get();
            self.state.with(|state| of(state, &sheets))
        })
    }

    /// A press that sends the message `of` makes.
    fn press(self, of: impl Fn() -> Msg + Send + Sync + 'static) -> Callback<()> {
        Callback::new(move |()| self.send.run(of()))
    }
}

/// The body of the section: the table being made, or the one under the active
/// cell.
pub(super) fn pivot_section(data: DataSignals) -> AnyView {
    let root = NodeRef::<leptos::html::Div>::new();
    // A list built again drops the focus, so the control of the same name
    // takes it back.
    let pressed = StoredValue::new(None::<String>);
    let send = Callback::new(move |msg: Msg| {
        pressed.set_value(
            document()
                .active_element()
                .and_then(|held| held.get_attribute("aria-label")),
        );
        data.tell_pivot(msg);
    });
    let wires = Wires {
        state: data.pivot,
        sheets: Signal::derive(move || data.every_sheet()),
        send,
    };
    Effect::new(move |_| {
        data.pivot.track();
        request_animation_frame(move || refocus(root, pressed));
    });
    let making = wires.read(|state| state.draft().is_some());
    view! {
        <div class="ambre-trame-form ambre-trame-pivot" node_ref=root data-reach=reach(panel::PIVOT_SETTINGS)>
            {move || if making.get() { draft_view(wires) } else { table_view(wires) }}
        </div>
    }
    .into_any()
}

/// Give the focus back to the control the user pressed, when the page lost it.
/// It runs a frame later, so the section may be gone.
fn refocus(root: NodeRef<leptos::html::Div>, pressed: StoredValue<Option<String>>) {
    let lost = document()
        .active_element()
        .is_none_or(|held| held.tag_name() == "BODY");
    let name = pressed.try_update_value(Option::take).flatten();
    let (Some(name), Some(root), true) = (name, root.try_get_untracked().flatten(), lost) else {
        return;
    };
    let Ok(controls) = root.query_selector_all("[aria-label]") else {
        return;
    };
    let same = (0..controls.length())
        .filter_map(|at| controls.item(at)?.dyn_into::<web_sys::HtmlElement>().ok())
        .find(|held| held.get_attribute("aria-label").as_ref() == Some(&name));
    if let Some(control) = same {
        let _ = control.focus();
    }
}

/// The field of the source, for the table being made and for the open one.
fn source_field(wires: Wires, typed: Memo<TypedSource>) -> impl IntoView {
    let unread = move || typed.with(|typed| typed.refused == Refused::Source);
    view! {
        <Field label=ambre_commands::tr!("Source")>
            <input
                class="ambre-kit-text"
                type="text"
                aria-label=ambre_commands::tr!("Source")
                aria-invalid=move || unread().to_string()
                prop:value=move || typed.with(|typed| typed.text.clone())
                on:input=move |ev| wires.send.run(Msg::SourceTyped(event_target_value(&ev)))
                on:change=move |_| wires.send.run(Msg::SourceLeft)
            />
        </Field>
        <Show when=unread>
            <p class="ambre-trame-protect-note" role="alert">
                {ambre_commands::tr!("These cells do not exist. Write them as Orders!A1:F13.")}
            </p>
        </Show>
    }
}

/// The table being made: its source, its place, and the press that makes it.
fn draft_view(wires: Wires) -> AnyView {
    let typed = wires.read(|state| {
        let draft = state.draft();
        TypedSource {
            text: draft.map(|draft| draft.source.clone()).unwrap_or_default(),
            refused: draft.map_or(Refused::No, |draft| draft.refused),
        }
    });
    let place = wires.read(|state| state.draft().map(|draft| draft.place));
    let cell = wires.read(|state| state.draft().map(|draft| draft.cell.clone()));
    let unread = move || typed.with(|typed| typed.refused == Refused::Cell);
    let grows = wires.read_named(|state, sheets| state.grows(sheets) == SourceGrows::Under);
    let choice = move |this: Place, name: &'static str| {
        view! {
            <label class="ambre-trame-protect-who">
                <input
                    type="radio"
                    name="ambre-trame-pivot-place"
                    prop:checked=move || place.get() == Some(this)
                    on:change=move |_| wires.send.run(Msg::PlacePicked(this))
                />
                <span>{name}</span>
            </label>
        }
    };
    view! {
        {source_field(wires, typed)}
        <p class="ambre-trame-protect-note">
            {move || if grows.get() {
                ambre_commands::tr!("Taken from the filled cells around yours. Its first row names the columns. A row typed just under it counts too.")
            } else {
                ambre_commands::tr!("Its first row names the columns. The table reads these cells alone.")
            }}
        </p>
        {choice(Place::NewSheet, ambre_commands::tr!("On a new sheet"))}
        {choice(Place::Cell, ambre_commands::tr!("At a cell"))}
        <Show when=move || place.get() == Some(Place::Cell)>
            <input
                class="ambre-kit-text"
                type="text"
                aria-label=ambre_commands::tr!("Cell")
                aria-invalid=move || unread().to_string()
                prop:value=move || cell.get().unwrap_or_default()
                on:input=move |ev| wires.send.run(Msg::CellTyped(event_target_value(&ev)))
            />
        </Show>
        <Show when=unread>
            <p class="ambre-trame-protect-note" role="alert">
                {ambre_commands::tr!("This cell does not exist. Write it as H1.")}
            </p>
        </Show>
        <div class="ambre-trame-pivot-ends">
            {text_button(ambre_commands::tr!("Create"), "ambre-btn-primary", wires.press(|| Msg::CreatePressed))}
            {text_button(ambre_commands::tr!("Cancel"), "ambre-btn-secondary", wires.press(|| Msg::CancelPressed))}
        </div>
    }
    .into_any()
}

fn text_button(name: impl Into<String>, class: &'static str, on_press: Callback<()>) -> AnyView {
    view! {
        <button type="button" class=class on:click=move |_| on_press.run(())>{name.into()}</button>
    }
    .into_any()
}

/// The open table: its source, what stops it, its areas, its totals.
fn table_view(wires: Wires) -> AnyView {
    let standing = wires.read(|state| state.table().map(|table| table.standing));
    let unread = wires.read_named(State::unread);
    let bare = wires.read(|state| state.table().is_some_and(is_bare));
    let shown = wires.read(|state| {
        state
            .table()
            .is_some_and(|table| table.totals == PivotTotals::Shown)
    });
    let blocking = move || match standing.get() {
        Some(PivotStanding::Blocked {
            at,
            by: PivotBlocker::FilledCell,
            ..
        }) => Some(at),
        _ => None,
    };
    view! {
        {source_field(wires, wires.read_named(State::source))}
        {move || standing.get().and_then(stopped).map(|words| view! {
            <p class="ambre-trame-pivot-warn" role="status">{words}</p>
        })}
        {move || blocking().map(|at| text_button(
            ambre_commands::trf!("Empty {cell}", cell = a1(crate::message::CellRect::cell(at))),
            "ambre-btn-secondary",
            wires.press(|| Msg::EmptyPressed),
        ))}
        {move || unread.get().map(|(cell, more)| view! {
            <p class="ambre-trame-pivot-warn" role="status">{left_out(&cell, more)}</p>
        })}
        <Show when=move || bare.get()>
            <p class="ambre-trame-pivot-warn">
                {ambre_commands::tr!("Start with a column under Rows, then one under Values.")}
            </p>
        </Show>
        {fields_area(wires, PivotArea::Rows, ambre_commands::tr!(ctxt = "pivot", "Rows"))}
        {fields_area(wires, PivotArea::Columns, ambre_commands::tr!(ctxt = "pivot", "Columns"))}
        {values_area(wires)}
        {filters_area(wires)}
        {property(panel::PIVOT_TOTALS).map(|property| view! {
            <Switch
                property=property
                on=Signal::derive(move || shown.get())
                on_turn=Callback::new(move |_| wires.send.run(Msg::TotalsToggled))
            />
        })}
        {text_button(
            ambre_commands::tr!("Delete the pivot table"),
            "ambre-btn-secondary",
            wires.press(|| Msg::DeletePressed),
        )}
    }
    .into_any()
}

/// The list that adds a column of the source to an area.
fn add_list(
    area: &'static str,
    columns: Memo<Vec<PivotColumnView>>,
    add: impl Fn(Id<PivotColumn>) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    move || {
        let columns = columns.get();
        (!columns.is_empty()).then(|| {
            let choices = columns
                .iter()
                .map(|column| ChoiceView::text(column.title.clone()))
                .collect();
            view! {
                <Select
                    label=ambre_commands::trf!("Add a column to {area}", area = area)
                    choices=choices
                    selected=Signal::stored(None::<Pos<ChoiceRow>>)
                    placeholder=Signal::stored(ambre_commands::tr!("Add a column of the source").to_owned())
                    on_pick=Callback::new(move |at: Pos<ChoiceRow>| {
                        if let Some(column) = at.to_index().and_then(|at| columns.get(at)) {
                            add(column.id.clone());
                        }
                    })
                    reach=Reach::Property(panel::PIVOT_SETTINGS)
                />
            }
        })
    }
}

/// A list over the values of one setting.
fn setting<T: Copy + PartialEq + Send + Sync + 'static>(
    name: String,
    choices: Vec<(T, &'static str)>,
    held: Signal<Option<T>>,
    write: impl Fn(T) + Send + Sync + 'static,
) -> impl IntoView {
    let views = choices
        .iter()
        .map(|(_, name)| ChoiceView::text(*name))
        .collect();
    let values: Vec<T> = choices.into_iter().map(|(value, _)| value).collect();
    let places = values.clone();
    view! {
        <Select
            label=name
            choices=views
            selected=Signal::derive(move || {
                let held = held.get()?;
                places.iter().position(|value| *value == held).map(Pos::from_usize)
            })
            on_pick=Callback::new(move |at: Pos<ChoiceRow>| {
                if let Some(value) = at.to_index().and_then(|at| values.get(at)) {
                    write(*value);
                }
            })
            reach=Reach::Property(panel::PIVOT_SETTINGS)
        />
    }
}

/// The head of one entry: its name, its two arrows, and its way out.
fn entry_head(
    name: String,
    ends: Memo<Ends>,
    moved: impl Fn(Way) + Copy + Send + Sync + 'static,
    remove: Callback<()>,
) -> impl IntoView {
    let can = move |end: fn(Ends) -> bool| {
        Signal::derive(move || {
            if end(ends.get()) {
                Availability::Disabled
            } else {
                Availability::Enabled
            }
        })
    };
    view! {
        <div class="ambre-trame-rule">
            <span title=name.clone()><strong>{name.clone()}</strong></span>
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuArrowUp
                label=ambre_commands::trf!("Move {name} up", name = &name)
                availability=can(|ends| matches!(ends, Ends::First | Ends::Alone))
                on_press=Callback::new(move |()| moved(Way::Up))
                class="ambre-trame-rule-act"
            />
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuArrowDown
                label=ambre_commands::trf!("Move {name} down", name = &name)
                availability=can(|ends| matches!(ends, Ends::Last | Ends::Alone))
                on_press=Callback::new(move |()| moved(Way::Down))
                class="ambre-trame-rule-act"
            />
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuX
                label=ambre_commands::trf!("Remove {name}", name = &name)
                on_press=remove
                class="ambre-trame-rule-act"
            />
        </div>
    }
}

/// Where an entry stands in its list.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ends {
    Alone,
    First,
    Between,
    Last,
}

impl Ends {
    fn of<T: PartialEq>(list: &[T], entry: &T) -> Self {
        match (list.first() == Some(entry), list.last() == Some(entry)) {
            (true, true) => Self::Alone,
            (true, false) => Self::First,
            (false, true) => Self::Last,
            (false, false) => Self::Between,
        }
    }
}

/// The title of a column, empty once its line is gone.
fn title_of(wires: Wires, column: &Id<PivotColumn>) -> String {
    wires.state.with_untracked(|state| {
        state
            .column(column)
            .map(|column| column.title.clone())
            .unwrap_or_default()
    })
}

/// The fields of the rows or of the columns.
fn fields_area(wires: Wires, area: PivotArea, title: &'static str) -> impl IntoView {
    let fields = wires.read(move |state| {
        let fields = state.fields(area).iter();
        fields
            .map(|held| {
                let title = state.column(&held.field.column).map(|c| c.title.clone());
                (held.field.clone(), title)
            })
            .collect::<Vec<_>>()
    });
    view! {
        <h4 class="ambre-trame-pivot-area">{title}</h4>
        <For
            each=move || fields.get()
            key=|entry| entry.clone()
            children=move |(field, title)| field_view(wires, area, field, title.unwrap_or_default())
        />
        {add_list(title, wires.read(State::free_columns), move |column| {
            wires.send.run(Msg::FieldAdded(area, column));
        })}
    }
}

fn field_view(wires: Wires, area: PivotArea, field: PivotField, title: String) -> impl IntoView {
    let field = StoredValue::new(field);
    let ends = wires.read(move |state| {
        let list: Vec<&PivotField> = state.fields(area).iter().map(|held| &held.field).collect();
        field.with_value(|field| Ends::of(&list, &field))
    });
    let order = wires.read(move |state| {
        field.with_value(|field| {
            let mut fields = state.fields(area).iter();
            fields
                .find(|held| held.field == *field)
                .map(|held| held.order)
        })
    });
    let holds = field.with_value(|field| {
        wires
            .state
            .with_untracked(|state| state.column(&field.column).map(|column| column.holds))
    });
    let parts = wires.read(move |state| field.with_value(|field| state.parts(field)));
    let now = field.with_value(|field| field.part);
    let by = title.clone();
    view! {
        <div class="ambre-trame-pivot-entry">
            {entry_head(
                title.clone(),
                ends,
                move |way| wires.send.run(Msg::FieldMoved(field.get_value(), way)),
                wires.press(move || Msg::FieldRemoved(field.get_value())),
            )}
            {move || {
                let parts = parts.get();
                (!parts.is_empty()).then(|| setting(
                    ambre_commands::trf!("Group {name} by", name = &by),
                    parts.into_iter().map(|part| (part, part.name())).collect(),
                    Signal::stored(Some(now)),
                    move |part: PivotPart| wires.send.run(Msg::PartPicked(field.get_value(), part)),
                ))
            }}
            {holds.map(|holds| setting(
                ambre_commands::trf!("Order of {name}", name = &title),
                orders(holds).into(),
                order.into(),
                move |order| wires.send.run(Msg::OrderPicked(field.get_value(), order)),
            ))}
        </div>
    }
}

/// The figures of the table.
fn values_area(wires: Wires) -> impl IntoView {
    let values = wires.read(|state| {
        let table = state.table();
        let values = table.into_iter().flat_map(|table| &table.values);
        values
            .map(|held| (held.id.clone(), held.column.clone()))
            .collect::<Vec<_>>()
    });
    let title = ambre_commands::tr!(ctxt = "pivot", "Values");
    view! {
        <h4 class="ambre-trame-pivot-area">{title}</h4>
        <For
            each=move || values.get()
            key=|(id, _)| id.clone()
            children=move |(id, column)| value_view(wires, id, title_of(wires, &column))
        />
        {add_list(title, wires.read(|state| state.columns().to_vec()), move |column| {
            wires.send.run(Msg::ValueAdded(column));
        })}
    }
}

fn value_view(wires: Wires, id: Id<PivotValue>, title: String) -> impl IntoView {
    let id = StoredValue::new(id);
    let ends = wires.read(move |state| {
        let list: Vec<&Id<PivotValue>> = state
            .table()
            .into_iter()
            .flat_map(|table| table.values.iter().map(|held| &held.id))
            .collect();
        id.with_value(|id| Ends::of(&list, &id))
    });
    let held = wires.read(move |state| {
        let mut values = state.table()?.values.iter();
        let held = id.with_value(|id| values.find(|held| held.id == *id))?;
        Some((held.figure, held.share))
    });
    view! {
        <div class="ambre-trame-pivot-entry">
            {entry_head(
                title.clone(),
                ends,
                move |way| wires.send.run(Msg::ValueMoved(id.get_value(), way)),
                wires.press(move || Msg::ValueRemoved(id.get_value())),
            )}
            {setting(
                ambre_commands::trf!("Figure of {name}", name = &title),
                PivotFigure::ALL.iter().map(|figure| (*figure, figure.name())).collect(),
                Signal::derive(move || held.get().map(|(figure, _)| figure)),
                move |figure| wires.send.run(Msg::FigurePicked(id.get_value(), figure)),
            )}
            <label class="ambre-trame-protect-who">
                <input
                    type="checkbox"
                    prop:checked=move || held.get().is_some_and(|(_, share)| share == PivotShare::OfTotal)
                    on:change=move |_| wires.send.run(Msg::ShareToggled(id.get_value()))
                />
                <span>{ambre_commands::tr!("As a share of the total")}</span>
            </label>
        </div>
    }
}

/// The columns with a filter, and the labels each one keeps.
fn filters_area(wires: Wires) -> impl IntoView {
    let title = ambre_commands::tr!(ctxt = "pivot", "Filters");
    let filters = wires.read(State::filters);
    view! {
        <h4 class="ambre-trame-pivot-area">{title}</h4>
        <For
            each=move || filters.get()
            key=Id::clone
            children=move |column| {
                let name = title_of(wires, &column);
                let (listed, shown) = (column.clone(), column.clone());
                let labels = wires.read(move |state| state.labels_of(&listed).to_vec());
                view! {
                    <div class="ambre-trame-pivot-entry">
                        <div class="ambre-trame-rule">
                            <span title=name.clone()><strong>{name.clone()}</strong></span>
                            <IconButton
                                look=IconLook::Ghost
                                icon=icondata::LuX
                                label=ambre_commands::trf!("Remove the filter on {name}", name = &name)
                                on_press=wires.press(move || Msg::FilterRemoved(column.clone()))
                                class="ambre-trame-rule-act"
                            />
                        </div>
                        <div class="ambre-trame-pivot-labels">
                            <For
                                each=move || labels.get()
                                key=|held| (held.label.clone(), held.text.clone(), held.kept)
                                children=move |held| {
                                    let (column, label) = (shown.clone(), held.label);
                                    view! {
                                        <label class="ambre-trame-protect-who">
                                            <input
                                                type="checkbox"
                                                aria-label=held.text.clone()
                                                prop:checked=held.kept == LabelKept::Kept
                                                on:change=move |_| wires.send.run(
                                                    Msg::LabelToggled(column.clone(), label.clone()),
                                                )
                                            />
                                            <span>{held.text}</span>
                                        </label>
                                    }
                                }
                            />
                        </div>
                    </div>
                }
            }
        />
        {add_list(title, wires.read(State::unfiltered), move |column| {
            wires.send.run(Msg::FilterAdded(column));
        })}
    }
}
