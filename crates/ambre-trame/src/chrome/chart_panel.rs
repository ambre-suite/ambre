//! The panel over a selected chart, wasm-only
//! (`features/ambre-spec-trame-sheet-charts.md` section 4).
//!
//! A board shows the same controls, which `ambre-chart-panel` holds. A sheet
//! adds the cells the chart reads.

use ambre_chart_panel::view::{
    ChartBodies, Wires, chart_sections as shared, empty_cells, notes, series_lines,
};
use ambre_chart_panel::{ChartAct, ChartParts};
use ambre_chrome::commands::Reach;
use ambre_chrome::{Field, PanelSection};
use ambre_core::id::{ChartLine, Id};
use ambre_core::{Commands, StaticKey};
use leptos::children::ViewFn;
use leptos::prelude::*;

use super::panel::{reach, title};
use crate::message::TrameCommand;
use crate::ui::chart_commands::CHART_ACTS;
use crate::ui::chart_panel::ChartPanel;
use crate::ui::chart_range_form_state as range_form;
use crate::ui::chart_sections as ids;
use crate::ui::commands as registry;
use crate::ui::picture_panel::ObjectPanel;

/// The chart on show, and where a command of the panel goes.
#[derive(Clone, Copy)]
pub(super) struct Over {
    object: RwSignal<Option<ObjectPanel>>,
    on_data: Callback<TrameCommand>,
    /// What the shared controls read and send.
    pub(super) wires: Wires,
}

impl Over {
    pub(super) fn new(
        object: RwSignal<Option<ObjectPanel>>,
        theme: RwSignal<ambre_canvas::Theme>,
        on_data: Callback<TrameCommand>,
    ) -> Self {
        let facts = Memo::new(move |_| {
            object.with(|object| shown(object).map(|chart| chart.facts.clone()))
        });
        let on_act = Callback::new(move |act: ChartAct| {
            let command = object.with_untracked(|object| Some(shown(object)?.act(act)));
            if let Some(command) = command {
                on_data.run(command);
            }
        });
        Self {
            object,
            on_data,
            wires: Wires {
                facts: facts.into(),
                theme,
                on_act,
                ids: &ids::CHART_IDS,
            },
        }
    }

    /// A value of the chart, once more only when it changed.
    fn read<T: Clone + PartialEq + Send + Sync + 'static>(
        self,
        of: impl Fn(&ChartPanel) -> T + Send + Sync + 'static,
    ) -> Memo<Option<T>> {
        Memo::new(move |_| self.object.with(|object| shown(object).map(&of)))
    }

    /// Send what `command` makes of the chart, if it makes one.
    fn send(self, command: impl FnOnce(&ChartPanel) -> Option<TrameCommand>) {
        let command = self
            .object
            .with_untracked(|object| shown(object).and_then(command));
        if let Some(command) = command {
            self.on_data.run(command);
        }
    }
}

/// The chart on show, `None` over a picture.
fn shown(object: &Option<ObjectPanel>) -> Option<&ChartPanel> {
    object.as_ref().and_then(ObjectPanel::chart)
}

/// The sections over the selected chart, for the parts its kind offers.
pub(super) fn chart_sections(
    over: Over,
    parts: ChartParts,
    on_command: Callback<StaticKey<Commands>>,
) -> Vec<PanelSection> {
    let acts = CHART_ACTS.map(|id| ambre_chrome::commands::find(registry::COMMANDS, id));
    let acts = move || {
        let button = |command| {
            view! {
                <ambre_chrome::CommandButton
                    command=command
                    icon=super::icons::of(command)
                    on_command=on_command
                />
            }
        };
        acts.into_iter().flatten().map(button).collect_view()
    };
    let bodies = ChartBodies {
        acts: ViewFn::from(acts),
        data_name: ambre_commands::tr!("Data"),
        data: ViewFn::from(move || data_section(over, on_command)),
    };
    shared(over.wires, parts, &bodies)
}

/// The cells, the way they are read, the series and the empty cells.
fn data_section(over: Over, on_command: Callback<StaticKey<Commands>>) -> AnyView {
    let wires = over.wires;
    let source = over.read(|chart| chart.source.is_some());
    let lone = Memo::new(move |_| source.get() != Some(true));
    let left_out = over.read(ChartPanel::left_out);
    let more = over.read(|chart| chart.with_one_more().is_some());
    let on_remove = Callback::new(move |id: Id<ChartLine>| over.send(|chart| chart.without(&id)));
    view! {
        {range_field(over)}
        {move || left_out.get().flatten().map(|words| view! {
            <p class="ambre-chart-note">{words}</p>
        })}
        <button
            type="button"
            class="ambre-btn-secondary ambre-chart-add"
            data-reach=Reach::Command(registry::SWITCH_CHART).marker()
            disabled=move || lone.get()
            on:click=move |_| on_command.run(registry::SWITCH_CHART)
        >
            {ambre_commands::tr!("Switch rows and columns")}
        </button>
        {notes(wires)}
        {series_lines(wires, on_remove)}
        <button
            type="button"
            class="ambre-btn-secondary ambre-chart-add"
            data-reach=reach(ids::CHART_SERIES)
            disabled=move || more.get() != Some(true)
            on:click=move |_| over.send(ChartPanel::with_one_more)
        >
            {ambre_commands::tr!("Add a series")}
        </button>
        {empty_cells(wires)}
    }
    .into_any()
}

/// The field of the cells the chart reads.
fn range_field(over: Over) -> impl IntoView {
    let form = RwSignal::new(range_form::State::default());
    let send = move |msg: range_form::Msg| {
        if let Some(Some(range)) = form.try_update(|form| form.update(msg)) {
            over.send(|chart| chart.over(range));
        }
    };
    let held = over.read(|chart| (chart.id.clone(), chart.source.as_ref().map(|s| s.range)));
    Effect::new(move |_| {
        if let Some((id, range)) = held.get() {
            send(range_form::Msg::Listed(id, range));
        }
    });
    let refused =
        Memo::new(move |_| form.with(range_form::State::refused) == range_form::Refused::Yes);
    let name = title(ids::CHART_RANGE);
    view! {
        <Field label=name>
            <input
                class="ambre-kit-text"
                type="text"
                aria-label=name
                data-reach=reach(ids::CHART_RANGE)
                aria-invalid=move || refused.get().to_string()
                prop:value=move || form.with(|s| s.text().to_owned())
                on:input=move |ev| send(range_form::Msg::Typed(event_target_value(&ev)))
                on:change=move |_| send(range_form::Msg::Left)
            />
        </Field>
        {move || refused.get().then(|| view! {
            <p class="ambre-chart-note" role="alert">
                {ambre_commands::tr!("These cells do not exist. Write them as C2:C8.")}
            </p>
        })}
    }
}
