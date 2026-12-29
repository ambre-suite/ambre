//! The call controls of a channel header and of a phone.

use super::devices::DevicePanel;
use crate::{call_devices, call_volumes};
use ambre_chrome::{Availability, CallVerb, CommandTip, ControlSize, IconButton, IconLook};
use ambre_murmure::MurmurePane;
use ambre_murmure::chrome::MurmureRelay;
use ambre_murmure::ui::call_controls::{
    CallControls, CallPhase, Camera, CameraPress, Microphone, Share, SharePress,
};
use ambre_murmure::ui::call_ring::Ring;
use ambre_murmure::ui::call_videos::{GridPages, Layout, Turn, Width};
use ambre_murmure::ui::commands::{call_command, pin_command};
use leptos::prelude::*;
use leptos_icons::Icon;

/// Which controls the header holds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    /// None.
    Nothing,
    /// The call button, or the join.
    Start,
    /// The pill of a call.
    During,
}

impl Held {
    const fn of(controls: CallControls) -> Self {
        match controls {
            CallControls::None => Self::Nothing,
            CallControls::Start(_) => Self::Start,
            CallControls::During(_) => Self::During,
        }
    }
}

/// The call controls of the header: the call button, or mute and hang up in the channel of a
/// call. Another channel offers none during a call, and the call bubble holds them. Each
/// is a button with an icon and an accessible name, and mute carries its pressed state. A
/// refused microphone shows why the call did not start, as an alert. The alert stays until the
/// next call gesture (the Murmure calls spec, section 3, the call controls).
#[component]
pub(in crate::shell) fn CallBar(
    /// The pane the user is in, which names the shown channel.
    pane: RwSignal<MurmurePane>,
    /// The phase of the call of the page.
    phase: Signal<CallPhase>,
    /// The members of the spaces, which name each participant of the volumes.
    relay: MurmureRelay,
) -> impl IntoView {
    let from = crate::call::where_from();
    let shut = relay.shown_shut();
    let controls = Memo::new(move |_| {
        let call = from.get().map(|(channel, _)| channel);
        match CallControls::of(phase.get(), pane.get().shown_channel(), call) {
            // Nobody is there to answer.
            CallControls::Start(_) if shut.get() => CallControls::None,
            controls => controls,
        }
    });
    // Which controls the header holds, without the channel and the microphone they show: a
    // button keeps its element while those change under it (`CHROME-753`).
    let held = Memo::new(move |_| Held::of(controls.get()));
    // The device panel opens from the chevrons beside mute and the camera, during a call alone
    // (the Murmure calls spec, the devices). Out of a call, Settings holds it.
    let in_pill = move || held.get() == Held::During;
    let open = RwSignal::from(crate::call_stage::devices());
    let fallback: Signal<Option<ambre_murmure::ui::call_devices::Fallback>> =
        Signal::from(call_devices::fallback());
    let camera = crate::call::camera();
    let share = crate::call::share();
    let (ring, unanswered) = (crate::call_ring::ring(), crate::call_ring::unanswered());
    // The pill names the layout the stage draws. The browser belt reads there
    // the scene a received screen widens the call into, and its end (`CALL-167`).
    let shape = crate::call_stage::shape();
    let layout = Signal::derive(move || match shape.get().0 {
        Layout::Band => "band",
        Layout::Grid => "grid",
        Layout::Scene => "scene",
    });
    view! {
        <span class="murmure-call">
            {move || match (held.get(), controls.get_untracked()) {
                (_, CallControls::None) => ().into_any(),
                (_, CallControls::Start(first)) => {
                    let channel = Memo::new(move |last| match controls.get() {
                        CallControls::Start(channel) => channel,
                        _ => last.copied().unwrap_or(first),
                    });
                    view! { <StartOrJoin channel=channel relay=relay /> }.into_any()
                }
                (_, CallControls::During(first)) => {
                    let microphone = Memo::new(move |last| match controls.get() {
                        CallControls::During(microphone) => microphone,
                        _ => last.copied().unwrap_or(first),
                    });
                    view! {
                    <PageButtons relay=relay />
                    <span
                        class="murmure-call-pill"
                        data-layout=layout
                        role="group"
                        aria-label=ambre_chrome::commands::tr!("Call in progress")
                    >
                        <CallClock />
                        <MuteButton microphone=microphone.into() relay=relay />
                        <DevicesChevron relay=relay of=ChevronOf::Microphone />
                        <CameraButton relay=relay />
                        <DevicesChevron relay=relay of=ChevronOf::Camera />
                        <ShareButton relay=relay />
                        <FillButton relay=relay />
                        <RosterButton relay=relay />
                        <LeaveButton relay=relay />
                    </span>
                    }
                    .into_any()
                }
            }}
            {move || (in_pill() && open.get() == ambre_chrome::Openness::Open)
                .then(|| view! { <DevicePanel phase=phase relay=relay /> })}
            {move || fallback.get().map(|gone| view! {
                <span class="murmure-call-fallback" role="status">{gone.notice()}</span>
            })}
            {move || matches!(ring.get(), Ring::Outgoing(_)).then(|| view! {
                <span class="murmure-call-ringing" role="status">
                    {ambre_chrome::commands::tr!("Calling: waiting for an answer")}
                </span>
            })}
            {move || unanswered.get().map(|why| view! {
                <span class="murmure-call-unanswered" role="status">{why.notice()}</span>
            })}
            {move || phase.get().refusal().map(|refusal| view! {
                <span class="murmure-call-refusal" role="alert">{refusal.notice()}</span>
            })}
            {move || camera.get().refusal().map(|refusal| view! {
                <span class="murmure-call-camera-refusal" role="alert">{refusal.notice()}</span>
            })}
            {move || {
                let state = share.get();
                // A refusal is an alert; a take-over is news the member did not ask for.
                let role = if matches!(state, Share::Refused(_)) { "alert" } else { "status" };
                state.notice().map(|notice| view! {
                    <span class="murmure-call-share-notice" role=role>{notice}</span>
                })
            }}
        </span>
    }
}

