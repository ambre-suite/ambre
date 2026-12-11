//! The client of a call on the UI thread (`ambre-spec-call-media.md section 3`, the client of
//! a call).
//!
//! The UI thread holds what only a page holds: the microphone and the peer connection to the
//! SFU (`ARCH-005`). A join spawns the call worker and gives it, and the Sync worker, the two
//! ends of one message channel. The Sync worker hands the sender keys on it, so no key enters
//! the Main instance (`CALL-064`). Each sender and each receiver of the peer connection takes
//! a transform that runs in the call worker. A sender takes it before its track, so no chunk
//! leaves in the clear (`CALL-001`, `CALL-011`).
//!
//! The Sync worker holds the socket of the SFU. So the session descriptions and the TURN
//! servers cross the worker hop, and this module reads them on arrival. The peer connection
//! opens no data channel (`CALL-010`), and the SFU is its one peer (`CALL-008`, `CALL-009`).
//!
//! A call gesture opens the microphone before anything else. A refusal sends no command, so
//! no seat and no call message follow, and the header shows why (`CALL-076`).
//! A mute disables the track and keeps it on its sender, so the SFU reads a silence
//! (`CALL-075`, `ZK-025`).
//!
//! A change of microphone opens the new one first, then replaces the track on the sender. So
//! the encoder and the transform run through it (`CALL-078`, `CALL-079`). Each audio slot plays
//! through an element of its own, which the chosen speaker routes (`CALL-077`, `CALL-082`).
//!
//! Every call carries one video sender, with three VP8 encodings of the camera (`CALL-096`). A
//! join that asks for the camera opens it after the microphone, and a camera that does not open
//! leaves the call on audio alone. The camera button opens or stops the camera during a call.
//! The sender takes or gives up its track by a replace, so the session is never renegotiated
//! (`CALL-100`). Each received video takes the open transform of the camera, then plays into a
//! detached element that the render runtime draws on the canvas (`CALL-015`).
//!
//! The first share of a call adds a screen sender, with one VP8 encoding (`CALL-115`). The share
//! button asks the browser for a screen or a window from its gesture, and the sender takes the
//! track by a replace (`CALL-103`). A refused or a cancelled capture leaves the call as it was
//! (`CALL-109`). The browser that ends the track stops the share (`CALL-108`). The page marks each
//! start of a share to the SFU, through the Sync worker.
//!
//! The tenth video receiver is the screen slot of the SFU, which opens through the transform of
//! the screen. The SFU forwards the last share alone, and tells the former sharer, whose share
//! stops (`CALL-106`, `CALL-107`).
//!
//! The page numbers each receive transform. The call worker tells it the sender of a slot at
//! its first chunk (`CALL-084`). The Sync worker tells it the member of each sender. So the
//! element of the slot plays at the volume of that member (`CALL-087`). A gain set by hand opens
//! the microphone with the automatic gain off. A graph on the send side alone carries it
//! (`CALL-089`, `CALL-091`).

use std::cell::RefCell;
use std::rc::Rc;

use ambre_bus::{CallSignal, LogicEvent, PageDescription, SyncCommand};
use ambre_core::id::{Call, Channel, Id};
use ambre_core::index::Pos;
use ambre_core::{
    AudioSlots, BitsPerSecond, Bounded, CallWorkerNote, Count, FixedBytes, Instant, MediaSlot,
    Opaque, PageLoad, ParticipantVolume, Payload, SCREEN_SLOT, SlotSender, Track, TransformSide,
    Validated, VideoSlots,
};
use ambre_murmure::ui::call_controls::{
    CallPhase, Camera, CameraPress, CameraRefusal, Microphone, MicrophoneRefusal, Share,
    SharePress, ShareRefusal,
};
use ambre_murmure::ui::call_devices::{DeviceChoice, DeviceIds, DeviceKind, Fallback, Resolved};
use ambre_murmure::ui::call_volumes::Gain;
use leptos::prelude::{ArcRwSignal, GetUntracked, Set, Update};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

use crate::call_devices;
use crate::call_volumes::{self, GainGraph};
use crate::platform::{post_to_worker_with_port, spawn_call_worker};

