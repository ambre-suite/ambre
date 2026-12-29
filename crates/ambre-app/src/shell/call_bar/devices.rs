//! The panel a chevron opens beside a call control. It lists the devices of
//! one kind, and the volume of each member and the gain of the microphone.

use super::*;
use ambre_chrome::{ChoiceRow, ChoiceView};
use ambre_core::index::Pos;

/// The device panel (the Murmure calls spec, section 3, the devices). It offers a microphone,
/// and a speaker where the browser routes the audio of a call. Each choice is a
/// shared list, which carries an accessible name and takes the focus (`CHROME-022`).
#[component]
pub(super) fn DevicePanel(
    /// The phase of the call of the page: the volumes show during a call alone.
    phase: Signal<CallPhase>,
    /// The members of the spaces, which name each participant.
    relay: MurmureRelay,
) -> impl IntoView {
    let in_call = move || matches!(phase.get(), CallPhase::InCall(_));
    view! {
        <div class="murmure-call-panel" role="group" aria-label=ambre_chrome::commands::tr!("Call devices")>
            <DeviceChoices />
            {move || in_call().then(|| view! { <AudioOnlySwitch /> })}
            {move || in_call().then(|| view! { <CallVolumes relay=relay /> })}
        </div>
    }
}

/// The devices of a call: the microphone, and the speaker where the browser routes the audio of
/// a call. A hint shows while the names wait for the grant. The device panel holds them, and so
/// does Settings, out of a call (the Murmure calls spec, the devices). Each is a shared list.
#[component]
pub(in crate::shell) fn DeviceChoices() -> impl IntoView {
    let listed: Signal<Vec<ambre_murmure::ui::call_devices::Device>> =
        Signal::from(call_devices::listed());
    let panel = Memo::new(move |_| Panel::of(&listed.get(), call_devices::routing()));
    view! {
            <DeviceSelect
                kind=DeviceKind::Microphone
                label=ambre_chrome::commands::tr!("Microphone")
                entries=Signal::derive(move || panel.get().microphones)
            />
            {move || panel.get().speakers.map(|speakers| view! {
                <DeviceSelect
                    kind=DeviceKind::Speaker
                    label=ambre_chrome::commands::tr!("Speaker")
                    entries=Signal::derive(move || speakers.clone())
                />
            })}
            {move || panel.get().names.hint().map(|hint| view! {
                <p class="murmure-call-hint">{hint}</p>
            })}
    }
}

/// The audio-only switch of a call (the Murmure calls spec, section 3, audio only). A labelled
/// checkbox, so it carries an accessible name and takes the focus. Its change
/// keeps the switch on this browser alone, and moves the call in progress to it.
#[component]
fn AudioOnlySwitch() -> impl IntoView {
    let switch = call_devices::audio_only();
    view! {
        <label class="murmure-call-choice">
            <input
                type="checkbox"
                class="murmure-call-audio-only"
                prop:checked=move || switch.get().is_on()
                on:change=move |ev| {
                    crate::call::set_audio_only(AudioOnly::from_checked(event_target_checked(&ev)));
                }
            />
            {AudioOnly::label()}
        </label>
    }
}

/// The volumes of a call (the Murmure calls spec, section 3, the volumes). The panel offers a
/// volume for each other participant where the browser sets the volume of an element. It offers
/// the gain of the microphone, its return to the automatic gain and a meter of the level sent.
/// Each control is a native slider or checkbox with an accessible name. The
/// panel shows no volume for the whole call: the system holds it.
#[component]
fn CallVolumes(
    /// The members of the spaces, which name each participant.
    relay: MurmureRelay,
) -> impl IntoView {
    let offers = call_volumes::support().offers_volumes();
    // The signals are read as the call client holds them: a conversion to a `Signal` of each
    // type would add its code to the page.
    let participants = call_volumes::participants();
    let volumes = call_volumes::volumes();
    let gain = call_volumes::gain();
    let level = call_volumes::level();
    // The click that opened the panel is a gesture, so the graph of the meter may run.
    // The graph comes after the render, which may run inside a borrow of the call.
    leptos::task::spawn_local(async { crate::call::watch_level() });
    let reads = call_volumes::start_meter();
    on_cleanup(move || {
        if let Some(reads) = reads {
            reads.clear();
        }
    });
    // A drag of a slider leaves as one value, the last (`CHROME-015`). A gain moved from the
    // automatic one opens the microphone again, so a drag must not open it at each step. The
    // checkbox goes through the same debouncer, so a drag still pending never lands after it.
    // The slider holds the debouncer in its own handler, so the gate reads the guard on the
    // control it guards.
    let gain_drag = ambre_chrome::Debouncer::new();
    let on_gain = Callback::new(move |text: String| {
        if let Some(factor) = gain_from_slider(&text) {
            crate::call::set_gain(Gain::ByHand(factor));
        }
    });
    let gain_shown = gain.clone();
    let gain_checked = gain.clone();
    let on_automatic = move |ev: leptos::ev::Event| {
        let next = if event_target_checked(&ev) {
            Gain::Automatic
        } else {
            Gain::ByHand(gain.get_untracked().factor())
        };
        later(
            gain_drag,
            std::time::Duration::ZERO,
            Box::new(move || {
                crate::call::set_gain(next);
            }),
        );
    };
    let volume_rows = move || {
        participants
            .get()
            .into_iter()
            .map(|member| {
                let volumes = volumes.clone();
                let name = relay.member_name(member).map_or_else(
                    || ambre_chrome::commands::tr!("a participant").to_owned(),
                    |n| n.as_str().to_owned(),
                );
                let drag = ambre_chrome::Debouncer::new();
                let on_volume = Callback::new(move |text: String| {
                    if let Some(volume) = volume_from_slider(&text) {
                        crate::call::set_volume(member, volume);
                    }
                });
                view! {
                    <Slider
                        text=name.clone()
                        of=SliderOf::Volume
                        name=ambre_chrome::commands::trf!("Volume of {name}", name = name)
                        value=Signal::derive(move || slider_of_volume(volumes.get().of(member)))
                        drag=drag
                        on_input=on_volume
                    />
                }
            })
            .collect_view()
    };
    view! {
        <div class="murmure-call-volumes" role="group" aria-label=ambre_chrome::commands::tr!("Call volumes")>
            {move || offers.then(&volume_rows)}
            <Slider
                text=ambre_chrome::commands::tr!("Microphone gain").to_owned()
                of=SliderOf::Gain
                name=ambre_chrome::commands::tr!("Microphone gain").to_owned()
                value=Signal::derive(move || slider_of_gain(gain_shown.get().factor()))
                drag=gain_drag
                on_input=on_gain
            />
            <label class="murmure-call-choice">
                <input
                    type="checkbox"
                    class="murmure-call-automatic-gain"
                    prop:checked=move || gain_checked.get() == Gain::Automatic
                    on:change=on_automatic
                />
                {ambre_chrome::commands::tr!("Automatic gain")}
            </label>
            <meter
                class="murmure-call-meter"
                aria-label=ambre_chrome::commands::tr!("Microphone level")
                min="0"
                max="1"
                prop:value=move || f64::from(level.get().get())
            ></meter>
        </div>
    }
}

