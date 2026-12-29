//! One line per series: its colour, its name, its place and its way out.

use ambre_chart::{ChartInks, SeriesSetting, SeriesView};
use ambre_chrome::commands::Reach;
use ambre_chrome::{
    Availability, ChoiceRow, ChoiceView, ColorPopover, For, IconButton, IconLook, Select,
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
        let rows: Vec<_> = chart
            .shown()
            .map(|line| (line.id.clone(), line.name.clone()))
            .collect();
        rows
    });
    view! {
        <For
            each=move || {
                let parts = parts.get();
                rows.get().unwrap_or_default().into_iter().map(move |row| (row, parts)).collect::<Vec<_>>()
            }
            key=|row| row.clone()
            children=move |((id, name), parts)| {
                series_line(wires, &id, name.into_string(), parts, on_remove)
            }
        />
    }
}

/// One series: its colour, its name, one place up, and out of the chart. In a
/// combined chart, its shape and its axis too.
fn series_line(
    wires: Wires,
    id: &Id<ChartLine>,
    name: String,
    parts: Option<ChartParts>,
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
    let words = |words: String| words;
    view! {
        <div class="ambre-chart-line" data-reach=reach(wires.ids.series)>
            {parts.is_some_and(ChartParts::tints_series).then(|| view! {
                <ColorPopover
                    title=words(ambre_commands::trf!("Colour of {name}", name = &name))
                    icon=icondata::LuPaintbrush
                    face=ambre_chrome::ColourFace::Dot
                    current=Signal::derive(move || line.get().and_then(|line| line.look.colour))
                    default=default
                    reset_label=ambre_commands::tr!("Automatic")
                    on_pick=Callback::new(move |colour: Option<Rgb>| look(SeriesSetting::Colour(colour)))
                />
            })}
            <span title=name.clone()>{name.clone()}</span>
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuArrowUp
                label=words(ambre_commands::trf!("Move {name} up", name = &name))
                availability=may_rise
                on_press=Callback::new(move |()| wires.send(raised))
                class="ambre-chart-act"
            />
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuX
                label=words(ambre_commands::trf!("Take {name} out of the chart", name = &name))
                availability=may_leave
                on_press=Callback::new(move |()| on_remove.run(id.with_value(Clone::clone)))
                class="ambre-chart-act"
            />
        </div>
        {parts.is_some_and(ChartParts::mixes).then(|| view! {
            <div class="ambre-chart-line">
                {series_choice(
                    wires,
                    words(ambre_commands::trf!("Shape of {name}", name = &name)),
                    Signal::derive(move || line.get().and_then(|line| {
                        wires.facts.with(|chart| chart.as_ref().and_then(|chart| chart.shape(&line.id)))
                    })),
                    move |shape| look(SeriesSetting::Shape(Some(shape))),
                )}
                {series_choice(
                    wires,
                    words(ambre_commands::trf!("Axis of {name}", name = &name)),
                    Signal::derive(move || line.get().map(|line| line.look.side)),
                    move |side| look(SeriesSetting::Side(side)),
                )}
            </div>
        })}
    }
    .into_any()
}

/// A list over one setting of a series.
fn series_choice<T: Named + Send + Sync>(
    wires: Wires,
    name: String,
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