/// The microphone, the camera, the speaker and the gain of a call.
mod devices;
/// The start, the join and the leave of a call, and its seat on the SFU.
mod seat;
/// The camera and the screen share of a call.
mod share;
/// The audio and video slots of the received tracks.
mod slots;

use devices::{
    Opened, first_track, microphone, open_camera, recheck, route_or_fall_back, sent_track,
    share_refusal_of, watch_end,
};
pub(crate) use devices::{
    set_gain, switch_microphone, switch_speaker, toggle_mute, watch_level, with_graph,
};
pub use seat::leave_call;
pub(crate) use seat::{join, start};
use share::{Encoding, activate, another_screen, mark_share, stop_share};
pub(crate) use share::{toggle_camera, toggle_share};
use slots::{attach, next_slot, next_video_slot, play_at, slot_of, slot_sender};
pub(crate) use slots::{audio_receivers, camera_track, set_volume};

/// The audio element of one audio slot (`CALL-077`).
#[derive(Clone)]
struct Player {
    /// The slot, as the page numbered its receive transform.
    slot: Pos<AudioSlots>,
    /// The detached element that plays it.
    element: web_sys::HtmlAudioElement,
}

/// The width the camera opens at: the top size of the call video row of
/// `ambre-spec-budgets.md section 1`.
const CAMERA_WIDTH: u32 = 1280;
/// The height the camera opens at, from the same row.
const CAMERA_HEIGHT: u32 = 720;
/// The three encodings of the camera, lowest first, from the call video row of
/// `ambre-spec-budgets.md section 1` (`CALL-096`). Each holds the RTP stream id, the factor the
/// camera scales down by, and the bitrate cap.
const CAMERA_ENCODINGS: [(&str, f64, Count<BitsPerSecond>); 3] = [
    ("l", 4.0, Count::new(150_000)),
    ("m", 2.0, Count::new(500_000)),
    ("h", 1.0, Count::new(1_500_000)),
];

/// The widest screen the capture asks for: the call screen row of `ambre-spec-budgets.md
/// section 1`.
const SCREEN_WIDTH: u32 = 1920;
/// The tallest screen the capture asks for, from the same row.
const SCREEN_HEIGHT: u32 = 1080;
/// The frame rate the capture of the screen asks for at most, from the same row.
const SCREEN_CAPTURE_RATE: u32 = 30;
/// The one encoding of the screen: its frame rate cap and its bitrate cap, from the same row
/// (`CALL-115`).
const SCREEN_ENCODING: (u32, Count<BitsPerSecond>) = (30, Count::new(1_500_000));

/// The audio elements of a call, one per audio slot the SFU offers (`CALL-077`).
type Players = Rc<RefCell<Vec<Player>>>;

/// The call the page is in.
struct Session {
    /// The call worker, which holds the keys of this call alone.
    worker: web_sys::Worker,
    /// The signals of the Sync worker, in arrival order, for the task that drives the call, and
    /// the asks of the page to offer again.
    signals: ambre_bus::conduit::UnboundedSender<Drive>,
    /// The peer connection, once the SFU answered its TURN servers.
    pc: Option<web_sys::RtcPeerConnection>,
    /// The track of the microphone, which a mute disables (`CALL-074`).
    track: Option<web_sys::MediaStreamTrack>,
    /// The device the track of the microphone was opened for.
    microphone: DeviceChoice,
    /// The sender of the microphone, once the peer connection exists.
    sender: Option<web_sys::RtcRtpSender>,
    /// The track of the camera, while the camera goes into the call.
    camera: Option<web_sys::MediaStreamTrack>,
    /// The video sender, once the peer connection exists. The camera takes it by a replace.
    video: Option<web_sys::RtcRtpSender>,
    /// The track of the screen or the window the member shares, while it goes into the call.
    screen: Option<web_sys::MediaStreamTrack>,
    /// The transceiver of the screen, from the first share of the call on. A later share takes
    /// its sender by a replace (`CALL-112`).
    screen_sender: Option<web_sys::RtcRtpTransceiver>,
    /// The slot the next video receiver takes: the page numbers them in order.
    next_video: Pos<VideoSlots>,
    /// The audio element of each slot (`CALL-077`).
    players: Players,
    /// The speaker each element plays on.
    speaker: DeviceChoice,
    /// The slot of each receiver whose transform the page attached, numbered in order.
    receivers: Vec<(web_sys::RtcRtpReceiver, Pos<AudioSlots>)>,
    /// The graph of the gain, once a gain set by hand or the meter asked for it.
    graph: Option<GainGraph>,
}