/// Runs `apply` once the drag that `drag` debounces rests for `delay`. The closure is boxed, so
/// the debouncer compiles one call for every slider of the panel.
fn later(drag: ambre_chrome::Debouncer, delay: std::time::Duration, apply: Box<dyn FnOnce()>) {
    drag.call(delay, apply);
}

/// What a slider of the volumes sets.
#[derive(Clone, Copy)]
enum SliderOf {
    /// The volume of one participant.
    Volume,
    /// The gain of the microphone.
    Gain,
}

impl SliderOf {
    /// The class of the input, which the stylesheet and the belt read.
    const fn class(self) -> &'static str {
        match self {
            Self::Volume => "murmure-call-volume",
            Self::Gain => "murmure-call-gain",
        }
    }

    /// The highest percent of the slider: the full level, or the cap of the gain.
    fn max(self) -> String {
        match self {
            Self::Volume => slider_of_volume(Bounded::<ambre_core::ParticipantVolume>::FULL),
            Self::Gain => slider_of_gain(Bounded::<ambre_core::MicrophoneGain>::MAX),
        }
    }
}

/// One slider of the volumes of a call: a native range input in steps of 5 percent. Its name is
/// `name`, the keyboard reaches it and the arrow keys move it (`CHROME-022`). One component
/// serves each volume and the gain, so the panel compiles one slider.
#[component]
fn Slider(
    /// The visible text of the label that wraps the slider.
    text: String,
    /// What the slider sets, which gives its class and its highest percent.
    of: SliderOf,
    /// The accessible name of the input.
    name: String,
    /// The percent the slider shows.
    value: Signal<String>,
    /// The debouncer of the slider: a drag leaves as one percent, the last (`CHROME-015`).
    drag: ambre_chrome::Debouncer,
    /// What a move of the slider does with its percent, once the drag rests.
    on_input: Callback<String>,
) -> impl IntoView {
    view! {
        <label class="murmure-call-choice">
            {text}
            <input
                type="range"
                class=of.class()
                min="0"
                max=of.max()
                step="5"
                aria-label=name
                prop:value=move || value.get()
                on:input=move |ev| {
                    let text = event_target_value(&ev);
                    later(drag, ambre_chrome::DRAG_DEBOUNCE, Box::new(move || on_input.run(text)));
                }
            />
        </label>
    }
}

/// One choice of the device panel: the shared list, under its label. A pick keeps
/// the choice on this browser and moves a call in progress to it (`CALL-078`, `CALL-082`).
#[component]
fn DeviceSelect(
    /// The kind the list chooses.
    kind: DeviceKind,
    /// The visible label, which names the list too.
    label: &'static str,
    /// The entries, the default one first.
    entries: Signal<Vec<Entry>>,
) -> impl IntoView {
    let chosen: Signal<ambre_murmure::ui::call_devices::DeviceChoice> =
        Signal::from(call_devices::choice(kind));
    let class = match kind {
        DeviceKind::Microphone => "murmure-call-choice murmure-call-microphone",
        DeviceKind::Speaker => "murmure-call-choice murmure-call-speaker",
    };
    let on_pick = Callback::new(move |row: Pos<ChoiceRow>| {
        let picked = entries.with_untracked(|all| {
            let entry = row.to_index().and_then(|at| all.get(at));
            entry.map(Entry::choice)
        });
        let Some(choice) = picked else {
            return;
        };
        call_devices::keep(kind, choice.clone());
        match kind {
            DeviceKind::Microphone => crate::call::switch_microphone(choice),
            DeviceKind::Speaker => crate::call::switch_speaker(choice),
        }
    });
    let selected = Signal::derive(move || {
        let current = chosen.get();
        let at = entries.with(|all| all.iter().position(|entry| entry.choice() == current));
        at.map(Pos::from_usize)
    });
    // A `label` around the list would send a press on a row back to its button.
    view! {
        <div class=class>
            <span aria-hidden="true">{label}</span>
            {move || {
                let choices = entries.with(|all| {
                    let views = all.iter().map(|entry| ChoiceView::text(entry.label(kind)));
                    views.collect::<Vec<_>>()
                });
                view! {
                    <ambre_chrome::Select
                        label=label
                        choices=choices
                        selected=selected
                        on_pick=on_pick
                    />
                }
            }}
        </div>
    }
}
