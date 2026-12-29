//! The axes of the chart: their titles, their ends and their figures.

use ambre_chart::{AxisRole, AxisSetting, ChartSetting, FileAcross, GridLines};
use ambre_chrome::commands::Reach;
use ambre_chrome::{ChoiceRow, ChoiceView, Field, Select, Show};
use ambre_core::index::Pos;
use leptos::prelude::*;

use super::wires::{Wires, choices, place_in, reach, switch, text_field};
use crate::{AxisFormat, ChartFacts, ChartParts, Named, axis_form_state as axis_form, written};

/// The axes the kind of the chart draws.
pub(super) fn axes_section(wires: Wires) -> AnyView {
    let parts = wires.read(ChartFacts::parts);
    let across = move || parts.get().is_some_and(ChartParts::measures_across);
    let second = move || parts.get().is_some_and(ChartParts::mixes);
    let days = wires.read(ChartFacts::day_places);
    let dated = move || days.get().flatten().is_some();
    let ordered = move || parts.get().is_some_and(ChartParts::orders_bars);
    view! {
        {axis_title(wires, AxisRole::Across, ambre_commands::tr!("Across"))}
        <Show when=across>{axis_ends(wires, AxisRole::Across)}</Show>
        <Show when=dated>
            {switch(
                wires,
                wires.ids.days,
                move || days.get().flatten() == Some(FileAcross::Dates),
                move |on| wires.set(ChartSetting::Places(Some(if on { FileAcross::Dates } else { FileAcross::Labels }))),
            )}
        </Show>
        <Show when=ordered>
            {choices(wires, wires.ids.order, |chart| chart.choices.look.order, ChartSetting::Order)}
        </Show>
        {axis_title(wires, AxisRole::Main, ambre_commands::tr!("Values"))}
        {axis_ends(wires, AxisRole::Main)}
        {
            let grid = wires.read(|chart| chart.choices.look.main.grid);
            switch(
                wires,
                wires.ids.grid,
                move || grid.get() == Some(GridLines::Shown),
                move |on| wires.set(ChartSetting::Axis(
                    AxisRole::Main,
                    AxisSetting::Grid(if on { GridLines::Shown } else { GridLines::Hidden }),
                )),
            )
        }
        <Show when=second>
            {axis_title(wires, AxisRole::Second, ambre_commands::tr!("Second axis"))}
            {axis_ends(wires, AxisRole::Second)}
        </Show>
    }
    .into_any()
}

/// The title of an axis.
fn axis_title(wires: Wires, role: AxisRole, name: &'static str) -> impl IntoView {
    let held = wires.read(move |chart| chart.axis(role).title.clone());
    text_field(
        name,
        wires.ids.axis,
        move || {
            held.get()
                .flatten()
                .map(|name| name.into_string())
                .unwrap_or_default()
        },
        Signal::stored(ambre_commands::tr!("No title").to_owned()),
        move |text| wires.set(ChartSetting::Axis(role, AxisSetting::Title(written(&text)))),
    )
}

/// The ends, the step and the format of an axis.
fn axis_ends(wires: Wires, role: AxisRole) -> impl IntoView {
    let form = RwSignal::new(axis_form::State::default());
    let send = move |msg: axis_form::Msg| {
        if let Some(Some(setting)) = form.try_update(|form| form.update(role, msg)) {
            wires.set(setting);
        }
    };
    let held = wires.read(move |chart| axis_form::Heard {
        chart: chart.chart.clone(),
        look: chart.axis(role).clone(),
        forms: chart.forms,
    });
    Effect::new(move |_| {
        if let Some(heard) = held.get() {
            send(axis_form::Msg::Listed(heard));
        }
    });
    let refused = Memo::new(move |_| form.with(axis_form::State::refused));
    let field = move |end: axis_form::End| {
        let name = match end {
            axis_form::End::Lowest => ambre_commands::tr!("Minimum"),
            axis_form::End::Highest => ambre_commands::tr!("Maximum"),
            axis_form::End::Step => ambre_commands::tr!("Step"),
        };
        view! {
            <Field label=name>
                <input
                    class="ambre-kit-text"
                    type="text"
                    inputmode="decimal"
                    aria-label=name
                    data-reach=reach(wires.ids.axis)
                    placeholder=ambre_commands::tr!("Automatic")
                    aria-invalid=move || (refused.get().at() == Some(end)).to_string()
                    prop:value=move || form.with(|s| s.text(end).to_owned())
                    on:input=move |ev| send(axis_form::Msg::Typed(end, event_target_value(&ev)))
                    on:change=move |_| send(axis_form::Msg::Left(end))
                />
            </Field>
        }
    };
    let format = wires.read(move |chart| chart.format(role));
    view! {
        {axis_form::End::ALL.map(field).collect_view()}
        {move || refusal(refused.get()).map(|words| view! {
            <p class="ambre-chart-note" role="alert">{words}</p>
        })}
        <Field label=ambre_commands::tr!("Format")>
            <Select
                label=wires.words(wires.ids.axis_format).to_owned()
                choices=AxisFormat::ALL.iter().map(|one| ChoiceView::text(one.name())).collect()
                selected=Signal::derive(move || {
                    format.get().flatten().and_then(|format| place_in(&AxisFormat::ALL, &format))
                })
                on_pick=Callback::new(move |at: Pos<ChoiceRow>| {
                    if let Some(format) = at.to_index().and_then(|at| AxisFormat::ALL.get(at)) {
                        wires.send(|chart| Some(chart.set_format(role, *format)));
                    }
                })
                placeholder=ambre_commands::tr!("Custom")
                reach=Reach::Property(wires.ids.axis_format)
            />
        </Field>
    }
}

/// The words of a refusal, none while the fields read.
fn refusal(why: axis_form::Refused) -> Option<&'static str> {
    match why {
        axis_form::Refused::No => None,
        axis_form::Refused::Number(_) => Some(ambre_commands::tr!("Write a number, or nothing.")),
        axis_form::Refused::Ends(_) => {
            Some(ambre_commands::tr!("The minimum stays under the maximum."))
        }
        axis_form::Refused::Step => Some(ambre_commands::tr!("The step is more than zero.")),
    }
}