/// The round call controls of a phone (the Murmure calls spec, the call on a phone). They lie
/// at the foot of a filled call, in place of the composer. They are mute, the camera, the share, the
/// messages and hang up, as the phone mockup draws them. The messages button brings the band back over the list and the composer. The
/// controls lie over the foot the video region keeps for them.
#[component]
pub(in crate::shell) fn PhoneCallControls(
    /// The pane the user is in, which names the shown channel.
    pane: RwSignal<MurmurePane>,
    /// The phase of the call of the page.
    phase: Signal<CallPhase>,
    /// The members of the spaces, which `run` takes.
    relay: MurmureRelay,
) -> impl IntoView {
    let from = crate::call::where_from();
    let shape = crate::call_stage::shape();
    let microphone = Signal::derive(move || {
        let call = from.get().map(|(channel, _)| channel);
        let (layout, width) = shape.get();
        let covers = width == Width::Phone && layout != Layout::Band;
        match CallControls::of(phase.get(), pane.get().shown_channel(), call) {
            CallControls::During(microphone) if covers => Some(microphone),
            _ => None,
        }
    });
    // The dock keeps its buttons as the microphone changes (`CHROME-753`).
    let shown = Memo::new(move |_| microphone.get().is_some());
    let microphone = Memo::new(move |last| {
        microphone
            .get()
            .or(last.copied())
            .unwrap_or(Microphone::Live)
    });
    view! {
        <div class="murmure-call-dock" class:murmure-call-dock-shown=move || shown.get()>
            {move || shown.get().then(|| view! {
                <div class="murmure-call-dock-row" role="group" aria-label=ambre_chrome::commands::tr!("Call in progress")>
                    <MuteButton microphone=microphone.into() relay=relay />
                    <CameraButton relay=relay />
                    <ShareButton relay=relay />
                    <CallIcon
                        verb=Signal::stored(CallVerb::Shrink)
                        icon=icondata::MdiMessageTextOutline
                        relay=relay
                        class="murmure-call-messages"
                    />
                    <HangUpButton relay=relay />
                </div>
            })}
        </div>
    }
}

