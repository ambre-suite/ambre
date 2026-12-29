//! One line per series: its colour, its name, its place and its way out.

use ambre_chart::{ChartInks, SeriesSetting, SeriesView};
use ambre_chrome::commands::Reach;
use ambre_chrome::{
    Availability, ChoiceRow, ChoiceView, ColorPopover, For, IconButton, IconLook, Select, Show,
};
use ambre_core::Rgb;
use ambre_core::id::{ChartLine, Id};
use ambre_core::index::Pos;
use leptos::prelude::*;

use super::wires::{Wires, place_in, reach};
use crate::{ChartAct, ChartFacts, ChartParts, Named};

/// The series the chart draws. `on_remove` takes one out of the chart.
pub fn series_lines(wires: Wires, on_remove: Callback<Id<ChartLine>>) -> impl IntoView {
    let parts = wires.read(ChartFacts::parts);
    let rows = wires.read(|chart| {
        let rows: Vec<_> = chart.shown().map(|line| line.id.clone()).collect();
        rows
    });
    view! {
        <For
            each=move || rows.get().unwrap_or_default()
            key=Id::clone
            children=move |id| series_line(wires, &id, parts, on_remove)
        />
    }
}

/// One series: its colour, its name, one place up, and out of the chart. In a
/// combined chart, its shape and its axis too. Another name or another kind of
/// chart updates the line and leaves its buttons in place (`CHROME-753`).
fn series_line(
    wires: Wires,
    id: &Id<ChartLine>,
    parts: Memo<Option<ChartParts>>,
    on_remove: Callback<Id<ChartLine>>,
) -> AnyView {
    let id = StoredValue::new(id.clone());
    let of = move |chart: &ChartFacts| {
        let line = |line: &&SeriesView| id.with_value(|id| line.id == *id);
        chart.series.iter().find(line).cloned()
    };
    let line = Memo::new(move |_| wires.facts.with(|chart| chart.as_ref().and_then(of)));
    let look = move |setting: SeriesSetting| {
        let series = id.with_value(|id| vec![id.clone()]);
        wires.on_act.run(ChartAct::Series { series, setting });
    };
    let raised = move |chart: &ChartFacts| id.with_value(|id| chart.raised(id));
    let can = move |may: Memo<Option<bool>>| {
        Signal::derive(move || match may.get() {
            Some(true) => Availability::Enabled,
            _ => Availability::Disabled,
        })
    };
    let may_rise = can(wires.read(move |chart| raised(chart).is_some()));
    let may_leave = can(wires.read(ChartFacts::spares_one));
    let default = Signal::derive(move || {
        let inks = match wires.theme.get() {
            ambre_canvas::Theme::Light => ChartInks::LIGHT,
            ambre_canvas::Theme::Dark => ChartInks::DARK,
        };
        let slot = line.with(|line| line.as_ref().map(|line| line.slot));
        ambre_draw::list::rgba_of(inks.of_slot(slot.unwrap_or(Pos::ZERO))).rgb()
    });
    // A series that leaves the chart keeps its last name while its line goes.
    let name = Memo::new(move |last: Option<&String>| {
        let now = line.with(|line| line.as_ref().map(|line| line.name.clone().into_string()));
        now.or_else(|| last.cloned()).unwrap_or_default()
    });
    let tints = move || parts.get().is_some_and(ChartParts::tints_series);
    let mixes = move || parts.get().is_some_and(ChartParts::mixes);
    view! {
        <div class="ambre-chart-line" data-reach=reach(wires.ids.series)>
            <Show when=tints>
                <ColorPopover
                    title=Signal::derive(move || {
                        name.with(|name| ambre_commands::trf!("Colour of {name}", name = name))
                    })
                    icon=icondata::LuPaintbrush
                    face=ambre_chrome::ColourFace::Dot
                    current=Signal::derive(move || line.get().and_then(|line| line.look.colour))
                    default=default
                    reset_label=ambre_commands::tr!("Automatic")
                    on_pick=Callback::new(move |colour: Option<Rgb>| look(SeriesSetting::Colour(colour)))
                />
            </Show>
            <span title=move || name.get()>{move || name.get()}</span>
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuArrowUp
                label=Signal::derive(move || name.with(|name| ambre_commands::trf!("Move {name} up", name = name)))
                availability=may_rise
                on_press=Callback::new(move |()| wires.send(raised))
                class="ambre-chart-act"
            />
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuX
                label=Signal::derive(move || {
                    name.with(|name| ambre_commands::trf!("Take {name} out of the chart", name = name))
                })
                availability=may_leave
                on_press=Callback::new(move |()| on_remove.run(id.with_value(Clone::clone)))
                class="ambre-chart-act"
            />
        </div>
        <Show when=mixes>
            <div class="ambre-chart-line">
                {series_choice(
                    wires,
                    Signal::derive(move || {
                        name.with(|name| ambre_commands::trf!("Shape of {name}", name = name))
                    }),
                    Signal::derive(move || line.get().and_then(|line| {
                        wires.facts.with(|chart| chart.as_ref().and_then(|chart| chart.shape(&line.id)))
                    })),
                    move |shape| look(SeriesSetting::Shape(Some(shape))),
                )}
                {series_choice(
                    wires,
                    Signal::derive(move || {
                        name.with(|name| ambre_commands::trf!("Axis of {name}", name = name))
                    }),
                    Signal::derive(move || line.get().map(|line| line.look.side)),
                    move |side| look(SeriesSetting::Side(side)),
                )}
            </div>
        </Show>
    }
    .into_any()
}

/// A list over one setting of a series.
fn series_choice<T: Named + Send + Sync>(
    wires: Wires,
    name: Signal<String>,
    held: Signal<Option<T>>,
    write: impl Fn(T) + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <Select
            label=name
            choices=T::ALL.iter().map(|one| ChoiceView::text(one.name())).collect()
            selected=Signal::derive(move || held.get().and_then(|now| place_in(T::ALL, &now)))
            on_pick=Callback::new(move |at: Pos<ChoiceRow>| {
                if let Some(one) = at.to_index().and_then(|at| T::ALL.get(at)) {
                    write(*one);
                }
            })
            reach=Reach::Property(wires.ids.series)
        />
    }
}
