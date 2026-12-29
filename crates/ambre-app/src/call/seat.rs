//! A call starts or joins from a gesture, opens its microphone first, then
//! takes its seat. A leave ends the session, and the ports of the call worker
//! go to it once it is spawned.

use super::*;

/// Joins the call `call` of the channel `channel`. A page in a call joins no second one, and
/// an id that does not parse joins nothing. A belt calls it from the page with no gesture
/// (`CALL-065`).
#[wasm_bindgen]
pub fn join_call(call: &str, channel: &str) {
    let (Ok(call), Ok(channel)) = (
        Id::<Call>::parse_str(call),
        Id::<Channel>::parse_str(channel),
    ) else {
        tracing::warn!("[Call] a join names no call or no channel");
        return;
    };
    join(call, channel);
}

/// Joins the call `call` of the channel `channel` with the camera on. A belt calls this from the
/// page with no gesture (`CALL-065`); a member presses the camera button once in the call.
#[wasm_bindgen]
pub fn join_video_call(call: &str, channel: &str) {
    let (Ok(call), Ok(channel)) = (
        Id::<Call>::parse_str(call),
        Id::<Channel>::parse_str(channel),
    ) else {
        tracing::warn!("[Call] a join names no call or no channel");
        return;
    };
    open(call, channel, Opening::Join, WithCamera::On);
}

/// Starts a call in the channel `channel` with the camera on, and answers its identifier, as
/// [`start_call`] does. A belt calls it from the page, with no gesture.
#[wasm_bindgen]
pub fn start_video_call(channel: &str) -> String {
    let Ok(channel) = Id::<Channel>::parse_str(channel) else {
        tracing::warn!("[Call] a start names no channel");
        return String::new();
    };
    start_with(channel, WithCamera::On)
        .map(|call| call.to_string())
        .unwrap_or_default()
}

/// Starts a call in the channel `channel`, and answers its identifier, empty when the id
/// does not parse or the page is in a call. The relay creates the call, and the Logic thread
/// posts its call message once the relay seats this session (the Murmure calls spec). A
/// refused microphone starts nothing under the identifier (`CALL-076`). A belt calls it from
/// the page, with no gesture.
#[wasm_bindgen]
pub fn start_call(channel: &str) -> String {
    let Ok(channel) = Id::<Channel>::parse_str(channel) else {
        tracing::warn!("[Call] a start names no channel");
        return String::new();
    };
    start(channel)
        .map(|call| call.to_string())
        .unwrap_or_default()
}

/// Starts a call in `channel`, from the call button of the header (the Murmure calls spec),
/// and answers its identifier. A page in a call, or one that asks for the microphone, starts none.
pub(crate) fn start(channel: Id<Channel>) -> Option<Id<Call>> {
    start_with(channel, WithCamera::Off)
}

/// Starts a call in `channel`, with the camera on or off, and answers its identifier.
fn start_with(channel: Id<Channel>, camera: WithCamera) -> Option<Id<Call>> {
    if !PHASE.with(|phase| phase.get_untracked().accepts_a_gesture()) {
        return None;
    }
    // Each start mints its own identifier, so two racing starts make two calls
    // (the Murmure calls spec). The random bits of the identifier come from the generator of the OS.
    let call = Id::<Call>::mint();
    open(call, channel, Opening::Start, camera);
    Some(call)
}

/// Joins the call `call` of `channel` from its call message (the Murmure calls spec).
pub(crate) fn join(call: Id<Call>, channel: Id<Channel>) {
    open(call, channel, Opening::Join, WithCamera::Off);
}

/// Whether a join opens the camera.
#[derive(Clone, Copy)]
pub(super) enum WithCamera {
    Off,
    On,
}

/// Whether the page starts its call or joins one that runs.
#[derive(Clone, Copy)]
pub(super) enum Opening {
    Join,
    Start,
}