/// The call button of a channel, or its join while a call runs there (the Murmure layout spec,
/// the channel header). The join is a green pill: `Join`, then the count of the members in the
/// call. Under the phone width the stylesheet keeps the phone and the count. Both run the
/// same start, which the relay seats in the live call of the channel (the Murmure calls spec,
/// racing starts).
#[component]
fn StartOrJoin(
    /// The channel the header shows.
    #[prop(into)]
    channel: Signal<ambre_core::id::Id<ambre_core::id::Channel>>,
    /// The live calls of the page, and the members a start rings.
    relay: MurmureRelay,
) -> impl IntoView {
    use ambre_murmure::ui::call_controls::CallOffer;
    let offer = Memo::new(move |_| {
        relay
            .calls
            .with(|calls| CallOffer::of(calls, channel.get()))
    });
    // A member who joins the call changes the count, and not the button.
    let phase = crate::call::phase();
    let asked = Memo::new(move |_| phase.get() == CallPhase::Asking);
    let joins = Memo::new(move |_| matches!(offer.get(), CallOffer::Join(_)));
    let count = move || match offer.get() {
        CallOffer::Start => 0,
        CallOffer::Join(count) => count.get(),
    };
    move || {
        if joins.get() {
            view! {
                <button
                    type="button"
                    class="murmure-call-join"
                    aria-label=move || ambre_chrome::commands::trf!(
                        "Join the call, {count} in it", count = count())
                    aria-disabled=move || asked.get().then_some("true")
                    on:click=move |_| run(CallVerb::Start(channel.get_untracked()), relay)
                >
                    <Icon icon=icondata::LuPhone />
                    <span class="murmure-call-join-word">
                        {ambre_chrome::commands::tr!("Join")}
                        " \u{b7}"
                    </span>
                    <span class="murmure-call-join-count">{count}</span>
                </button>
            }
            .into_any()
        } else {
            view! {
                <CallIcon
                    verb=Signal::derive(move || CallVerb::Start(channel.get()))
                    icon=icondata::MdiPhone
                    relay=relay
                    class="murmure-call-start"
                />
            }
            .into_any()
        }
    }
}

/// What the page holds now, as far as the commands of Murmure depend on it. It tracks each
/// signal it reads, so a list of commands follows the call (`CHROME-727`).
pub(in crate::shell) fn standing(relay: MurmureRelay) -> ambre_murmure::ui::commands::Standing {
    use ambre_murmure::ui::commands::{Aimed, Callee, Rings, Standing};
    let participants = call_volumes::participants().get();
    Standing {
        aimed: if relay.target.with(Option::is_some) {
            Aimed::AtMessage
        } else {
            Aimed::Nowhere
        },
        callee: match relay.pane.get().shown_channel() {
            None => Callee::NoChannel,
            Some(_) if relay.reads_shut() => Callee::Nobody,
            Some(_) => Callee::Channel,
        },
        spaces: ambre_core::index::Len::of(relay.sidebar.with(|s| s.spaces().len())),
        call: crate::call::phase().get(),
        camera: crate::call::camera().get(),
        share: crate::call::share().get(),
        audio_only: crate::call_devices::audio_only().get(),
        fill: crate::call_stage::fill().get(),
        paging: crate::call_stage::paging(&participants),
        rings: match crate::call_ring::ring().get() {
            Ring::Incoming(_) => Rings::Here,
            Ring::Quiet | Ring::Outgoing(_) => Rings::Quiet,
        },
    }
}

