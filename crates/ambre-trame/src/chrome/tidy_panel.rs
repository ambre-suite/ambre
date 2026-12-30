// ambre-trame/src/chrome/tidy_panel.rs
// ============================================================================
// The sections of the duplicate rows and of the split of a text, wasm-only
// (`features/ambre-spec-trame-tidy.md` section 4).
//
// Each one draws `ui::tidy_form_state` and decides nothing. The relay feeds
// the state, since the answers come from the Logic thread.
// ============================================================================

use ambre_chrome::commands::Reach;
use ambre_chrome::{ChoiceRow, ChoiceView, Field, Select};
use ambre_core::index::{Len, Pos};
use leptos::prelude::*;

use super::data_panel::DataSignals;
use super::panel::{label, reach};
use crate::message::{Col, Compared, HeaderRow, Separator, TidyTool, TrameCommand};
use crate::ui::panel;
use crate::ui::tidy_form_state::{Msg, State, Status, press_words, status_words};

impl DataSignals {
    /// Hand an answer of the Logic thread to the tools, which ask for nothing
    /// on one.
    pub(super) fn tell_tidy(&self, msg: Msg) {
        self.tidy.update(|state| drop(state.update(msg)));
    }
}

/// The way a press of a section reaches its state, and the sheet.
fn sink(data: DataSignals, on_data: Callback<TrameCommand>) -> Callback<Msg> {
    Callback::new(move |msg: Msg| {
        if let Some(Some(ask)) = data.tidy.try_update(|state| state.update(msg)) {
            on_data.run(ask.into());
        }
    })
}

/// The body of the section: the cells read, the choices, what a press does,
/// then the button. The sheet shows nothing more once the section goes.
fn tool_section(
    tool: TidyTool,
    data: DataSignals,
    send: Callback<Msg>,
    choices: AnyView,
) -> AnyView {
    on_cleanup(move || send.run(Msg::Left(tool)));
    let status = Memo::new(move |_| data.tidy.with(State::status));
    let idle = move || !matches!(status.get(), Status::Goes(_) | Status::Splits(_));
    let marker = match tool {
        TidyTool::Duplicates => panel::DUPLICATES_COMPARED,
        TidyTool::Split => panel::SPLIT_SEPARATOR,
    };
    view! {
        <div class="ambre-trame-form" data-reach=reach(marker)>
            <Field label=ambre_commands::tr!("Cells")>
                <span class="ambre-trame-applies">{move || data.tidy.with(State::cells)}</span>
            </Field>
            {choices}
            <p class="ambre-trame-protect-note" role="status">
                {move || status_words(&status.get())}
            </p>
            <div class="ambre-trame-form-actions">
                <button
                    type="button"
                    class="ambre-btn-primary"
                    disabled=idle
                    on:click=move |_| send.run(Msg::Pressed)
                >
                    {move || press_words(tool, &status.get())}
                </button>
            </div>
        </div>
    }
    .into_any()
}

/// The section of the duplicate rows: the title row, then the columns two
/// rows must agree in.
pub(super) fn duplicates_section(data: DataSignals, on_data: Callback<TrameCommand>) -> AnyView {
    let send = sink(data, on_data);
    let titled = move || {
        let header = data.tidy.with(|s| s.duplicates().map(|view| view.header));
        header.unwrap_or(HeaderRow::Present) == HeaderRow::Present
    };
    // The boxes are built again on other names, never on a press.
    let names = Memo::new(move |_| data.tidy.with(names));
    let compared = move |n: Len<Col>| {
        data.tidy.with(|s| {
            let view = s.duplicates();
            let column = view.and_then(|view| view.columns.get(n.to_usize()));
            column.is_some_and(|column| column.compared == Compared::Yes)
        })
    };
    let boxes = move || {
        let boxes = names.get().into_iter().enumerate().map(|(n, name)| {
            let n = Len::<Col>::of(n);
            view! {
                <label class="ambre-trame-protect-who">
                    <input
                        type="checkbox"
                        prop:checked=move || compared(n)
                        on:change=move |_| send.run(Msg::ColumnToggled(n))
                    />
                    <span>{name}</span>
                </label>
            }
        });
        boxes.collect_view()
    };
    let choices = view! {
        <label class="ambre-trame-protect-who">
            <input
                type="checkbox"
                prop:checked=titled
                on:change=move |_| send.run(Msg::TitleToggled)
            />
            <span>{ambre_commands::tr!("The first row is a title")}</span>
        </label>
        <fieldset class="ambre-trame-columns">
            <legend>{ambre_commands::tr!("Columns to compare")}</legend>
            {boxes}
        </fieldset>
    };
    tool_section(TidyTool::Duplicates, data, send, choices.into_any())
}

/// The name of each column: its title, or its letter.
fn names(state: &State) -> Vec<String> {
    let Some(view) = state.duplicates() else {
        return Vec::new();
    };
    let columns = view.range.cols().into_iter().zip(&view.columns);
    columns
        .map(|(col, column)| match column.title.trim() {
            "" => {
                let letters = crate::logic::formula::types::col_to_alpha(col);
                ambre_commands::trf!("Column {label}", label = letters)
            }
            title => title.to_owned(),
        })
        .collect()
}

/// The section of the split: its separator.
pub(super) fn split_section(data: DataSignals, on_data: Callback<TrameCommand>) -> AnyView {
    let send = sink(data, on_data);
    let choices = [
        ambre_commands::tr!("Comma"),
        ambre_commands::tr!("Semicolon"),
        ambre_commands::tr!("Space"),
        ambre_commands::tr!("Tab"),
    ];
    let choices = choices.into_iter().map(ChoiceView::text).collect();
    let picked = Signal::derive(move || {
        let held = data.tidy.with(|s| s.split().map(|view| view.separator))?;
        let at = Separator::ALL.iter().position(|one| *one == held)?;
        Some(Pos::<ChoiceRow>::from_usize(at))
    });
    let pick = Callback::new(move |row: Pos<ChoiceRow>| {
        if let Some(separator) = row.to_index().and_then(|n| Separator::ALL.get(n)) {
            send.run(Msg::SeparatorPicked(*separator));
        }
    });
    let choices = view! {
        <Field label=ambre_commands::tr!("Separator")>
            <Select
                label=label(panel::SPLIT_SEPARATOR)
                choices=choices
                selected=picked
                on_pick=pick
                reach=Reach::Property(panel::SPLIT_SEPARATOR)
            />
        </Field>
    };
    tool_section(TidyTool::Split, data, send, choices.into_any())
}
