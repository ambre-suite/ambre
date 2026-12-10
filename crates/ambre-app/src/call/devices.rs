//! The devices of a call. A change of microphone opens the new one first,
//! then replaces the track on the sender. A refusal of the browser reads as
//! the reason the header shows.

use super::*;

/// Mutes the microphone of the call, or unmutes it. The track stays on its sender, disabled, so
/// the browser encodes silence at the rate and the size of speech (`CALL-074`, `CALL-075`). No
/// command leaves the page: the relay and the SFU hear of no mute (`ZK-025`).
pub(crate) fn toggle_mute() {
    let Some(microphone) = PHASE.with(|phase| match phase.get_untracked() {
        CallPhase::InCall(microphone) => Some(microphone.toggled()),
        CallPhase::Idle | CallPhase::Asking | CallPhase::Refused(_) => None,
    }) else {
        return;
    };
    SESSION.with(|slot| {
        if let Some(track) = slot.borrow().as_ref().and_then(|s| s.track.as_ref()) {
            track.set_enabled(microphone == Microphone::Live);
        }
    });
    PHASE.with(|phase| phase.set(CallPhase::InCall(microphone)));
}

/// A microphone the page opened.
pub(super) struct Opened {
    /// The stream of its one track.
    pub(super) stream: web_sys::MediaStream,
    /// The device it was opened for.
    pub(super) on: DeviceChoice,
    /// The chosen microphone, when it was gone and the default one serves (`CALL-081`).
    pub(super) fell_back: Option<Fallback>,
}

/// The microphone `choice` names, with the echo canceller and the noise filter of the browser
/// on. Its automatic gain is on unless a gain is set by hand. A chosen device the browser no
/// longer has gives way to the default one (`CALL-081`). A failure answers the refusal it names (the Murmure calls spec).
pub(super) async fn microphone(choice: &DeviceChoice) -> Result<Opened, MicrophoneRefusal> {
    let Some(id) = choice.stored() else {
        return capture(None).await.map(|stream| Opened {
            stream,
            on: DeviceChoice::Default,
            fell_back: None,
        });
    };
    match capture(Some(id)).await {
        Ok(stream) => Ok(Opened {
            stream,
            on: choice.clone(),
            fell_back: None,
        }),
        Err(MicrophoneRefusal::Missing) => capture(None).await.map(|stream| Opened {
            stream,
            on: DeviceChoice::Default,
            fell_back: Some(Fallback::Microphone),
        }),
        Err(refusal) => Err(refusal),
    }
}

/// Opens the microphone `device`, or the default one for `None`.
async fn capture(
    device: Option<&Opaque<DeviceIds>>,
) -> Result<web_sys::MediaStream, MicrophoneRefusal> {
    let devices = web_sys::window()
        .and_then(|window| window.navigator().media_devices().ok())
        .ok_or(MicrophoneRefusal::Unavailable)?;
    let audio = js_sys::Object::new();
    // The echo canceller and the noise filter stay on under any gain (`CALL-091`). A gain set
    // by hand turns the automatic gain off, so the two never fight (`CALL-089`).
    let automatic = call_volumes::gain().get_untracked() == Gain::Automatic;
    for (flag, on) in [
        ("echoCancellation", true),
        ("noiseSuppression", true),
        ("autoGainControl", automatic),
    ] {
        js_sys::Reflect::set(&audio, &flag.into(), &JsValue::from_bool(on))
            .map_err(|_| MicrophoneRefusal::Unavailable)?;
    }
    if let Some(device) = device {
        // `exact`, so a device that went away fails as `OverconstrainedError`, and never opens
        // another one in silence.
        let exact = js_sys::Object::new();
        js_sys::Reflect::set(&exact, &"exact".into(), &device.as_str().into())
            .and_then(|_| js_sys::Reflect::set(&audio, &"deviceId".into(), &exact))
            .map_err(|_| MicrophoneRefusal::Unavailable)?;
    }
    let constraints = web_sys::MediaStreamConstraints::new();
    constraints.set_audio(&audio);
    let stream = devices
        .get_user_media_with_constraints(&constraints)
        .map_err(|e| refusal_of(&e))?;
    JsFuture::from(stream)
        .await
        .map_err(|e| refusal_of(&e))?
        .dyn_into()
        .map_err(|_| MicrophoneRefusal::Unavailable)
}