/// Opens the call `call` of `channel` on this page: the microphone, then the call worker, then
/// the command that joins or starts it. A page in a call, or one that asks for the microphone,
/// opens no second one. A refused microphone ends the steps before the call worker, so no
/// command leaves the page (`CALL-076`). The camera opens after the microphone when `camera`
/// asks for it, and a camera that does not open leaves the call on audio alone.
pub(super) fn open(call: Id<Call>, channel: Id<Channel>, opening: Opening, camera: WithCamera) {
    if SESSION.with(|slot| slot.borrow().is_some()) {
        return;
    }
    let accepted = PHASE.with(|phase| {
        let accepts = phase.get_untracked().accepts_a_gesture();
        if accepts {
            phase.set(CallPhase::Asking);
        }
        accepts
    });
    if !accepted {
        return;
    }
    crate::call_ring::clear_notice();
    WHERE.with(|w| w.set(Some((channel, crate::host::now()))));
    let chosen = call_devices::choice(DeviceKind::Microphone).get_untracked();
    // The audio-only switch opens no camera, even for a video call (the Murmure calls spec,
    // audio only).
    let camera = match call_devices::audio_only().get_untracked() {
        AudioOnly::On => WithCamera::Off,
        AudioOnly::Off => camera,
    };
    wasm_bindgen_futures::spawn_local(async move {
        match microphone(&chosen).await {
            Ok(opened) => {
                let camera = match camera {
                    WithCamera::On => match open_camera().await {
                        Ok(track) => {
                            CAMERA.with(|camera| camera.set(Camera::On));
                            Some(track)
                        }
                        Err(refusal) => {
                            CAMERA.with(|camera| camera.set(Camera::Refused(refusal)));
                            None
                        }
                    },
                    WithCamera::Off => None,
                };
                PHASE.with(|phase| phase.set(CallPhase::InCall(Microphone::Live)));
                if let Some(gone) = opened.fell_back {
                    call_devices::fell_back(gone);
                }
                seat(call, channel, opening, opened, camera);
                // The grant names the devices, so the panel lists them now.
                call_devices::refresh().await;
            }
            Err(refusal) => {
                tracing::warn!("[Call] no microphone ({refusal:?}): no call opens");
                PHASE.with(|phase| phase.set(CallPhase::Refused(refusal)));
                // No call rang the other member, so none waits for an answer (`MURMURE-602`).
                crate::call_ring::hung_up();
            }
        }
    });
}

/// Spawns the call worker of `call` once the page holds the microphone `opened`, and the camera
/// `camera` when it opened. Then it hands the call worker and the Sync worker the command that
/// joins or starts the call.
fn seat(
    call: Id<Call>,
    channel: Id<Channel>,
    opening: Opening,
    opened: Opened,
    camera: Option<web_sys::MediaStreamTrack>,
) {
    let worker = spawn_call_worker();
    let (signals, rx) = ambre_bus::conduit::unbounded::<Drive>();
    let on_note = {
        let worker = worker.clone();
        Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |e: web_sys::MessageEvent| {
            if let Some(note) = slot_sender(&e.data()) {
                // An audio slot that carries a new sender plays at the volume of its member at
                // once (`CALL-088`). A video slot moves its picture to the tile of its member
                // (the Murmure calls spec, section 3, the video region).
                if let (MediaSlot::Audio(slot), Some(volume)) =
                    (note.slot, call_volumes::carried(note))
                {
                    play_at(slot, volume);
                }
                return;
            }
            let note = e
                .data()
                .as_f64()
                .and_then(|n| u8::try_from(n as u32).ok())
                .and_then(CallWorkerNote::from_byte);
            match note {
                Some(CallWorkerNote::Ready) => hand_ports(&worker, call, channel, opening),
                // The keys are gone with the call: the instance goes too.
                Some(CallWorkerNote::Erased) => worker.terminate(),
                Some(CallWorkerNote::Oversize) => {
                    tracing::warn!("[Call] the encoder handed a frame past the chunk size");
                }
                None => {}
            }
        })
    };
    worker.set_onmessage(Some(on_note.as_ref().unchecked_ref()));
    // The worker lives for the call, and its note handler with it.
    on_note.forget();
    let track = first_track(&opened.stream);
    if let Some(track) = track.as_ref() {
        watch_end(track);
    }
    SESSION.with(|slot| {
        *slot.borrow_mut() = Some(Session {
            worker: worker.clone(),
            signals,
            pc: None,
            track,
            microphone: opened.on,
            sender: None,
            camera,
            video: None,
            screen: None,
            screen_sender: None,
            next_video: Pos::<VideoSlots>::new(0),
            players: Rc::default(),
            speaker: call_devices::choice(DeviceKind::Speaker).get_untracked(),
            receivers: Vec::new(),
            graph: None,
        });
    });
    wasm_bindgen_futures::spawn_local(drive(worker, rx));
}

