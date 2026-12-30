//! The controls that set one value in place: a segment bar of exclusive
//! choices, a stepper, a swatch and a slider.

use ambre_commands::Reach;
use ambre_core::Flag as _;
use ambre_core::index::Pos;
use ambre_core::{Bounded, Rgba, UnitFraction};
use leptos::prelude::*;

use crate::debounce::{DRAG_DEBOUNCE, Debouncer};
use crate::format::Pressed;
use crate::kit::Step;
use crate::{ChoiceRow, ChoiceView, IconButton};

/// A row of exclusive choices on one track: an alignment, an orientation.
/// The chosen segment rises off the track. `selected` is `None` for a mixed
/// selection, which checks no segment.
#[component]
pub fn SegmentBar(
    #[prop(into)] label: String,
    choices: Vec<ChoiceView>,
    #[prop(into)] selected: Signal<Option<Pos<ChoiceRow>>>,
    on_pick: Callback<Pos<ChoiceRow>>,
    #[prop(optional)] reach: Option<Reach>,
    /// The words of the segments, for a bar whose words change, as a count
    /// does. Each segment then keeps its element (`CHROME-753`).
    #[prop(optional, into)]
    labels: Option<Signal<Vec<String>>>,
) -> impl IntoView {
    let segments = choices
        .into_iter()
        .enumerate()
        .map(|(i, choice)| {
            let p = Pos::<ChoiceRow>::from_usize(i);
            let checked = move || selected.get() == Some(p);
            let checked = Signal::derive(move || crate::Checked::from_bool(checked()));
            // An icon names itself in a tooltip, as every icon of the chrome
            // does (`CHROME-185`). A word needs none.
            match choice.icon {
                Some(icon) => view! {
                    <IconButton
                        icon=icon
                        label=choice.label
                        checked=Some(checked)
                        reach=choice.reach
                        on_press=Callback::new(move |()| on_pick.run(p))
                    />
                }
                .into_any(),
                None => {
                    let label = Memo::new(move |_| {
                        let now = labels.and_then(|labels| labels.with(|l| l.get(i).cloned()));
                        now.unwrap_or_else(|| choice.label.clone())
                    });
                    view! {
                    <button
                        r#type="button"
                        role="radio"
                        data-reach=choice.reach.map(|r| r.marker())
                        aria-checked=move || checked.get().aria()
                        aria-label=label
                        title=label
                        on:mousedown=move |ev| ev.prevent_default()
                        on:click=move |_| on_pick.run(p)
                    >
                        <span>{label}</span>
                    </button>
                    }
                    .into_any()
                }
            }
        })
        .collect_view();
    view! {
        <span class="ambre-segments" role="radiogroup" aria-label=label data-reach=reach.map(|r| r.marker())>
            {segments}
        </span>
    }
    .into_any()
}

/// A number and its unit in one field, between a step down and a step up.
/// Each step is an icon button, so it names itself in a tooltip
/// (`CHROME-185`).
/// `text` is the number shown, `None` for a mixed selection. A typed number
/// leaves through `on_text` when the field commits it. `refusal` holds why
/// the owner refused the last number: the field marks itself invalid and
/// shows the reason as its tooltip.
#[component]
pub fn Stepper(
    #[prop(into)] label: String,
    #[prop(into)] text: Signal<Option<String>>,
    unit: &'static str,
    on_step: Callback<Step>,
    on_text: Callback<String>,
    #[prop(optional)] reach: Option<Reach>,
    #[prop(optional, into)] refusal: Option<Signal<Option<String>>>,
) -> impl IntoView {
    let refused = move || refusal.and_then(|r| r.get());
    let less = ambre_commands::trf!("{label}: less", label = label);
    let more = ambre_commands::trf!("{label}: more", label = label);
    view! {
        <span class="ambre-stepper" data-reach=reach.map(|r| r.marker())>
            <IconButton
                icon=icondata::LuMinus
                label=less
                on_press=Callback::new(move |()| on_step.run(Step::Down))
                size=crate::ControlSize::Small
                look=crate::IconLook::Ghost
                class="ambre-stepper-step"
            />
            <input
                type="text"
                inputmode="decimal"
                aria-label=label
                aria-invalid=move || refused().map(|_| "true")
                title=refused
                placeholder=move || text.get().is_none().then_some(ambre_commands::tr!("Mixed"))
                prop:value=move || text.get().unwrap_or_default()
                on:change=move |ev| on_text.run(event_target_value(&ev))
            />
            <span class="ambre-stepper-unit">{unit}</span>
            <IconButton
                icon=icondata::LuPlus
                label=more
                on_press=Callback::new(move |()| on_step.run(Step::Up))
                size=crate::ControlSize::Small
                look=crate::IconLook::Ghost
                class="ambre-stepper-step"
            />
        </span>
    }
    .into_any()
}