/// The camera at the top size of the call video row, or the refusal the browser names when it
/// refuses it or has none. A call goes on with its audio alone then (the Murmure calls spec).
pub(super) async fn open_camera() -> Result<web_sys::MediaStreamTrack, CameraRefusal> {
    let devices = web_sys::window()
        .and_then(|window| window.navigator().media_devices().ok())
        .ok_or(CameraRefusal::Unavailable)?;
    let video = js_sys::Object::new();
    js_sys::Reflect::set(&video, &"width".into(), &CAMERA_WIDTH.into())
        .and_then(|_| js_sys::Reflect::set(&video, &"height".into(), &CAMERA_HEIGHT.into()))
        .map_err(|_| CameraRefusal::Unavailable)?;
    let constraints = web_sys::MediaStreamConstraints::new();
    constraints.set_video(&video);
    let refused = |e: JsValue| camera_refusal_of(&e);
    let asked = devices
        .get_user_media_with_constraints(&constraints)
        .map_err(refused)?;
    let stream: web_sys::MediaStream = JsFuture::from(asked)
        .await
        .map_err(refused)?
        .dyn_into()
        .map_err(|_| CameraRefusal::Unavailable)?;
    stream
        .get_video_tracks()
        .get(0)
        .dyn_into()
        .map_err(|_| CameraRefusal::Missing)
}

/// The one audio track of `stream`.
pub(super) fn first_track(stream: &web_sys::MediaStream) -> Option<web_sys::MediaStreamTrack> {
    stream.get_audio_tracks().get(0).dyn_into().ok()
}

/// Checks the devices of the call again once `track` ends: a microphone unplugged ends its
/// track (`CALL-081`).
pub(super) fn watch_end(track: &web_sys::MediaStreamTrack) {
    let on_end = Closure::<dyn FnMut()>::new(recheck);
    let _ = track.add_event_listener_with_callback("ended", on_end.as_ref().unchecked_ref());
    // The track lives for the call at most, and its handler with it.
    on_end.forget();
}

/// Moves the call to the microphone `choice`. A page in no call does nothing: the next call
/// opens the stored choice. The new track takes the mute state of the call (`CALL-080`). It then
/// replaces the old one on the sender, so the transform and the keys stay (`CALL-078`,
/// `CALL-079`).
pub(crate) fn switch_microphone(choice: DeviceChoice) {
    if SESSION.with(|slot| slot.borrow().is_none()) {
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let opened = match microphone(&choice).await {
            Ok(opened) => opened,
            Err(refusal) => {
                tracing::warn!(
                    "[Call] the microphone did not open ({refusal:?}): the call keeps its own"
                );
                return;
            }
        };
        let Some(track) = first_track(&opened.stream) else {
            return;
        };
        if let Some(gone) = opened.fell_back {
            call_devices::fell_back(gone);
        }
        watch_end(&track);
        // The swap and the mute state read the session at one instant. So a mute pressed
        // during the capture lands on the track the call sends.
        let swapped = SESSION.with(|slot| {
            let mut slot = slot.borrow_mut();
            let session = slot.as_mut()?;
            // `Clone::clone` copies the handle. The inherent `clone` of a track would ask the
            // browser for a second track, which neither the mute nor the sender would hold.
            let old = session.track.replace(Clone::clone(&track));
            session.microphone = opened.on.clone();
            Some((old, session.sender.clone()))
        });
        let Some((old, sender)) = swapped else {
            // The call ended during the capture.
            track.stop();
            return;
        };
        let live = PHASE
            .with(|phase| matches!(phase.get_untracked(), CallPhase::InCall(Microphone::Live)));
        track.set_enabled(live);
        // A graph takes the new capture, so a gain set by hand stays (`CALL-094`).
        let sent = sent_track(Some(&track));
        let current = sender.as_ref().and_then(web_sys::RtcRtpSender::track);
        if let Some(sender) = sender
            && sent != current
        {
            let _ = JsFuture::from(sender.replace_track(sent.as_ref())).await;
        }
        if let Some(old) = old {
            old.stop();
        }
    });
}

