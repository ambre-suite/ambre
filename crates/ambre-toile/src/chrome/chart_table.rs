//! The table of values of a chart, wasm-only (`TOILE-UI-609`). Each cell is a
//! text field. Its decisions are those of `ui::chart_table_form_state`.

use ambre_chrome::commands::Reach;
use ambre_chrome::{For, IconButton, IconLook, Show, typed_key};
use ambre_core::id::{ChartLine, Id};
use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsCast as _;

use super::chart_panel::{Over, act};
use crate::message::{TableCell, TableSide};
use crate::ui::chart_panel::CHART_TABLE;
use crate::ui::chart_table_form_state::{Ask, Cut, Hidden, Msg, State};
use crate::ui::panel::PanelEdit;

/// What the cells read, and where a message goes.
#[derive(Clone, Copy)]
struct Table {
    over: Over,
    form: RwSignal<State>,
    body: NodeRef<html::Tbody>,
}

/// What a message made the table do.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Did {
    Nothing,
    Something,
}

impl Table {
    fn send(self, msg: Msg) -> Did {
        let asks = self.form.try_update(|form| form.update(msg));
        let asks = asks.unwrap_or_default();
        let did = if asks.is_empty() {
            Did::Nothing
        } else {
            Did::Something
        };
        for ask in asks {
            match ask {
                Ask::Write(chart, write) => {
                    let edit = PanelEdit::Chart(chart, write);
                    self.over.edits.update(|edits| edits.push(edit));
                }
                Ask::Go(cell) => self.go(&cell),
            }
        }
        did
    }

    /// Put the keys in the field of `cell`.
    fn go(self, cell: &TableCell) {
        let spot = self.form.with_untracked(|form| {
            let row = form.rows().iter().position(|row| *row == cell.row)?;
            let column = form.columns().iter().position(|one| *one == cell.column)?;
            Some((row + 1, column + 1))
        });
        let field = spot.and_then(|(row, column)| {
            let path = format!("tr:nth-child({row}) > td:nth-child({column}) > input");
            self.body.get_untracked()?.query_selector(&path).ok()?
        });
        if let Some(field) = field.and_then(|el| el.dyn_into::<web_sys::HtmlInputElement>().ok()) {
            let _ = field.focus();
            field.select();
        }
    }
}

/// The table of the selected chart.
pub(super) fn table(over: Over) -> AnyView {
    let form = RwSignal::new(State::default());
    let table = Table {
        over,
        form,
        body: NodeRef::new(),
    };
    Effect::new(move |_| {
        table.send(Msg::Listed(over.chart.get()));
    });
    let rows = Memo::new(move |_| form.with(State::rows));
    let columns = Memo::new(move |_| form.with(State::columns));
    let first = Memo::new(move |_| rows.with(|rows| rows.first().cloned()));
    let places = Memo::new(move |_| over.chart.with(|c| c.as_ref().map(|c| c.series_side())));
    let by_row = Memo::new(move |_| places.get() == Some(TableSide::Columns));
    let hidden = Memo::new(move |_| form.with(State::hidden) == Hidden::Yes);
    let cut = Memo::new(move |_| form.with(State::cut) == Cut::Yes);
    let row = move |row: Id<ChartLine>| {
        let id = StoredValue::new(row);
        let leaves = move || {
            by_row.get() && first.with(|first| id.with_value(|id| first.as_ref() != Some(id)))
        };
        view! {
            <tr>
                <For
                    each=move || columns.get()
                    key=|column| column.clone()
                    children=move |column| {
                        let at = TableCell { row: id.with_value(Clone::clone), column };
                        cell(table, at)
                    }
                />
                <Show when=leaves>
                    <td>
                        {remove(over, id, ambre_commands::tr!("Remove this row"))}
                    </td>
                </Show>
            </tr>
        }
        .into_any()
    };
    let column_out = move |column: Id<ChartLine>| {
        let id = StoredValue::new(column);
        let first =
            Memo::new(move |_| columns.with(|all| id.with_value(|id| all.first() == Some(id))));
        view! {
            <td>
                <Show when=move || !first.get()>
                    {remove(over, id, ambre_commands::tr!("Remove this column"))}
                </Show>
            </td>
        }
        .into_any()
    };
    view! {
        <div class="ambre-chart-table" data-reach=Reach::Property(CHART_TABLE).marker()>
            <table aria-label=ambre_commands::tr!("Values of the chart")>
                <tbody node_ref=table.body>
                    <For each=move || rows.get() key=|row| row.clone() children=row />
                </tbody>
                <Show when=move || !by_row.get()>
                    <tfoot>
                        <tr>
                            <For
                                each=move || columns.get()
                                key=|column| column.clone()
                                children=column_out
                            />
                        </tr>
                    </tfoot>
                </Show>
            </table>
        </div>
        <Show when=move || hidden.get()>
            {act(ambre_commands::tr!("Show more lines"), CHART_TABLE, move |()| {
                table.send(Msg::More);
            })}
        </Show>
        <Show when=move || cut.get()>
            <p class="ambre-chart-note" role="alert">
                {ambre_commands::tr!("The table of a chart is full. The rest of the cells was left out.")}
            </p>
        </Show>
    }
    .into_any()
}

/// The button that takes the line `id` out of the table.
fn remove(over: Over, id: StoredValue<Id<ChartLine>>, name: &'static str) -> impl IntoView {
    view! {
        <IconButton
            look=IconLook::Ghost
            icon=icondata::LuX
            label=name
            on_press=Callback::new(move |()| {
                id.with_value(|id| over.send(|chart| chart.without(id)));
            })
            class="ambre-chart-act"
        />
    }
}

/// The field of one cell.
fn cell(table: Table, at: TableCell) -> AnyView {
    let at = StoredValue::new(at);
    let form = table.form;
    let of = move |read: fn(&State, &TableCell) -> String| {
        Memo::new(move |_| form.with(|form| at.with_value(|at| read(form, at))))
    };
    let text = of(|form, at| form.text(at).to_owned());
    let name = of(|form, at| form.name(at).to_owned());
    let send = move |of: fn(TableCell) -> Msg| table.send(of(at.with_value(Clone::clone)));
    view! {
        <td>
            <input
                type="text"
                aria-label=move || name.get()
                prop:value=move || text.get()
                on:input=move |ev| {
                    let at = at.with_value(Clone::clone);
                    table.send(Msg::Typed(at, event_target_value(&ev)));
                }
                on:blur=move |_| {
                    send(Msg::Left);
                }
                on:keydown=move |ev| match typed_key(&ev).as_str() {
                    "Enter" => {
                        ev.prevent_default();
                        send(Msg::Entered);
                    }
                    "Escape" => {
                        ev.prevent_default();
                        table.send(Msg::Escaped);
                    }
                    _ => {}
                }
                on:paste=move |ev| {
                    let text = ev.clipboard_data().and_then(|data| data.get_data("text/plain").ok());
                    let at = at.with_value(Clone::clone);
                    if table.send(Msg::Pasted(at, text.unwrap_or_default())) == Did::Something {
                        ev.prevent_default();
                    }
                }
            />
        </td>
    }
    .into_any()
}
