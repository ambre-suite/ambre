//! The sections of the panel, in their order.

use ambre_chart::{ChartKind, ChartSetting};
use ambre_chrome::commands::Reach;
use ambre_chrome::{ChoiceRow, ChoiceView, PanelSection, SegmentBar, Show};
use ambre_core::index::Pos;
use ambre_core::{PanelSections, StaticKey};
use leptos::prelude::*;

use super::axes::axes_section;
use super::look::look_section;
use super::wires::{Wires, choices, note, place_in, text_field};
use crate::{ChartAct, ChartFacts, ChartParts, kind_name};

/// What the application writes in the panel.
#[derive(Clone)]
pub struct ChartBodies {
    /// The commands on the whole chart.
    pub acts: ViewFn,
    /// The name of the section of the values, and the section.
    pub data_name: &'static str,
    pub data: ViewFn,
}

/// The sections over the selected chart, for the parts its kind offers
/// (`CHART-062`).
pub fn chart_sections(wires: Wires, parts: ChartParts, bodies: &ChartBodies) -> Vec<PanelSection> {
    let ids = wires.ids;
    let section = |key: StaticKey<PanelSections>, name, icon, body: fn(Wires) -> AnyView| {
        PanelSection::new(key, name, icon, move || body(wires))
    };
    let (acts, data) = (bodies.acts.clone(), bodies.data.clone());
    let kind = PanelSection::new(
        ids.kind_section,
        ambre_commands::tr!("Chart"),
        icondata::LuChartColumn,
        move || kind_section(wires, &acts),
    );
    let data = PanelSection::new(
        ids.data_section,
        bodies.data_name,
        icondata::LuTable,
        move || data.run(),
    );
    let look = section(
        ids.look_section,
        ambre_commands::tr!("Look"),
        icondata::LuPaintbrush,
        look_section,
    );
    let axes = parts.has_axes().then(|| {
        section(
            ids.axes_section,
            ambre_commands::tr!("Axes"),
            icondata::LuRuler,
            axes_section,
        )
        .folded_first()
    });
    let said = section(
        ids.said_section,
        ambre_commands::tr!("Description"),
        icondata::LuAccessibility,
        said_section,
    )
    .folded_first();
    [Some(kind), Some(data), Some(look), axes, Some(said)]
        .into_iter()
        .flatten()
        .collect()
}

/// The icon of a kind.
const fn kind_icon(kind: ChartKind) -> icondata::Icon {
    match kind {
        ChartKind::Columns => icondata::LuChartColumn,
        ChartKind::Bars => icondata::LuChartBar,
        ChartKind::Lines => icondata::LuChartLine,
        ChartKind::Area => icondata::LuChartArea,
        ChartKind::Pie => icondata::LuChartPie,
        ChartKind::Doughnut => icondata::LuDonut,
        ChartKind::Scatter => icondata::LuChartScatter,
        ChartKind::Combined => icondata::LuChartNoAxesCombined,
    }
}

/// The eight kinds, one icon each.
pub fn kind_picker(wires: Wires) -> impl IntoView {
    let kind = wires.read(|chart| chart.choices.look.kind);
    view! {
        <SegmentBar
            label=wires.words(wires.ids.kind).to_owned()
            choices=ChartKind::ALL
                .into_iter()
                .map(|kind| ChoiceView::icon(kind_name(kind).to_owned(), kind_icon(kind)))
                .collect()
            selected=Signal::derive(move || {
                kind.get().and_then(|kind| place_in(&ChartKind::ALL, &kind))
            })
            on_pick=Callback::new(move |at: Pos<ChoiceRow>| {
                if let Some(kind) = at.to_index().and_then(|at| ChartKind::ALL.get(at)) {
                    wires.set(ChartSetting::Kind(*kind));
                }
            })
            reach=Reach::Property(wires.ids.kind)
        />
    }
}

/// The eight kinds, the stacking of the ones that stack, and the commands on
/// the whole chart.
fn kind_section(wires: Wires, acts: &ViewFn) -> AnyView {
    let kind = wires.read(|chart| chart.choices.look.kind);
    let stacks = move || kind.get().is_some_and(ChartKind::stacks);
    view! {
        <div class="ambre-chart-kinds">
            {kind_picker(wires)}
        </div>
        <Show when=stacks>
            {choices(
                wires,
                wires.ids.stacking,
                |chart| chart.choices.look.stacking,
                ChartSetting::Stacking,
            )}
        </Show>
        <div class="ambre-chart-line ambre-chart-acts">{acts.run()}</div>
    }
    .into_any()
}

/// The line the empty cells of a chart follow.
pub fn empty_cells(wires: Wires) -> impl IntoView {
    choices(
        wires,
        wires.ids.empty,
        |chart| chart.choices.look.empty,
        ChartSetting::Empty,
    )
}

/// What the kind of the chart draws of its series, and what it leaves out
/// (`CHART-064`, `CHART-065`).
pub fn notes(wires: Wires) -> impl IntoView {
    let notes = wires.read(ChartFacts::notes);
    move || notes.get().into_iter().flatten().map(note).collect_view()
}

/// What a screen reader says. Empty, Ambre writes it from the figures.
fn said_section(wires: Wires) -> AnyView {
    let said = wires.read(|chart| chart.description.clone());
    let built = wires.read(|chart| chart.built.clone());
    view! {
        {text_field(
            ambre_commands::tr!("Said"),
            wires.ids.description,
            move || said.get().unwrap_or_default(),
            Signal::derive(move || built.get().unwrap_or_default()),
            move |text| wires.on_act.run(ChartAct::Describe(text.trim().to_owned())),
        )}
        {note(ambre_commands::tr!("A screen reader says this text. Left empty, Ambre writes it from the figures."))}
    }
    .into_any()
}