/// The track the sender takes for the capture `capture`. A graph of the call takes the capture
/// first, for the meter. Under a gain set by hand, the sender takes the output of the graph,
/// which a gesture created; otherwise it takes the capture itself (`CALL-089`).
pub(super) fn sent_track(
    capture: Option<&web_sys::MediaStreamTrack>,
) -> Option<web_sys::MediaStreamTrack> {
    let gain = call_volumes::gain().get_untracked();
    SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let session = slot.as_mut()?;
        if session.graph.is_none() && gain != Gain::Automatic {
            session.graph = GainGraph::new(gain);
        }
        let graph = session.graph.as_mut();
        match (graph, capture) {
            (Some(graph), Some(capture)) => {
                graph.feed(capture);
                graph.set(gain);
                match gain {
                    Gain::ByHand(_) => graph.track(),
                    Gain::Automatic => Some(Clone::clone(capture)),
                }
            }
            (_, capture) => capture.cloned(),
        }
    })
}

/// Reads the graph of the call, when it has one.
pub(crate) fn with_graph<T>(read: impl FnOnce(&GainGraph) -> T) -> Option<T> {
    SESSION.with(|slot| slot.try_borrow().ok()?.as_ref()?.graph.as_ref().map(read))
}

/// Gives the call a graph of its capture for the meter of the panel, from the gesture that
/// opened it, when it holds none. The sender keeps its track under the automatic gain.
pub(crate) fn watch_level() {
    SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(session) = slot.as_mut() else {
            return;
        };
        if let Some(graph) = session.graph.as_ref() {
            graph.wake();
            return;
        }
        let Some(mut graph) = GainGraph::new(call_volumes::gain().get_untracked()) else {
            return;
        };
        if let Some(track) = session.track.as_ref() {
            graph.feed(track);
        }
        session.graph = Some(graph);
    });
}

/// Sets the gain of the microphone from the panel, and keeps it on this browser. A move to or
/// from the automatic gain opens the microphone again, with the automatic gain on or off
/// (`CALL-089`). A move between two gains set by hand sets the
/// graph alone. No session description and no key moves (`CALL-092`).
pub(crate) fn set_gain(gain: Gain) {
    let before = call_volumes::gain().get_untracked();
    call_volumes::keep_gain(gain);
    let microphone = SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let session = slot.as_mut()?;
        if session.graph.is_none() && gain != Gain::Automatic {
            session.graph = GainGraph::new(gain);
        }
        if let Some(graph) = session.graph.as_ref() {
            graph.wake();
            graph.set(gain);
        }
        Some(session.microphone.clone())
    });
    let Some(microphone) = microphone else {
        return;
    };
    if (before == Gain::Automatic) != (gain == Gain::Automatic) {
        switch_microphone(microphone);
    }
}

/// Routes every audio slot of the call to the speaker `choice` (`CALL-082`). A speaker the
/// browser refuses gives way to the default output (`CALL-083`).
pub(crate) fn switch_speaker(choice: DeviceChoice) {
    let Some(players) = SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let session = slot.as_mut()?;
        session.speaker = choice.clone();
        Some(Rc::clone(&session.players))
    }) else {
        return;
    };
    let players: Vec<Player> = players.borrow().clone();
    for player in players {
        route_or_fall_back(player.element, choice.clone());
    }
}