thread_local! {
    /// The Sync worker, which the join and the session descriptions reach.
    static SYNC: RefCell<Option<web_sys::Worker>> = const { RefCell::new(None) };
    /// The launcher's writer to the Logic thread, which a leave of a channel reaches: only
    /// that thread reads the documents the sealed `meta` names (`SYNC-320`).
    static LOGIC: RefCell<Option<crate::outbox::ShellOutbox>> = const { RefCell::new(None) };
    /// The call of the page, one at a time.
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
    /// The phase of the call of the page, which the call controls of the header read.
    static PHASE: ArcRwSignal<CallPhase> = ArcRwSignal::new(CallPhase::Idle);
    /// The camera of the call of the page, which the camera button reads.
    static CAMERA: ArcRwSignal<Camera> = ArcRwSignal::new(Camera::Off);
    /// The share of a screen of the call of the page, which the share button reads.
    static SHARE: ArcRwSignal<Share> = ArcRwSignal::new(Share::Off);
    /// The channel of the call of the page, and the instant the member entered it. The bubble
    /// names the one and counts from the other (the Murmure calls spec, section 3).
    static WHERE: ArcRwSignal<Option<(Id<Channel>, Instant<PageLoad>)>> = ArcRwSignal::new(None);
}

/// The channel of the call of the page, and the instant the member entered it.
pub(crate) fn where_from() -> ArcRwSignal<Option<(Id<Channel>, Instant<PageLoad>)>> {
    WHERE.with(ArcRwSignal::clone)
}

/// The share of a screen of the call of the page, for the header (the Murmure calls spec,
/// section 3, the screen).
pub(crate) fn share() -> ArcRwSignal<Share> {
    SHARE.with(ArcRwSignal::clone)
}

/// The camera of the call of the page, for the header (the Murmure calls spec, section 3, the
/// camera).
pub(crate) fn camera() -> ArcRwSignal<Camera> {
    CAMERA.with(ArcRwSignal::clone)
}

/// The phase of the call of the page, for the header (the Murmure calls spec).
pub(crate) fn phase() -> ArcRwSignal<CallPhase> {
    PHASE.with(ArcRwSignal::clone)
}

/// Gives the call client the Sync worker the page spawned, and the launcher's writer to the
/// Logic thread. Then listens for a change of the device list of the browser.
pub(crate) fn install(sync: &web_sys::Worker, logic: &crate::outbox::ShellOutbox) {
    SYNC.with(|slot| *slot.borrow_mut() = Some(sync.clone()));
    LOGIC.with(|slot| *slot.borrow_mut() = Some(logic.clone()));
    if let Some(devices) = web_sys::window().and_then(|w| w.navigator().media_devices().ok()) {
        let on_change = Closure::<dyn FnMut()>::new(recheck);
        let _ = devices
            .add_event_listener_with_callback("devicechange", on_change.as_ref().unchecked_ref());
        // The page lives as long as the listener.
        on_change.forget();
    }
}

/// Posts `cmd` to the Sync worker, with `port` in the transfer list when one is given.
fn to_sync(cmd: &SyncCommand, port: Option<&web_sys::MessagePort>) {
    let Ok(bytes) = postcard::to_allocvec(cmd) else {
        tracing::error!("[Call] failed to encode {cmd:?}");
        return;
    };
    SYNC.with(|slot| {
        if let Some(sync) = slot.borrow().as_ref() {
            post_to_worker_with_port(sync, &Payload::new(bytes), port);
        }
    });
}

