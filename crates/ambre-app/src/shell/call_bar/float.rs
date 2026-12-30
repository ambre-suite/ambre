//! What a call shows outside the header of its channel. The ring alert
//! announces a call, the bubble holds the controls elsewhere, and the banner
//! says whom the page follows.

use super::*;

/// The alert of a call that rings on this page, whatever the page shows (the Murmure calls spec,
/// section 3, the ring). Its title names the caller as an alert, so a screen reader reads it when it shows. Accept
/// and decline are buttons with an accessible name, each in the order of the keyboard. The
/// alert takes no focus: a member who types keeps the key in the field.
#[component]
pub(in crate::shell) fn RingAlert(
    /// The members of the spaces, which `run` takes.
    relay: MurmureRelay,
) -> impl IntoView {
    let ring = crate::call_ring::ring();
    view! {
        {move || match ring.get() {
            Ring::Incoming(incoming) => {
                let (who, does) = ring_words(incoming.caller.as_ref());
                view! {
                    <div class="murmure-ring" role="group" aria-label=ambre_chrome::commands::tr!("Incoming call")>
                        {incoming.caller.map(|caller| ambre_murmure::chrome::caller_face(relay, &caller))}
                        <p class="murmure-ring-title" role="alert">
                            <b>{who}</b>
                            {does.map(|does| view! { " "<small>{does}</small> })}
                        </p>
                        <CallIcon
                            verb=Signal::stored(CallVerb::Accept)
                            icon=icondata::MdiPhone
                            relay=relay
                            class="murmure-ring-accept"
                        />
                        <CallIcon
                            verb=Signal::stored(CallVerb::Decline)
                            icon=icondata::MdiPhoneHangup
                            relay=relay
                            class="murmure-ring-decline"
                        />
                    </div>
                }
                .into_any()
            }
            Ring::Quiet | Ring::Outgoing(_) => ().into_any(),
        }}
    }
}