/// Routes `player` to `choice`, or to the default output once the browser refuses it.
pub(super) fn route_or_fall_back(player: web_sys::HtmlAudioElement, choice: DeviceChoice) {
    wasm_bindgen_futures::spawn_local(async move {
        if call_devices::route(&player, &choice).await.is_none() && choice != DeviceChoice::Default
        {
            speaker_gone();
        }
    });
}

/// The chosen speaker went away. Every slot plays on the default output (`CALL-083`), and the
/// header says so (the Murmure calls spec, section 3, the devices).
fn speaker_gone() {
    let Some(players) = SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let session = slot.as_mut()?;
        session.speaker = DeviceChoice::Default;
        Some(Rc::clone(&session.players))
    }) else {
        return;
    };
    call_devices::fell_back(Fallback::Speaker);
    let players: Vec<Player> = players.borrow().clone();
    for player in players {
        wasm_bindgen_futures::spawn_local(async move {
            call_devices::route(&player.element, &DeviceChoice::Default).await;
        });
    }
}

/// Reads the device list again, on a change of it or the end of a track. A microphone that
/// ended, or that the browser no longer lists, gives way to the chosen one if listed, or to the
/// default one (`CALL-081`). A chosen speaker the browser no longer lists gives way to the
/// default output (`CALL-083`).
pub(super) fn recheck() {
    wasm_bindgen_futures::spawn_local(async {
        let listed = call_devices::refresh().await;
        let Some((ended, on, speaker)) = SESSION.with(|slot| {
            slot.borrow().as_ref().map(|session| {
                let ended = session.track.as_ref().is_none_or(|track| {
                    track.ready_state() == web_sys::MediaStreamTrackState::Ended
                });
                (ended, session.microphone.clone(), session.speaker.clone())
            })
        }) else {
            return;
        };
        let microphones: Vec<_> = listed
            .iter()
            .filter(|device| device.kind == DeviceKind::Microphone)
            .cloned()
            .collect();
        if ended || on.resolve(&microphones) == Resolved::Gone {
            let chosen = call_devices::choice(DeviceKind::Microphone).get_untracked();
            let target = match chosen.resolve(&microphones) {
                Resolved::Chosen(_) => chosen,
                Resolved::Default | Resolved::Gone => DeviceChoice::Default,
            };
            call_devices::fell_back(Fallback::Microphone);
            switch_microphone(target);
        }
        let speakers: Vec<_> = listed
            .iter()
            .filter(|device| device.kind == DeviceKind::Speaker)
            .cloned()
            .collect();
        if speaker.resolve(&speakers) == Resolved::Gone {
            speaker_gone();
        }
    });
}

/// The refusal that the error `error` of a capture names, read from the name of its
/// `DOMException`.
fn refusal_of(error: &JsValue) -> MicrophoneRefusal {
    let name = js_sys::Reflect::get(error, &"name".into())
        .ok()
        .and_then(|name| name.as_string())
        .unwrap_or_default();
    MicrophoneRefusal::from_error_name(&name)
}

/// The refusal of a screen that the error `error` of a capture names. It reads the name of its
/// `DOMException` (the Murmure calls spec, section 3, the screen).
pub(super) fn share_refusal_of(error: &JsValue) -> ShareRefusal {
    let name = js_sys::Reflect::get(error, &"name".into())
        .ok()
        .and_then(|name| name.as_string())
        .unwrap_or_default();
    ShareRefusal::from_error_name(&name)
}

/// The refusal of the camera that the error `error` of a capture names. It reads the name of
/// the `DOMException` (the Murmure calls spec, section 3, the camera).
fn camera_refusal_of(error: &JsValue) -> CameraRefusal {
    let name = js_sys::Reflect::get(error, &"name".into())
        .ok()
        .and_then(|name| name.as_string())
        .unwrap_or_default();
    CameraRefusal::from_error_name(&name)
}
