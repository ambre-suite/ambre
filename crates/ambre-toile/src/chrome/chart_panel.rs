//! The panel over a selected chart, wasm-only
//! (`features/ambre-spec-toile-charts.md` section 4).
//!
//! A sheet shows the same controls, which `ambre-chart-panel` holds. A board
//! adds the table of the values, since the chart reads no cell.

use ambre_chart_panel::view::{
    ChartBodies, Wires, chart_sections, empty_cells, notes, series_lines,
};
use ambre_chart_panel::{ChartAct, ChartParts};
use ambre_chrome::commands::Reach;
use ambre_chrome::{CommandButton, PanelSection, Show};
use ambre_core::id::{ChartLine, Id};
use ambre_core::{Commands, Properties, StaticKey};
use leptos::children::ViewFn;
use leptos::prelude::*;

use super::{chart_table, icon_of};
use crate::message::TableSide;
use crate::ui::chart_panel::{self as ids, ShownChart};
use crate::ui::commands as registry;
use crate::ui::menu_bar::CHART_PICTURES;
use crate::ui::panel::PanelEdit;
use crate::ui::style::StyleModel;

/// The chart on show, and where a write of the panel goes.
#[derive(Clone, Copy)]
pub(super) struct Over {
    pub(super) chart: Memo<Option<ShownChart>>,
    /// A memo, so a value the user types rebuilds no section under the hand.
    parts: Memo<Option<ChartParts>>,
    pub(super) edits: RwSignal<Vec<PanelEdit>>,
    /// What the shared controls read and send. It lives as long as the panel:
    /// a control outlives the section of the kind it was built under.
    wires: Wires,
}

impl Over {
    pub(super) fn new(
        model: RwSignal<Option<StyleModel>>,
        edits: RwSignal<Vec<PanelEdit>>,
        theme: RwSignal<ambre_canvas::Theme>,
    ) -> Self {
        let chart = Memo::new(move |_| model.with(|m| m.as_ref()?.chart.clone()));
        let parts = Memo::new(move |_| chart.with(|c| c.as_ref().map(ShownChart::parts)));
        let facts = Memo::new(move |_| chart.with(|c| c.as_ref().map(ShownChart::facts)));
        let on_act = Callback::new(move |act: ChartAct| {
            let edit = chart.with_untracked(|c| c.as_ref().map(|chart| chart.act(act)));
            edits.update(|edits| edits.extend(edit));
        });
        Self {
            chart,
            parts,
            edits,
            wires: Wires {
                facts: facts.into(),
                theme,
                on_act,
                ids: &ids::CHART_IDS,
            },
        }
    }

    /// Send the write that `of` makes of the chart.
    pub(super) fn send(self, of: impl FnOnce(&ShownChart) -> PanelEdit) {
        if let Some(edit) = self.chart.with_untracked(|c| c.as_ref().map(of)) {
            self.edits.update(|edits| edits.push(edit));
        }
    }
}

/// The sections over the selected chart, for the parts its kind offers.
pub(super) fn sections(
    over: Over,
    on_command: Callback<StaticKey<Commands>>,
) -> Vec<PanelSection> {
    let Some(parts) = over.parts.get() else {
        return Vec::new();
    };
    let acts = move || {
        let commands =
            CHART_PICTURES.map(|id| ambre_chrome::commands::find(registry::COMMANDS, id));
        let button = |command| {
            view! { <CommandButton command=command icon=icon_of(command) on_command=on_command /> }
        };
        commands.into_iter().flatten().map(button).collect_view()
    };
    let bodies = ChartBodies {
        acts: ViewFn::from(acts),
        data_name: ambre_commands::tr!("Values"),
        data: ViewFn::from(move || values(over)),
    };
    chart_sections(over.wires, parts, &bodies)
}

/// The table, what it grows by, the series and the empty cells.
fn values(over: Over) -> AnyView {
    let wires = over.wires;
    let left_out = Memo::new(move |_| over.chart.with(|c| c.as_ref()?.left_out()));
    let turned = Memo::new(move |_| {
        over.chart.with(|c| {
            c.as_ref()
                .is_some_and(|c| c.series_side() == TableSide::Rows)
        })
    });
    let on_remove = Callback::new(move |id: Id<ChartLine>| over.send(|chart| chart.without(&id)));
    let one_series_more = move |()| {
        over.send(|chart| chart.with_line(chart.series_side()));
    };
    view! {
        {chart_table::table(over)}
        {move || left_out.get().map(|words| view! { <p class="ambre-chart-note">{words}</p> })}
        <Show when=move || !turned.get()>
            {act(ambre_commands::tr!("Add a row"), ids::CHART_TABLE, move |()| {
                over.send(|chart| chart.with_line(TableSide::Rows));
            })}
        </Show>
        <Show when=move || turned.get()>
            {act(ambre_commands::tr!("Add a column"), ids::CHART_TABLE, move |()| {
                over.send(|chart| chart.with_line(TableSide::Columns));
            })}
        </Show>
        {act(ambre_commands::tr!("Add a series"), ids::CHART_SERIES, one_series_more)}
        {act(
            ambre_commands::tr!("Switch rows and columns"),
            ids::CHART_SWITCH,
            move |()| over.send(ShownChart::switched),
        )}
        {notes(wires)}
        {series_lines(wires, on_remove)}
        {empty_cells(wires)}
    }
    .into_any()
}

/// A button on a line of its own.
pub(super) fn act(
    name: &'static str,
    id: StaticKey<Properties>,
    press: impl Fn(()) + 'static,
) -> AnyView {
    view! {
        <button
            type="button"
            class="ambre-btn-secondary ambre-chart-add"
            data-reach=Reach::Property(id).marker()
            on:click=move |_| press(())
        >
            {name}
        </button>
    }
    .into_any()
}