/// Performs `verb` on the call of the page. The press of its icon runs it, and so does its
/// command from the palette (the Murmure calls spec, section 3, the call controls). A verb that
/// sets a state already set does nothing.
pub(in crate::shell) fn run(verb: CallVerb, relay: MurmureRelay) {
    use ambre_murmure::ui::call_videos::Fill;
    match verb {
        CallVerb::Start(channel) => {
            // A call of a direct message rings the other member, and the header waits for the
            // answer (the Murmure calls spec, the ring).
            if let Some(call) = crate::call::start(channel) {
                crate::call_ring::started(&relay, call, channel);
            }
        }
        CallVerb::Mute | CallVerb::Unmute => {
            let target = if verb == CallVerb::Mute {
                Microphone::Muted
            } else {
                Microphone::Live
            };
            let phase = crate::call::phase().get_untracked();
            if matches!(phase, CallPhase::InCall(now) if now != target) {
                crate::call::toggle_mute();
            }
        }
        CallVerb::CameraOn | CallVerb::CameraOff => {
            let want = if verb == CallVerb::CameraOn {
                CameraPress::Open
            } else {
                CameraPress::Stop
            };
            if crate::call::camera().get_untracked().press() == want {
                crate::call::toggle_camera();
            }
        }
        CallVerb::ShareScreen | CallVerb::StopSharing => {
            let want = if verb == CallVerb::ShareScreen {
                SharePress::Open
            } else {
                SharePress::Stop
            };
            if crate::call::share().get_untracked().press() == want {
                crate::call::toggle_share();
            }
        }
        CallVerb::Fill | CallVerb::Shrink => {
            let from = if verb == CallVerb::Fill {
                Fill::Band
            } else {
                Fill::Region
            };
            if crate::call_stage::fill().get_untracked() == from {
                crate::call_stage::toggle_fill();
            }
        }
        CallVerb::Participants => {
            let roster = crate::call_stage::roster();
            roster.set(roster.get_untracked().toggled());
        }
        CallVerb::Devices => {
            let open = crate::call_stage::devices();
            let next = open.get_untracked().toggled();
            if next == ambre_chrome::Openness::Open {
                leptos::task::spawn_local(async {
                    call_devices::refresh().await;
                });
            }
            open.set(next);
        }
        CallVerb::PreviousPage => crate::call_stage::turn(Turn::Previous),
        CallVerb::NextPage => crate::call_stage::turn(Turn::Next),
        CallVerb::BackToCall => {
            if let Some((channel, _)) = crate::call::where_from().get_untracked() {
                relay.pane.set(MurmurePane::channel(channel));
            }
        }
        CallVerb::HangUp => crate::call::leave_call(),
        CallVerb::Accept => crate::call_ring::accept(),
        CallVerb::Decline => crate::call_ring::decline(),
    }
}

/// One icon of the call: its tooltip names the command of `verb`, and its press performs `verb`
/// (the Murmure calls spec). A toggle passes the verb of its state, so its tooltip names
/// what a press does now (`CHROME-256`). One component serves every icon, so the page compiles
/// one view of an icon of the call.
#[component]
pub(super) fn CallIcon(
    /// The verb a press performs, which names the command of the tooltip.
    verb: Signal<CallVerb>,
    /// The icon the button shows.
    #[prop(into)]
    icon: Signal<icondata::Icon>,
    /// The members of the spaces, which a start rings and the way back shows.
    relay: MurmureRelay,
    /// The class the stylesheet and the tests read.
    class: &'static str,
    /// The pressed state of a toggle.
    #[prop(optional_no_strip)]
    pressed: Option<Signal<ambre_chrome::Pressed>>,
    /// Whether the list or the panel the icon opens is open.
    #[prop(optional_no_strip)]
    expanded: Option<Signal<ambre_chrome::Openness>>,
) -> impl IntoView {
    // An icon that cannot act says why, as the palette does (`CHROME-727`).
    let off = Memo::new(move |_| standing(relay).why_off(call_command(verb.get()).id));
    // The start keeps the focus while the browser asks for the microphone, and a disabled
    // button drops it. A press then does nothing.
    let availability = Signal::derive(move || match (off.get(), verb.get()) {
        (None, _) | (_, CallVerb::Start(_)) => Availability::Enabled,
        (Some(_), _) => Availability::Disabled,
    });
    view! {
        <IconButton
            icon=icon
            tip=Signal::derive(move || CommandTip::of(call_command(verb.get())).off(off.get()))
            look=IconLook::Ghost
            class=class
            pressed=pressed
            expanded=expanded
            availability=availability
            on_press=Callback::new(move |()| run(verb.get_untracked(), relay))
        />
    }
    .into_any()
}