/// Takes the event `event` of the Sync worker when it is a signal of a call, and answers
/// whether it took it. A call signal never reaches the Logic thread.
pub(crate) fn heard(event: LogicEvent) -> Option<LogicEvent> {
    let LogicEvent::Call(signal) = event else {
        return Some(event);
    };
    SESSION.with(|slot| {
        if let Some(session) = slot.borrow().as_ref() {
            let _ = session.signals.send(Drive::Signal(signal));
        }
    });
    None
}

/// Hands the screen `track` to the screen sender of the call, by a replace. The browser that
/// ends the track stops the share (`CALL-108`). A call that ended meanwhile stops the track.
async fn send_screen(track: web_sys::MediaStreamTrack) {
    // The first share of the call adds the screen transceiver. It then asks the drive to offer
    // again: one renegotiation, and none for a later share (`CALL-112`). A share before the peer
    // connection exists rides its first offer.
    let sender = SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let session = slot.as_mut()?;
        session.screen = Some(Clone::clone(&track));
        if session.screen_sender.is_none()
            && let Some(pc) = session.pc.as_ref()
        {
            session.screen_sender = screen_transceiver(pc, &session.worker);
            let _ = session.signals.send(Drive::Offer);
        }
        Some(
            session
                .screen_sender
                .as_ref()
                .map(web_sys::RtcRtpTransceiver::sender),
        )
    });
    let Some(sender) = sender else {
        track.stop();
        return;
    };
    let on_end = {
        let ended = Clone::clone(&track);
        Closure::<dyn FnMut()>::new(move || {
            let current = SESSION.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .is_some_and(|session| session.screen.as_ref() == Some(&ended))
            });
            if current {
                stop_share(Share::Off);
            }
        })
    };
    // The handler attribute, not a listener: Firefox 160 calls no listener of a captured screen
    // track, and calls its `onended`.
    track.set_onended(Some(on_end.as_ref().unchecked_ref()));
    // The track lives for one share at most, and its handler with it.
    on_end.forget();
    SHARE.with(|share| share.set(Share::On));
    // A sender not made yet takes the screen from the session when the peer connection opens.
    if let Some(sender) = sender {
        activate(&sender, Encoding::Active).await;
        let _ = JsFuture::from(sender.replace_track(Some(&track))).await;
        mark_share();
    }
}

/// Hands the Sync worker the choice of videos of the page, which it writes on the socket of the
/// SFU alone (`CALL-132`).
pub(crate) fn choose_videos(choice: ambre_protocol::signaling::VideoChoice) {
    to_sync(&SyncCommand::ChooseVideos(choice), None);
}

/// The peer connection to the SFU, under the TURN servers `servers`. Its one sender takes
/// the transform of the call worker, then the microphone (`CALL-011`). Each receiver the SFU
/// adds takes the open transform as it arrives, and plays in an audio element of its own.
/// The configuration of a peer connection that gathers through `servers`, the TURN servers the
/// SFU minted a credential for.
fn configuration(
    servers: &[ambre_protocol::signaling::IceServer],
) -> Option<web_sys::RtcConfiguration> {
    let config = web_sys::RtcConfiguration::new();
    let servers = serde_json::to_string(servers)
        .ok()
        .and_then(|text| js_sys::JSON::parse(&text).ok())?;
    config.set_ice_servers(&servers);
    Some(config)
}