/// The call away from its channel (the Murmure calls spec, section 3, away from the channel of
/// the call). While Murmure shows another channel, a thread or the list, the page shows a bubble.
/// Under the phone width the stylesheet turns it into a pill. Each
/// names the channel of the call and the time in it, with the faces of the participants.
///
/// The bubble offers mute, the camera, the share, the way back and hang up, and the pill keeps
/// mute and hang up. A drag of the bubble moves it, and its release rests it in the nearest
/// corner. Nothing here writes into a channel or changes the choice of videos.
///
/// The bubble floats over the canvas, so it publishes its box into `cover` each time it rests,
/// and clears it when it leaves (`CHROME-171`).
///
/// A press on the faces of the bubble opens its mini video. Over a picture, the box of the mini
/// video paints nothing. The render runtime draws the picture on the canvas below it
/// (`CALL-015`). So the bubble also publishes the box of its mini video at each move and each
/// resize (the Murmure calls spec, section 3).
#[component]
pub(in crate::shell) fn CallFloat(
    /// The pane the user is in, which names the shown channel.
    pane: RwSignal<MurmurePane>,
    /// The phase of the call of the page.
    phase: Signal<CallPhase>,
    /// The sidebar names the channel, and the spaces name each participant.
    relay: MurmureRelay,
    /// Where the bubble publishes the box it covers.
    cover: RwSignal<ambre_client_core::cover::Cover>,
    /// The side of the context panel, as the account keeps it. The right side when unset.
    #[prop(optional)]
    panel_side: Option<Signal<ambre_client_core::PanelSide>>,
) -> impl IntoView {
    use crate::call_stage::MiniShows;
    use ambre_client_core::cover::Surface;
    use ambre_murmure::ui::call_float::{Corner, Float, Mini, MiniBox, clock};
    let from = crate::call::where_from();
    let from_shown = from.clone();
    let shown = Signal::derive(move || {
        let call = from_shown.get().map(|(channel, _)| channel);
        Float::of(phase.get(), call, pane.get().shown_channel()) == Float::Shown
    });
    // The corner a drag rested the bubble in. Until a drag, the bubble rests in its first corner,
    // which follows the presenter and the side of the panel (the Murmure calls spec).
    let dropped = RwSignal::new(None::<Corner>);
    let panel_side = panel_side.unwrap_or_else(|| Signal::stored(Default::default()));
    let following = crate::call_stage::following();
    let corner = Signal::derive(move || {
        dropped
            .get()
            .unwrap_or_else(|| Corner::first(following.get(), panel_side.get()))
    });
    let node = NodeRef::<leptos::html::Div>::new();
    ambre_chrome::cover::watch_fixed(node, Surface::CallBubble, cover);
    // A bubble that rests in another corner keeps its size, so the observer
    // misses the move. The bubble measures again on the next frame, once the
    // page laid it out. A bubble that leaves covers nothing.
    Effect::new(move |_| {
        corner.track();
        if shown.get() {
            request_animation_frame(move || {
                ambre_chrome::cover::measure_fixed(node, Surface::CallBubble, cover);
            });
        } else {
            ambre_chrome::cover::clear(cover, Surface::CallBubble);
        }
    });
    // The pointer offset of a drag in progress, and the place of the bubble during it.
    let dragged = RwSignal::new(None::<(f64, f64)>);
    let tick = RwSignal::new(crate::host::now());
    // The clock ticks while the float is mounted, and stops with it.
    if let Ok(handle) = set_interval_with_handle(
        move || tick.set(crate::host::now()),
        std::time::Duration::from_secs(1),
    ) {
        on_cleanup(move || handle.clear());
    }
    let from_clock = from.clone();
    let elapsed = Signal::derive(move || {
        from_clock
            .get()
            .map_or_else(String::new, |(_, at)| clock(tick.get() - at))
    });
    let from_name = from.clone();
    let channel_name = Signal::derive(move || {
        from_name
            .get()
            .and_then(|(channel, _)| relay.sidebar.with(|s| s.name_of(channel)))
            .map_or_else(
                || ambre_chrome::commands::tr!("Call").to_owned(),
                Validated::into_string,
            )
    });
    let from_kind = from.clone();
    let direct = Signal::derive(move || {
        from_kind
            .get()
            .is_some_and(|(channel, _)| relay.sidebar.with(|s| s.is_direct(channel)))
    });
    let participants = crate::call_volumes::participants();
    // Each face reads the identity colour of its member, and the ring marks who speaks. The
    // clock ticks each second, so the ring follows the voices at that pace.
    let faces = Signal::derive(move || {
        tick.track();
        participants
            .get()
            .into_iter()
            .take(4)
            .map(|member| {
                let name = relay.member_name(member);
                let initials = ambre_murmure::ui::call_videos::initials(name.as_ref());
                let voice = crate::call_stage::voice_of(member);
                (member, initials, ambre_draw::peer_rgb(&member), voice)
            })
            .collect::<Vec<_>>()
    });
    let back = Callback::new(move |()| {
        if let Some((channel, _)) = from.get_untracked() {
            pane.set(MurmurePane::channel(channel));
        }
    });
    let release = move |ev: web_sys::PointerEvent| {
        if dragged.get_untracked().is_none() {
            return;
        }
        dragged.set(None);
        let Some(window) = web_sys::window() else {
            return;
        };
        let size = |v: Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>| {
            v.ok().and_then(|v| v.as_f64()).unwrap_or_default()
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a coordinate of the window fits an f32"
        )]
        let area = ambre_core::Size::new(
            ambre_core::Px::<ambre_core::View>::new(size(window.inner_width()) as f32),
            ambre_core::Px::<ambre_core::View>::new(size(window.inner_height()) as f32),
        );
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a coordinate of the window fits an f32"
        )]
        let at = (
            ambre_core::Px::<ambre_core::View>::new(f64::from(ev.client_x()) as f32),
            ambre_core::Px::<ambre_core::View>::new(f64::from(ev.client_y()) as f32),
        );
        dropped.set(Some(Corner::nearest(at, area)));
    };
    let microphone = Signal::derive(move || match phase.get() {
        CallPhase::InCall(microphone) => microphone,
        _ => Microphone::Live,
    });
    let mini = RwSignal::from(crate::call_stage::mini());
    let mini_shows = RwSignal::from(crate::call_stage::mini_shows());
    let devices_open = RwSignal::from(crate::call_stage::devices());
    let mini_box = NodeRef::<leptos::html::Div>::new();
    // The page box of the mini video, after the layout of the frame.
    // A frame requested before the bubble left runs after its signals are gone, and measures nothing.
    let measure = move || {
        let (Some(shown), Some(mini)) = (shown.try_get_untracked(), mini.try_get_untracked())
        else {
            return;
        };
        let open = shown && mini == Mini::Open;
        let placed = open
            .then(|| mini_box.get_untracked())
            .flatten()
            .map(|el| el.get_bounding_client_rect())
            .and_then(|r| {
                MiniBox::on_page(ambre_draw::Rect::new(
                    r.left(),
                    r.top(),
                    r.right(),
                    r.bottom(),
                ))
            });
        crate::call_stage::publish_mini_box(placed);
    };
    // A change of place, of size or of the mini video measures again once the layout ran. The
    // clock measures each second too, so a late font that moves the box is caught.
    Effect::new(move |_| {
        let _ = (
            shown.get(),
            corner.get(),
            dragged.get(),
            mini.get(),
            mini_shows.get(),
            tick.get(),
        );
        request_animation_frame(measure);
    });
    // The width picks the pill of a phone or the bubble. It reads the window of the float once
    // it shows, and again at each resize.
    let width = RwSignal::new(crate::call_stage::width());
    let read_width = move || {
        let window = node
            .try_get_untracked()
            .flatten()
            .and_then(|el| el.owner_document())
            .and_then(|d| d.default_view());
        if window.is_some() {
            width.try_set(crate::call_stage::width_in(window));
        }
    };
    Effect::new(move |_| {
        if shown.get() {
            request_animation_frame(read_width);
        }
    });
    let on_resize = window_event_listener(leptos::ev::resize, move |_| {
        read_width();
        request_animation_frame(measure);
    });
    on_cleanup(move || {
        on_resize.remove();
        crate::call_stage::publish_mini_box(None);
    });
    view! {
        <Show when=move || shown.get()>
            <div
                node_ref=node
                class="murmure-call-float"
                role="region"
                aria-label=ambre_chrome::commands::tr!("Call in progress")
                data-mini=move || match (mini.get(), mini_shows.get()) {
                    (Mini::Folded, _) => None,
                    (Mini::Open, MiniShows::Faces) => Some("faces"),
                    (Mini::Open, MiniShows::Video) => Some("video"),
                }
                data-corner=move || corner.get().word()
                data-dragging=move || dragged.get().is_some().then_some("true")
                style:left=move || dragged.get().map(|(x, _)| format!("{x}px"))
                style:top=move || dragged.get().map(|(_, y)| format!("{y}px"))
                style:right=move || dragged.get().map(|_| "auto")
                style:bottom=move || dragged.get().map(|_| "auto")
                on:pointermove=move |ev: web_sys::PointerEvent| {
                    if dragged.get_untracked().is_some() {
                        let (x, y) = (f64::from(ev.client_x()), f64::from(ev.client_y()));
                        dragged.set(Some((x - 120.0, y - 18.0)));
                    }
                }
                on:pointerup=release
            >
                <button
                    r#type="button"
                    class="murmure-float-grip"
                    aria-label=move || ambre_chrome::commands::trf!("Back to the call of {}", channel_name.get())
                    on:click=move |_| back.run(())
                    on:pointerdown=move |ev: web_sys::PointerEvent| {
                        if ev.pointer_type() == "mouse" {
                            let (x, y) = (f64::from(ev.client_x()), f64::from(ev.client_y()));
                            dragged.set(Some((x - 120.0, y - 18.0)));
                        }
                    }
                >
                    // The pill of a phone opens on the phone of the mockup (the Murmure calls spec, the
                    // call on a phone).
                    <Show when=move || width.get() == Width::Phone>
                        <span class="murmure-float-phone" aria-hidden="true">
                            <Icon icon=icondata::LuPhone />
                        </span>
                    </Show>
                    <span class="murmure-float-channel">
                        <Show when=move || !direct.get()>
                            <span class="murmure-float-hash" aria-hidden="true">"#"</span>
                        </Show>
                        {channel_name}
                    </span>
                    <span class="murmure-float-clock">{elapsed}</span>
                    // Three dots end the grip, the mark of a handle (the Murmure calls spec).
                    <span class="murmure-float-handle" aria-hidden="true">
                        <Icon icon=icondata::LuEllipsis />
                    </span>
                </button>
                <button
                    r#type="button"
                    class="murmure-float-faces"
                    aria-label=move || match mini.get() {
                        Mini::Folded => ambre_chrome::commands::tr!("Show the video of the call"),
                        Mini::Open => ambre_chrome::commands::tr!("Hide the video of the call"),
                    }
                    aria-pressed=move || {
                        ambre_chrome::Pressed::from_bool(mini.get() == Mini::Open).aria()
                    }
                    on:click=move |_| mini.update(|m| *m = m.toggled())
                >
                    {move || {
                        faces
                            .get()
                            .into_iter()
                            .map(|(member, initials, colour, voice)| view! {
                                <span
                                    class="ambre-avatar murmure-float-face"
                                    aria-hidden="true"
                                    style:background=colour.to_string()
                                    style:color=colour.initials_ink().to_string()
                                    data-voice=(voice == Voice::Speaks).then_some("speaks")
                                >
                                    {ambre_chrome::avatar_face(Signal::stored(Some(member)), move || initials.clone())}
                                </span>
                            })
                            .collect_view()
                    }}
                </button>
                <Show when=move || mini.get() == Mini::Open>
                    // The box the render runtime draws the picture through. It holds a word
                    // alone while no video arrives, and nothing over a picture.
                    <div class="murmure-float-mini" node_ref=mini_box>
                        {move || (mini_shows.get() == MiniShows::Faces).then_some(view! {
                            <span class="murmure-float-mini-none">{ambre_chrome::commands::tr!("No video")}</span>
                        })}
                    </div>
                </Show>
                <div class="murmure-float-controls">
                    <MuteButton microphone=microphone relay=relay />
                    <DevicesChevron relay=relay of=ChevronOf::Microphone />
                    <span class="murmure-float-wide">
                        <CameraButton relay=relay />
                        <DevicesChevron relay=relay of=ChevronOf::Camera />
                        <ShareButton relay=relay />
                        <CallIcon
                            verb=Signal::stored(CallVerb::BackToCall)
                            icon=icondata::MdiArrowULeftTop
                            relay=relay
                            class="murmure-float-back"
                        />
                    </span>
                    <HangUpButton relay=relay />
                </div>
                // The bubble holds the device panel its chevrons open (the Murmure calls spec).
                <Show when=move || devices_open.get() == ambre_chrome::Openness::Open>
                    <DevicePanel phase=phase relay=relay />
                </Show>
            </div>
        </Show>
    }
}