/// Which control a chevron of the devices sits beside.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ChevronOf {
    /// Mute.
    Microphone,
    /// The camera.
    Camera,
}

impl ChevronOf {
    /// The classes of the chevron: the one of every chevron of the devices, which the tests
    /// press, then the one of its place.
    const fn class(self) -> &'static str {
        match self {
            Self::Microphone => "murmure-call-devices murmure-call-devices-microphone",
            Self::Camera => "murmure-call-devices murmure-call-devices-camera",
        }
    }
}

/// A chevron beside mute or the camera of a call, which opens the device panel and closes it
/// (the Murmure calls spec, the devices). It names the command of the devices and carries the state of the panel.
#[component]
pub(super) fn DevicesChevron(
    /// The members of the spaces, which `run` takes.
    relay: MurmureRelay,
    /// The control the chevron sits beside.
    of: ChevronOf,
) -> impl IntoView {
    let open = RwSignal::from(crate::call_stage::devices());
    view! {
        <CallIcon
            verb=Signal::stored(CallVerb::Devices)
            icon=icondata::LuChevronDown
            relay=relay
            class=of.class()
            expanded=Some(Signal::from(open))
        />
    }
}

/// The mute button of a call, in the header and in the call float (the Murmure calls spec,
/// section 3, the call controls). It carries its pressed state.
#[component]
pub(super) fn MuteButton(
    /// The state of the microphone in the call.
    microphone: Signal<Microphone>,
    /// The members of the spaces, which `run` takes.
    relay: MurmureRelay,
) -> impl IntoView {
    let muted = move || microphone.get() == Microphone::Muted;
    view! {
        <CallIcon
            verb=Signal::derive(move || if muted() { CallVerb::Unmute } else { CallVerb::Mute })
            icon=icondata::MdiMicrophoneOff
            relay=relay
            class="murmure-call-mute"
            pressed=Some(Signal::derive(move || ambre_chrome::Pressed::from_bool(muted())))
        />
    }
}

/// The hang up button of a call, in the header and in the call float (the Murmure calls spec,
/// section 3, the call controls). The stylesheet gives it the colour of an error.
#[component]
pub(super) fn HangUpButton(
    /// The members of the spaces, which `run` takes.
    relay: MurmureRelay,
) -> impl IntoView {
    view! {
        <CallIcon
            verb=Signal::stored(CallVerb::HangUp)
            icon=icondata::MdiPhoneHangup
            relay=relay
            class="murmure-call-hang-up"
        />
    }
}

/// The time since the call of the page started, beside a live dot. It opens the pill of the
/// header (the Murmure calls spec, section 3, the call controls), and ticks each second.
#[component]
fn CallClock() -> impl IntoView {
    use ambre_murmure::ui::call_float::clock;
    let from = crate::call::where_from();
    let tick = RwSignal::new(crate::host::now());
    if let Ok(handle) = set_interval_with_handle(
        move || tick.set(crate::host::now()),
        std::time::Duration::from_secs(1),
    ) {
        on_cleanup(move || handle.clear());
    }
    let elapsed = move || {
        from.get()
            .map_or_else(String::new, |(_, at)| clock(tick.get() - at))
    };
    view! { <span class="murmure-call-clock">{elapsed}</span> }
}