fn connect(
    worker: &web_sys::Worker,
    servers: &[ambre_protocol::signaling::IceServer],
) -> Option<web_sys::RtcPeerConnection> {
    let (track, players) = SESSION.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|session| (session.track.clone(), Rc::clone(&session.players)))
    })?;
    let mic = web_sys::MediaStream::new().ok()?;
    if let Some(track) = track.as_ref() {
        mic.add_track(track);
    }
    let config = configuration(servers)?;
    let pc = web_sys::RtcPeerConnection::new_with_configuration(&config).ok()?;
    let init = web_sys::RtcRtpTransceiverInit::new();
    init.set_direction(web_sys::RtcRtpTransceiverDirection::Sendrecv);
    init.set_streams(&js_sys::Array::of1(&mic));
    // The encoder of the sender stays under the constant bitrate the SFU asks, a second bound
    // on the size of each frame (`CALL-067`).
    let encoding = js_sys::Object::new();
    js_sys::Reflect::set(
        &encoding,
        &"maxBitrate".into(),
        &ambre_core::AUDIO_BITRATE.get().into(),
    )
    .ok()?;
    js_sys::Reflect::set(
        &init,
        &"sendEncodings".into(),
        &js_sys::Array::of1(&encoding),
    )
    .ok()?;
    let transceiver = pc.add_transceiver_with_str_and_init("audio", &init);
    let sender = transceiver.sender();
    if attach(&sender, worker, TransformSide::Send, Track::Audio, None).is_none() {
        tracing::error!("[Call] the browser has no chunk transform: no audio is sent");
        pc.close();
        return None;
    }
    let receiver = transceiver.receiver();
    let first = next_slot(&receiver);
    attach(
        &receiver,
        worker,
        TransformSide::Receive,
        Track::Audio,
        first.map(MediaSlot::Audio),
    );
    let Some(video) = video_sender(&pc, worker) else {
        tracing::error!("[Call] the video sender did not open: no call is held");
        pc.close();
        return None;
    };
    // The screen transceiver waits for the first share: an idle second video section keeps
    // Firefox from raising the layers of the camera (`CALL-112`). A share pressed before this
    // peer connection rides its first offer.
    let shares = SESSION.with(|slot| slot.borrow().as_ref().is_some_and(|s| s.screen.is_some()));
    let screen_sender = if shares {
        screen_transceiver(&pc, worker)
    } else {
        None
    };
    // A gain set by hand sends the output of its graph, and the automatic gain the capture.
    let sent = sent_track(track.as_ref());
    // The track comes after the transform, so the first chunk is sealed too.
    let _ = sender.replace_track(sent.as_ref());
    let (camera, screen) = SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(session) = slot.as_mut() else {
            return (None, None);
        };
        session.sender = Some(sender.clone());
        session.video = Some(video.clone());
        session.screen_sender = screen_sender.clone();
        session.pc = Some(pc.clone());
        (session.camera.clone(), session.screen.clone())
    });
    if let Some(camera) = camera {
        // The track comes after the transform, so the first chunk of the camera is sealed too.
        let _ = video.replace_track(Some(&camera));
    }
    if let (Some(screen), Some(transceiver)) = (screen, screen_sender) {
        let sender = transceiver.sender();
        wasm_bindgen_futures::spawn_local(async move {
            activate(&sender, Encoding::Active).await;
            let _ = JsFuture::from(sender.replace_track(Some(&screen))).await;
            mark_share();
        });
    }
    let on_track = {
        let worker = worker.clone();
        let players = Rc::clone(&players);
        Closure::<dyn FnMut(web_sys::RtcTrackEvent)>::new(move |e: web_sys::RtcTrackEvent| {
            let receiver = e.receiver();
            let attached = js_sys::Reflect::get(&receiver, &"transform".into())
                .is_ok_and(|t| !t.is_null() && !t.is_undefined());
            // A video slot opens through the transform of the camera. A detached element plays
            // it, and the render runtime draws its picture on the canvas: no element enters the
            // page (`CALL-015`).
            // The tenth video slot is the screen slot of the SFU: it opens through the transform
            // of the screen alone (`CALL-110`).
            if e.track().kind() != "audio" {
                if !attached && let Some(slot) = next_video_slot() {
                    let track = if slot == SCREEN_SLOT {
                        Track::Screen
                    } else {
                        Track::Camera
                    };
                    // The call worker tells the page the sender of the slot. Its picture then
                    // draws in the tile of its member (the Murmure calls spec, section 3).
                    let named = Some(MediaSlot::Video(slot));
                    // A slot whose transform did not attach shows nothing: its decoder would
                    // read what the SFU sends, unopened (`CALL-146`, audit `N40`).
                    if attach(&receiver, &worker, TransformSide::Receive, track, named).is_none() {
                        e.track().stop();
                        return;
                    }
                    ambre_canvas::video::show(slot, &e.track());
                }
                return;
            }
            let slot = if attached {
                slot_of(&receiver)
            } else {
                let slot = next_slot(&receiver);
                let attached = attach(
                    &receiver,
                    &worker,
                    TransformSide::Receive,
                    Track::Audio,
                    slot.map(MediaSlot::Audio),
                );
                // A slot whose transform did not attach plays nothing (`CALL-146`, audit
                // `N40`).
                if attached.is_none() {
                    e.track().stop();
                    return;
                }
                slot
            };
            let Some(slot) = slot else {
                return;
            };
            // A detached element plays each slot: the browser cancels the echo of what a
            // stream plays, and no element enters the page. The element has a volume and an
            // output of its own (`CALL-077`).
            let player = web_sys::HtmlAudioElement::new().ok();
            if let (Ok(stream), Some(player)) = (web_sys::MediaStream::new(), player) {
                stream.add_track(&e.track());
                player.set_autoplay(true);
                player.set_src_object(Some(&stream));
                // A note may come before the element: the slot plays at the volume it carries.
                player.set_volume(f64::from(call_volumes::volume_of(slot).get()));
                let speaker = SESSION.with(|slot| {
                    slot.borrow()
                        .as_ref()
                        .map(|session| session.speaker.clone())
                });
                if let Some(speaker) = speaker.filter(|s| *s != DeviceChoice::Default) {
                    // A slot that arrives after the choice plays on it too (`CALL-082`).
                    route_or_fall_back(player.clone(), speaker);
                }
                let _ = player.play();
                players.borrow_mut().push(Player {
                    slot,
                    element: player,
                });
            }
        })
    };
    pc.set_ontrack(Some(on_track.as_ref().unchecked_ref()));
    // The peer connection lives for the call, and its track handler with it.
    on_track.forget();
    Some(pc)
}

