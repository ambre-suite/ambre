//! The title, the legend, the labels, the gap and the lines.

use ambre_chart::{ChartSetting, MarkerDots, SeriesSetting, Smoothing, ValueLabels};
use ambre_chrome::commands::Reach;
use ambre_chrome::{Field, Readout, Show, Slider};
use ambre_core::{Bounded, UnitFraction};
use leptos::prelude::*;

use super::wires::{Wires, choices, switch, text_field};
use crate::{ChartFacts, ChartParts, written};

/// The title, the legend, the labels, the gap and the lines.
pub(super) fn look_section(wires: Wires) -> AnyView {
    let parts = wires.read(ChartFacts::parts);
    let bars = move || parts.get().is_some_and(ChartParts::has_bars);
    let lines = move || parts.get().is_some_and(ChartParts::has_lines);
    let name = wires.read(|chart| chart.choices.look.title.clone());
    let gap = wires.read(ChartFacts::gap_place);
    let dots = wires.read(ChartFacts::markers);
    let smooth = wires.read(ChartFacts::smoothing);
    let every = move |setting: SeriesSetting| wires.send(|chart| chart.change_every(setting));
    view! {
        {text_field(
            wires.words(wires.ids.title),
            wires.ids.title,
            move || name.get().flatten().map(|name| name.into_string()).unwrap_or_default(),
            Signal::stored(ambre_commands::tr!("No title").to_owned()),
            move |text| wires.set(ChartSetting::Title(written(&text))),
        )}
        {choices(wires, wires.ids.legend, |chart| chart.choices.look.legend, ChartSetting::Legend)}
        {choices(
            wires,
            wires.ids.labels,
            |chart| chart.choices.look.drawn_labels(),
            |labels: ValueLabels| ChartSetting::Labels(Some(labels)),
        )}
        <Show when=bars>
            <Field label=wires.words(wires.ids.gap)>
                <Slider
                    label=wires.words(wires.ids.gap).to_owned()
                    value=Signal::derive(move || gap.get().flatten())
                    on_write=Callback::new(move |place: Bounded<UnitFraction>| {
                        wires.send(|chart| Some(chart.set_gap(place)));
                    })
                    readout=Readout::Hidden
                    reach=Reach::Property(wires.ids.gap)
                />
            </Field>
        </Show>
        <Show when=lines>
            {switch(
                wires,
                wires.ids.markers,
                move || dots.get() == Some(MarkerDots::Shown),
                move |on| every(SeriesSetting::Markers(if on { MarkerDots::Shown } else { MarkerDots::Hidden })),
            )}
            {switch(
                wires,
                wires.ids.smooth,
                move || smooth.get() == Some(Smoothing::Smooth),
                move |on| every(SeriesSetting::Smoothing(if on { Smoothing::Smooth } else { Smoothing::Straight })),
            )}
        </Show>
    }
    .into_any()
}