/// The leave button of the pill of the header: the hang up icon and the word `Leave`. It stands
/// on the ground of an error (the Murmure calls spec, section 3, the call controls). Its
/// accessible name and its tooltip are those of hang up.
#[component]
fn LeaveButton(
    /// The members of the spaces, which `run` takes.
    relay: MurmureRelay,
) -> impl IntoView {
    view! {
        <IconButton
            icon=icondata::MdiPhoneHangup
            tip=Signal::derive(move || CommandTip::of(call_command(CallVerb::HangUp)))
            look=IconLook::Ghost
            class="murmure-call-hang-up murmure-call-leave"
            on_press=Callback::new(move |()| run(CallVerb::HangUp, relay))
        >
            <span class="murmure-call-leave-word" aria-hidden="true">
                {ambre_chrome::commands::tr!("Leave")}
            </span>
        </IconButton>
    }
}

/// The list of the participants of a call (the Murmure calls spec, section 3, the video region).
/// A button with an accessible name opens it and reports whether it is open. So each participant
/// the page of the grid shows no tile for reaches the page (`CHROME-029`). Each one carries a
/// pin button, with an accessible name and its pressed state. The pin is titled by its command,
/// and the item it sits in names the participant.
#[component]
fn RosterButton(
    /// The members of the spaces, which name each participant.
    relay: MurmureRelay,
) -> impl IntoView {
    let roster = crate::call_stage::roster();
    let participants = call_volumes::participants();
    let counted = participants.clone();
    let pinned = crate::call_stage::pinned();
    let (expanded, shown) = (roster.clone(), roster);
    let expanded = Signal::derive(move || expanded.get());
    let names = move || {
        participants
            .get()
            .into_iter()
            .map(|member| {
                let name = relay.member_name(member).map_or_else(
                    || ambre_chrome::commands::tr!("A participant").to_owned(),
                    |n| n.as_str().to_owned(),
                );
                let (titled, pressed, icon) = (pinned.clone(), pinned.clone(), pinned.clone());
                // A pin acts on one participant, so it runs no verb of the palette.
                let tip = Signal::derive(move || CommandTip::of(pin_command(member, titled.get())));
                let icon = Signal::derive(move || {
                    if icon.get() == Some(member) {
                        icondata::MdiPinOff
                    } else {
                        icondata::MdiPin
                    }
                });
                let pressed = Signal::derive(move || {
                    ambre_chrome::Pressed::from_bool(pressed.get() == Some(member))
                });
                view! {
                    <li>
                        <span class="murmure-call-roster-name">{name}</span>
                        <IconButton
                            icon=icon
                            tip=tip
                            size=ControlSize::Small
                            look=IconLook::Ghost
                            class="murmure-call-pin"
                            pressed=Some(pressed)
                            on_press=Callback::new(move |()| crate::call_stage::toggle_pin(member))
                        />
                    </li>
                }
            })
            .collect_view()
    };
    // The count of the button counts the member too.
    let count = move || counted.get().len() + 1;
    view! {
        <IconButton
            icon=icondata::MdiAccountMultiple
            tip=Signal::derive(move || CommandTip::of(call_command(CallVerb::Participants)))
            look=IconLook::Ghost
            class="murmure-call-roster"
            expanded=Some(expanded)
            on_press=Callback::new(move |()| run(CallVerb::Participants, relay))
        >
            <span class="murmure-call-count" aria-hidden="true">{count}</span>
        </IconButton>
        {move || (shown.get() == ambre_chrome::Openness::Open).then(|| view! {
            <ul class="murmure-call-roster-list" aria-label=ambre_chrome::commands::tr!("Participants of the call")>
                <li><span class="murmure-call-roster-name">{ambre_chrome::commands::tr!("You")}</span></li>
                {names.clone()}
            </ul>
        })}
    }
}