/// The video sender of `pc`: three VP8 encodings of the camera, with the seal transform of the
/// call worker and no track yet (`CALL-096`). A camera takes it by a replace, so the session is
/// never renegotiated for it.
fn video_sender(
    pc: &web_sys::RtcPeerConnection,
    worker: &web_sys::Worker,
) -> Option<web_sys::RtcRtpSender> {
    let encodings = js_sys::Array::new();
    for (rid, down, cap) in CAMERA_ENCODINGS {
        let encoding = js_sys::Object::new();
        js_sys::Reflect::set(&encoding, &"rid".into(), &rid.into()).ok()?;
        js_sys::Reflect::set(&encoding, &"scaleResolutionDownBy".into(), &down.into()).ok()?;
        js_sys::Reflect::set(&encoding, &"maxBitrate".into(), &cap.get().into()).ok()?;
        encodings.push(&encoding);
    }
    let init = web_sys::RtcRtpTransceiverInit::new();
    init.set_direction(web_sys::RtcRtpTransceiverDirection::Sendonly);
    js_sys::Reflect::set(&init, &"sendEncodings".into(), &encodings).ok()?;
    let sender = pc
        .add_transceiver_with_str_and_init("video", &init)
        .sender();
    attach(&sender, worker, TransformSide::Send, Track::Camera, None)?;
    Some(sender)
}

/// The screen transceiver of `pc`, which the first share of a call adds. It holds one VP8
/// encoding, capped at the frame rate and the bitrate of the call screen row (`CALL-115`). Its sender holds the
/// seal transform of the screen and no track yet. Each share takes the sender by a replace, so no
/// later share renegotiates (`CALL-103`, `CALL-112`).
fn screen_transceiver(
    pc: &web_sys::RtcPeerConnection,
    worker: &web_sys::Worker,
) -> Option<web_sys::RtcRtpTransceiver> {
    let (frame_rate, bitrate) = SCREEN_ENCODING;
    let encoding = js_sys::Object::new();
    js_sys::Reflect::set(&encoding, &"maxFramerate".into(), &frame_rate.into()).ok()?;
    js_sys::Reflect::set(&encoding, &"maxBitrate".into(), &bitrate.get().into()).ok()?;
    let init = web_sys::RtcRtpTransceiverInit::new();
    init.set_direction(web_sys::RtcRtpTransceiverDirection::Sendonly);
    js_sys::Reflect::set(
        &init,
        &"sendEncodings".into(),
        &js_sys::Array::of1(&encoding),
    )
    .ok()?;
    let transceiver = pc.add_transceiver_with_str_and_init("video", &init);
    attach(
        &transceiver.sender(),
        worker,
        TransformSide::Send,
        Track::Screen,
        None,
    )?;
    Some(transceiver)
}