/// The follow banner over the content, while the member follows a presenter (the Murmure calls
/// spec, section 3). It shows the face and the name of the presenter, and `Stop following`
/// clears it. It floats over the canvas, so it publishes the box it covers (`CHROME-171`).
#[component]
pub(in crate::shell) fn FollowBanner(
    /// The spaces name the presenter.
    relay: MurmureRelay,
    /// Where the banner publishes the box it covers.
    cover: RwSignal<ambre_client_core::cover::Cover>,
) -> impl IntoView {
    use ambre_client_core::cover::Surface;
    use ambre_murmure::ui::call_float::Following;
    let following = RwSignal::from(crate::call_stage::following());
    let presenter = Signal::derive(move || following.get().presenter());
    let node = NodeRef::<leptos::html::Div>::new();
    ambre_chrome::cover::watch_fixed(node, Surface::FollowBanner, cover);
    Effect::new(move |_| {
        if presenter.get().is_some() {
            request_animation_frame(move || {
                ambre_chrome::cover::measure_fixed(node, Surface::FollowBanner, cover);
            });
        } else {
            ambre_chrome::cover::clear(cover, Surface::FollowBanner);
        }
    });
    #[cfg(feature = "chrome-gallery")]
    shots::follow_by_name(relay, following);
    let name = move || {
        presenter
            .get()
            .and_then(|user| relay.member_name(user))
            .map(Validated::into_string)
            .unwrap_or_default()
    };
    // The banner names the presenter by the first word of their name, as the mockup does
    // (the Murmure calls spec, present a document). The face keeps the initials of the whole
    // name.
    let first = move || {
        presenter
            .get()
            .and_then(|user| relay.member_name(user))
            .map(|name| ambre_murmure::ui::call_videos::first_name(&name).into_string())
            .unwrap_or_default()
    };
    let colour = move || presenter.get().map(|u| ambre_draw::peer_rgb(&u));
    let ground = move || colour().map(|c| c.to_string());
    // The ink reads on the colour (`PROFILE-010`).
    let ink = move || colour().map(|c| c.initials_ink().to_string());
    // The slot stays mounted: the banner needs a parent to mount into once a presenter is set.
    // The slot adds no box of its own.
    view! {
        <div class="murmure-follow-slot">
            {move || {
                presenter.get().map(|_| view! {
                    <div node_ref=node class="murmure-follow" role="status">
                        <span class="ambre-avatar murmure-follow-face" aria-hidden="true" style:background=ground style:color=ink>
                            {ambre_chrome::avatar_face(presenter, move || ambre_chrome::avatar_initials(&name()))}
                        </span>
                        <span class="murmure-follow-text">
                            {move || ambre_chrome::commands::tr!("You are following ")}
                            <b>{first}</b>
                            // A phone has no room for the word (the Murmure calls spec).
                            <span class="murmure-follow-presenting">
                                {move || ambre_chrome::commands::tr!(" \u{b7} presenting")}
                            </span>
                        </span>
                        <button
                            r#type="button"
                            class="murmure-follow-stop"
                            on:click=move |_| following.set(Following::Free)
                        >
                            {move || ambre_chrome::commands::tr!("Stop following")}
                        </button>
                    </div>
                })
            }}
        </div>
    }
}