/// The page buttons of a call, while its grid holds more than one page (the Murmure calls spec,
/// the video region). Each is a button with an accessible name, which takes the focus. A button
/// is disabled at the end it turns to. The two turn the page as the arrows of the grid do.
#[component]
fn PageButtons(
    /// The members of the spaces, which `run` takes.
    relay: MurmureRelay,
) -> impl IntoView {
    let participants = call_volumes::participants();
    let paging = Memo::new(move |_| crate::call_stage::paging(&participants.get()));
    let button = move |way: Turn, class: &'static str| {
        let icon = match way {
            Turn::Previous => icondata::MdiChevronLeft,
            Turn::Next => icondata::MdiChevronRight,
        };
        view! {
            <CallIcon
                verb=Signal::stored(way.verb())
                icon=icon
                relay=relay
                class=class
            />
        }
    };
    // A turn changes the number, and the buttons keep their elements (`CHROME-753`).
    let several = Memo::new(move |_| paging.get().pages > ambre_core::index::Len::<GridPages>::ONE);
    move || {
        several.get().then(|| {
            view! {
                <span class="murmure-call-pages" role="group" aria-label=ambre_chrome::commands::tr!("Pages of the call")>
                    {button(Turn::Previous, "murmure-call-page-previous")}
                    <span class="murmure-call-page-number">
                        {move || paging.with(|paging| format!("{} / {}", paging.page.number(), paging.pages))}
                    </span>
                    {button(Turn::Next, "murmure-call-page-next")}
                </span>
            }
        })
    }
}

/// The fill button of a call (the Murmure calls spec, section 3, the video region). It widens
/// the call to the whole channel region, and a second press brings back the band. It carries
/// `MdiFullscreen` while a press widens the call, and `MdiFullscreenExit` while a press shrinks
/// it. It is a button with an accessible name and its pressed state, which takes the focus.
#[component]
fn FillButton(
    /// The members of the spaces, which `run` takes.
    relay: MurmureRelay,
) -> impl IntoView {
    let fill = crate::call_stage::fill();
    let (named, pressed, icon) = (fill.clone(), fill.clone(), fill);
    let widened = move |fill: ambre_murmure::ui::call_videos::Fill| {
        fill == ambre_murmure::ui::call_videos::Fill::Region
    };
    view! {
        <CallIcon
            verb=Signal::derive(move || named.get().verb())
            icon=Signal::derive(move || {
                if widened(icon.get()) { icondata::MdiFullscreenExit } else { icondata::MdiFullscreen }
            })
            relay=relay
            class="murmure-call-fill"
            pressed=Some(Signal::derive(move || ambre_chrome::Pressed::from_bool(widened(pressed.get()))))
        />
    }
}

/// The camera button of a call (the Murmure calls spec, section 3, the camera). It carries
/// `MdiVideo` while a press turns the camera on, and `MdiVideoOff` while a press turns it off.
/// It is a button with an accessible name and its pressed state, disabled while the browser is
/// asked and while the audio-only switch is on.
#[component]
pub(super) fn CameraButton(
    /// The members of the spaces, which `run` takes.
    relay: MurmureRelay,
) -> impl IntoView {
    let camera = crate::call::camera();
    let named = camera.clone();
    let (pressed, icon) = (camera.clone(), camera);
    view! {
        <CallIcon
            verb=Signal::derive(move || named.get().verb())
            icon=Signal::derive(move || {
                if icon.get().sends() { icondata::MdiVideoOff } else { icondata::MdiVideo }
            })
            relay=relay
            class="murmure-call-camera"
            pressed=Some(Signal::derive(move || ambre_chrome::Pressed::from_bool(pressed.get().sends())))
        />
    }
}

/// The share button of a call (the Murmure calls spec, section 3, the screen). It carries
/// `MdiMonitorShare` while a press shares the screen, and `MdiMonitorOff` while a press stops the
/// share. It is a button with an accessible name and its pressed state, disabled while the
/// browser is asked.
#[component]
pub(super) fn ShareButton(
    /// The members of the spaces, which `run` takes.
    relay: MurmureRelay,
) -> impl IntoView {
    let share = crate::call::share();
    let named = share.clone();
    let (pressed, icon) = (share.clone(), share);
    view! {
        <CallIcon
            verb=Signal::derive(move || named.get().verb())
            icon=Signal::derive(move || {
                if icon.get().sends() { icondata::MdiMonitorOff } else { icondata::MdiMonitorShare }
            })
            relay=relay
            class="murmure-call-share"
            pressed=Some(Signal::derive(move || ambre_chrome::Pressed::from_bool(pressed.get().sends())))
        />
    }
}