/// Sets `sdp` of `kind` as the remote description of `pc`, or answers `None` when the peer
/// connection refuses it.
async fn remote(
    pc: &web_sys::RtcPeerConnection,
    kind: web_sys::RtcSdpType,
    sdp: &Validated<ambre_protocol::signaling::SessionDescription>,
) -> Option<()> {
    let init = web_sys::RtcSessionDescriptionInit::new(kind);
    init.set_sdp(sdp.as_str());
    JsFuture::from(pc.set_remote_description(&init))
        .await
        .ok()
        .map(|_| ())
}

/// Sets the local description of `pc` from `made`, an offer or an answer, and answers its
/// text.
async fn local(
    pc: &web_sys::RtcPeerConnection,
    made: js_sys::Promise,
) -> Option<Validated<ambre_protocol::signaling::SessionDescription>> {
    let made = JsFuture::from(made).await.ok()?;
    let init: web_sys::RtcSessionDescriptionInit = made.unchecked_into();
    JsFuture::from(pc.set_local_description(&init)).await.ok()?;
    let sdp = pc.local_description()?.sdp();
    Validated::parse(sdp).ok()
}

/// Where the page stands with an ICE restart under a fresh TURN credential (`CALL-156`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Restart {
    /// No restart is owed.
    Settled,
    /// A fresh credential came: the next offer restarts ICE.
    Due,
    /// The offer that restarts ICE left, and waits for its answer.
    Offered,
}

/// Offers with an ICE restart when one is due and no offer is in flight. The fresh
/// credential of the configuration then opens the new allocation, so a relayed call holds
/// past the expiry of its first credential (audit `P60`).
async fn offer_restart(pc: &web_sys::RtcPeerConnection, restart: &mut Restart) {
    if *restart != Restart::Due || pc.signaling_state() != web_sys::RtcSignalingState::Stable {
        return;
    }
    let options = web_sys::RtcOfferOptions::new();
    options.set_ice_restart(true);
    if let Some(offer) = local(pc, pc.create_offer_with_rtc_offer_options(&options)).await {
        *restart = Restart::Offered;
        to_sync(
            &SyncCommand::CallDescription(PageDescription::Offer(offer)),
            None,
        );
    }
}

/// What drives the call. It is a signal of the Sync worker, or an ask of the page to offer again
/// once it added the screen transceiver (`CALL-112`).
enum Drive {
    Signal(CallSignal),
    Offer,
}

/// Offers again when the screen transceiver waits for its section and no offer is in flight.
/// The SFU drops an offer that crosses its own, so an answer to the SFU checks again.
async fn offer_screen(pc: &web_sys::RtcPeerConnection) {
    let waits = SESSION.with(|slot| {
        slot.borrow()
            .as_ref()
            .and_then(|s| s.screen_sender.as_ref())
            .is_some_and(|t| t.mid().is_none())
    });
    if waits
        && pc.signaling_state() == web_sys::RtcSignalingState::Stable
        && let Some(offer) = local(pc, pc.create_offer()).await
    {
        to_sync(
            &SyncCommand::CallDescription(PageDescription::Offer(offer)),
            None,
        );
    }
}