/// A square of one colour that reports a press. `colour` is `None` for no
/// colour, which shows a struck square. `pressed` marks the chosen swatch of
/// a row.
#[component]
pub fn ColorSwatch(
    #[prop(into)] label: String,
    #[prop(into)] colour: Signal<Option<Rgba>>,
    on_press: Callback<()>,
    #[prop(optional, into)] pressed: Option<Signal<Pressed>>,
    #[prop(optional)] reach: Option<Reach>,
) -> impl IntoView {
    let tip = label.clone();
    view! {
        <button
            r#type="button"
            class="ambre-swatch"
            data-reach=reach.map(|r| r.marker())
            data-empty=move || if colour.get().is_none() { "true" } else { "false" }
            aria-label=label
            title=tip
            aria-pressed=move || pressed.map(|p| p.get().aria())
            style:background-color=move || colour.get().map(|c| c.to_string())
            on:mousedown=move |ev| ev.prevent_default()
            on:click=move |_| on_press.run(())
        ></button>
    }
    .into_any()
}

/// What a [`Slider`] shows beside its track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Readout {
    /// The position as a whole percent.
    #[default]
    Percent,
    /// Nothing: the track says enough.
    Hidden,
}

/// The steps of a [`Slider`] track, the resolution of the range input.
const SLIDER_STEPS: f32 = 1000.0;

/// The text of a readout for the place `p` of a track.
pub(super) fn readout_text(readout: Readout, p: Bounded<UnitFraction>) -> String {
    match readout {
        Readout::Percent => format!("{:.0}%", p.get() * 100.0),
        Readout::Hidden => String::new(),
    }
}

/// A track of the accent with a thumb. The thumb follows the drag at once,
/// and the burst leaves as one write of its last place (`CHROME-015`).
/// `value` is `None` for a mixed selection.
#[component]
pub fn Slider(
    #[prop(into)] label: String,
    #[prop(into)] value: Signal<Option<Bounded<UnitFraction>>>,
    on_write: Callback<Bounded<UnitFraction>>,
    #[prop(optional)] readout: Readout,
    #[prop(optional)] reach: Option<Reach>,
) -> impl IntoView {
    let drag = Debouncer::new();
    // The place under the thumb: the drag moves it before the write leaves.
    let local = RwSignal::new(value.get_untracked());
    Effect::new(move |_| local.set(value.get()));
    let fill = move || {
        local
            .get()
            .map_or_else(|| "0%".to_owned(), |p| format!("{}%", p.get() * 100.0))
    };
    view! {
        <span class="ambre-slider" data-reach=reach.map(|r| r.marker())>
            <input
                type="range"
                min="0"
                max=SLIDER_STEPS.to_string()
                aria-label=label
                style:--fill=fill
                prop:value=move || {
                    local.get().map(|p| format!("{:.0}", p.get() * SLIDER_STEPS)).unwrap_or_default()
                }
                on:mousedown=move |ev| ev.stop_propagation()
                on:input=move |ev| {
                    let Ok(step) = event_target_value(&ev).parse::<f32>() else {
                        return;
                    };
                    let place = Bounded::<UnitFraction>::new(step / SLIDER_STEPS)
                        .unwrap_or(Bounded::<UnitFraction>::ONE);
                    local.set(Some(place));
                    drag.call(DRAG_DEBOUNCE, move || on_write.run(place));
                }
            />
            <span class="ambre-slider-readout">
                {move || local.get().map(|p| readout_text(readout, p))}
            </span>
        </span>
    }
    .into_any()
}