/// Leaves the call of the page. The Sync worker closes both sockets and hands the call
/// worker the end of the call, which drops every key of it (`CALL-029`).
#[wasm_bindgen]
pub fn leave_call() {
    to_sync(&SyncCommand::LeaveCall, None);
}

/// Leaves the channel `channel` of the space `space`, when both ids parse. The members who
/// stay read their log again, and a call of the channel switches its keys away from this
/// member (`CALL-060`). The leave goes through the Logic thread, which names the documents
/// the sealed `meta` holds (`SYNC-320`), and hears the answer of the relay. The control of a
/// channel that leaves it lands with the members of a channel; a belt calls this from the
/// page.
#[wasm_bindgen]
pub fn leave_channel(space: &str, channel: &str) {
    let (Ok(space_id), Ok(channel_id)) = (
        Id::<ambre_core::id::Space>::parse_str(space),
        Id::<Channel>::parse_str(channel),
    ) else {
        tracing::warn!("[Call] a leave names no space or no channel");
        return;
    };
    let command = ambre_logic::app::LogicCommand::Space {
        space_id,
        command: ambre_murmure::message::SpaceCommand::LeaveChannel { channel_id },
    };
    LOGIC.with(|slot| {
        if let Some(logic) = slot.borrow().as_ref() {
            let _ = logic.send(command);
        }
    });
}

/// Leaves the space `space`, when the id parses. The members who stay owe the rotation of its
/// key (`SYNC-127`). No control of the page leaves a space yet, so a belt calls this from the
/// page. A release build carries none of it, as it carries no development sign-in.
#[cfg(feature = "dev-login")]
#[wasm_bindgen]
pub fn leave_space(space: &str) {
    let Ok(space_id) = Id::<ambre_core::id::Space>::parse_str(space) else {
        tracing::warn!("[Call] a leave names no space");
        return;
    };
    let command = ambre_logic::app::LogicCommand::Rest {
        id: ambre_bus::next_request(),
        cmd: ambre_bus::RestCommand::LeaveDocument {
            document_id: space_id.document_id(),
        },
    };
    LOGIC.with(|slot| {
        if let Some(logic) = slot.borrow().as_ref() {
            let _ = logic.send(command);
        }
    });
}

/// Gives the two ends of one message channel to the call worker and the Sync worker, with
/// the join. The keys then cross between the two workers alone (`CALL-064`).
fn hand_ports(worker: &web_sys::Worker, call: Id<Call>, channel: Id<Channel>, opening: Opening) {
    let Ok(channel_pair) = web_sys::MessageChannel::new() else {
        tracing::error!("[Call] no message channel for the keys of the call");
        return;
    };
    let to_worker = channel_pair.port2();
    if worker
        .post_message_with_transfer(&JsValue::NULL, &js_sys::Array::of1(&to_worker))
        .is_err()
    {
        tracing::error!("[Call] the port did not reach the call worker");
        return;
    }
    let command = match opening {
        Opening::Join => SyncCommand::JoinCall { call, channel },
        Opening::Start => SyncCommand::StartCall { call, channel },
    };
    to_sync(&command, Some(&channel_pair.port1()));
    // A browser whose switch is on starts each call with no video. The choice waits in the
    // Sync worker for the first offer (the Murmure calls spec, audio only; `CALL-132`).
    if call_devices::audio_only().get_untracked() == AudioOnly::On {
        to_sync(&SyncCommand::ChooseVideos(VideoChoice::none()), None);
    }
}