/// Drives the call: the peer connection comes up with the TURN servers, then answers each
/// session description of the SFU in turn. The first share offers again once (`CALL-112`). An
/// offer of the SFU that crosses it rolls it back: the page answers, then offers again. The end
/// of the call closes it.
///
/// A later credential of the SFU replaces the TURN servers of the configuration, then the
/// page offers with an ICE restart (`CALL-156`). An offer of the SFU that crosses it rolls it
/// back, so the page offers it again once it answered.
async fn drive(worker: web_sys::Worker, rx: ambre_bus::conduit::Receiver<Drive>) {
    let mut pc: Option<web_sys::RtcPeerConnection> = None;
    let mut restart = Restart::Settled;
    while let Ok(drive) = rx.recv().await {
        let signal = match drive {
            Drive::Signal(signal) => signal,
            Drive::Offer => {
                if let Some(pc) = pc.as_ref() {
                    offer_screen(pc).await;
                }
                continue;
            }
        };
        match (signal, pc.as_ref()) {
            (CallSignal::Ice(servers), None) => {
                pc = connect(&worker, &servers);
                if let Some(pc) = pc.as_ref()
                    && let Some(offer) = local(pc, pc.create_offer()).await
                {
                    to_sync(
                        &SyncCommand::CallDescription(PageDescription::Offer(offer)),
                        None,
                    );
                }
            }
            (CallSignal::Ice(servers), Some(pc)) => {
                if let Some(config) = configuration(&servers)
                    && pc.set_configuration_with_configuration(&config).is_ok()
                {
                    restart = Restart::Due;
                }
                offer_restart(pc, &mut restart).await;
            }
            (CallSignal::Offer(sdp), Some(pc)) => {
                // An offer of the page still in flight rolls back here: the SFU dropped it.
                if restart == Restart::Offered {
                    restart = Restart::Due;
                }
                if remote(pc, web_sys::RtcSdpType::Offer, &sdp).await.is_some()
                    && let Some(answer) = local(pc, pc.create_answer()).await
                {
                    to_sync(
                        &SyncCommand::CallDescription(PageDescription::Answer(answer)),
                        None,
                    );
                }
                offer_restart(pc, &mut restart).await;
                offer_screen(pc).await;
            }
            (CallSignal::Answer(sdp), Some(pc)) => {
                if remote(pc, web_sys::RtcSdpType::Answer, &sdp)
                    .await
                    .is_some()
                    && restart == Restart::Offered
                {
                    restart = Restart::Settled;
                }
                offer_restart(pc, &mut restart).await;
                offer_screen(pc).await;
            }
            (CallSignal::Ended, _) => break,
            (CallSignal::Admitted { sender, member }, _) => {
                for (slot, volume) in call_volumes::admitted(sender, member) {
                    play_at(slot, volume);
                }
                // Another member in the call answered its ring (the Murmure calls spec).
                crate::call_ring::admitted(member);
            }
            (CallSignal::Departed(sender), _) => call_volumes::departed(sender),
            // A later share took the screen of the room: the share of this page stops
            // (`CALL-107`).
            (CallSignal::ShareTakenOver, _) => another_screen(),
            // The share that held the screen of the room stopped: the screen slot keeps its last
            // picture, and no longer counts it as live.
            (CallSignal::ScreenEnded, _) => ambre_canvas::video::ended(SCREEN_SLOT),
            // A signal out of turn: the SFU sends none.
            (CallSignal::Offer(_) | CallSignal::Answer(_), None) => {}
        }
    }
    if let Some(pc) = pc {
        pc.close();
    }
    crate::call_ring::hung_up();
    let ended = SESSION.with(|slot| {
        slot.borrow_mut()
            .take_if(|session| session.worker == worker)
    });
    if let Some(session) = ended {
        if let Some(track) = session.track {
            track.stop();
        }
        if let Some(camera) = session.camera {
            camera.stop();
        }
        if let Some(screen) = session.screen {
            screen.stop();
        }
        if let Some(graph) = session.graph {
            graph.close();
        }
        for player in session.players.borrow().iter() {
            let _ = player.element.pause();
            player.element.set_src_object(None);
        }
    }
    ambre_canvas::video::forget_all();
    CAMERA.with(|camera| camera.set(Camera::Off));
    SHARE.with(|share| share.set(Share::Off));
    call_volumes::forget();
    crate::call_stage::forget();
    call_devices::forget_fallback();
    PHASE.with(|phase| {
        phase.update(|phase| {
            if matches!(phase, CallPhase::InCall(_)) {
                *phase = CallPhase::Idle;
            }
        });
    });
}
