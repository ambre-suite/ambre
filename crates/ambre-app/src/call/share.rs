//! The camera button and the share button. Each sender takes or gives up its
//! track by a replace, so the session is never renegotiated.

use super::*;

/// Opens the camera of the call or stops it, from the camera button (the Murmure calls spec,
/// section 3, the camera). The video sender takes the camera, or gives it up, by a replace: no
/// session description crosses the hop and the transform stays (`CALL-100`). A camera that does
/// not open leaves the call on its audio, and the header says why. Nothing is written into the
/// channel (the Murmure calls spec, section 3, the camera).
pub(crate) fn toggle_camera() {
    if SESSION.with(|slot| slot.borrow().is_none()) {
        return;
    }
    match CAMERA.with(|camera| camera.get_untracked().press()) {
        CameraPress::Wait => {}
        CameraPress::Stop => {
            let gone = SESSION.with(|slot| {
                let mut slot = slot.borrow_mut();
                let session = slot.as_mut()?;
                Some((session.camera.take(), session.video.clone()))
            });
            CAMERA.with(|camera| camera.set(Camera::Off));
            let Some((track, video)) = gone else {
                return;
            };
            wasm_bindgen_futures::spawn_local(async move {
                if let Some(video) = video {
                    let _ = JsFuture::from(video.replace_track(None)).await;
                }
                if let Some(track) = track {
                    track.stop();
                }
            });
        }
        // The audio-only switch holds the camera off: the button reads disabled, and a
        // command of the palette opens nothing (the Murmure calls spec, audio only).
        CameraPress::Open if call_devices::audio_only().get_untracked() == AudioOnly::On => {}
        CameraPress::Open => {
            CAMERA.with(|camera| camera.set(Camera::Asking));
            wasm_bindgen_futures::spawn_local(async {
                match open_camera().await {
                    Ok(track) => send_camera(track).await,
                    Err(refusal) => {
                        tracing::warn!("[Call] no camera ({refusal:?}): the call keeps its audio");
                        // A call that ended meanwhile shows no refusal.
                        let next = if SESSION.with(|slot| slot.borrow().is_some()) {
                            Camera::Refused(refusal)
                        } else {
                            Camera::Off
                        };
                        CAMERA.with(|camera| camera.set(next));
                    }
                }
            });
        }
    }
}

/// Turns the audio-only switch of the device panel to `next`, and keeps it on this browser
/// alone (the Murmure calls spec, section 3, audio only). During a call, the switch on stops the
/// camera and asks the SFU for no video (`CALL-185`). The switch off asks again for the videos
/// the stage chose last, and opens again the camera it stopped. The change of a
/// checkbox is a gesture, so the browser may open the camera from it.
pub(crate) fn set_audio_only(next: AudioOnly) {
    let before = call_devices::audio_only().get_untracked();
    call_devices::keep_audio_only(next);
    if before == next || SESSION.with(|slot| slot.borrow().is_none()) {
        return;
    }
    match next {
        AudioOnly::On => {
            let sends = CAMERA.with(|camera| camera.get_untracked().sends());
            STOPPED.with(|stopped| {
                stopped.set(if sends {
                    Stopped::Camera
                } else {
                    Stopped::Nothing
                });
            });
            if sends {
                toggle_camera();
            }
            to_sync(&SyncCommand::ChooseVideos(VideoChoice::none()), None);
        }
        AudioOnly::Off => {
            // No choice of the stage yet: the choice the SFU holds before any.
            let chosen = PAGE_CHOICE
                .with(|page| page.borrow().clone())
                .unwrap_or_default();
            to_sync(&SyncCommand::ChooseVideos(chosen), None);
            if STOPPED.with(|stopped| stopped.replace(Stopped::Nothing)) == Stopped::Camera {
                toggle_camera();
            }
        }
    }
}

/// Shares a screen into the call or stops the share, from the share button (the Murmure calls
/// spec, section 3, the screen). The capture runs from the gesture of the press, as the browser
/// asks. The screen sender takes the track, or gives it up, by a replace: no session description
/// crosses the hop and the transform stays (`CALL-103`). A capture the browser refuses, or a
/// picker the member closes, leaves the call as it was, and the header says why (`CALL-109`).
/// Nothing is written into the channel. The Sync worker hears of the start alone, for the SFU
/// (`ZK-032`).
pub(crate) fn toggle_share() {
    if SESSION.with(|slot| slot.borrow().is_none()) {
        return;
    }
    match SHARE.with(|share| share.get_untracked().press()) {
        SharePress::Wait => {}
        SharePress::Stop => stop_share(Share::Off),
        SharePress::Open => {
            SHARE.with(|share| share.set(Share::Asking));
            wasm_bindgen_futures::spawn_local(async {
                match open_screen().await {
                    Ok(track) => send_screen(track).await,
                    Err(refusal) => {
                        tracing::warn!("[Call] no screen ({refusal:?}): the call goes on");
                        // A call that ended meanwhile shows no refusal.
                        let next = if SESSION.with(|slot| slot.borrow().is_some()) {
                            Share::Refused(refusal)
                        } else {
                            Share::Off
                        };
                        SHARE.with(|share| share.set(next));
                    }
                }
            });
        }
    }
}

/// Stops the share of the page, and leaves the share button in `next`: off, or taken over by
/// the screen of another member (`CALL-107`, `CALL-108`). The sender gives up its track by a
/// replace, then the capture stops, then the SFU hears of the stop. It tells the others of the
/// room that the screen ended, so none keeps the last picture of a stopped screen.
pub(super) fn stop_share(next: Share) {
    let gone = SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let session = slot.as_mut()?;
        Some((
            session.screen.take(),
            session
                .screen_sender
                .as_ref()
                .map(web_sys::RtcRtpTransceiver::sender),
        ))
    });
    SHARE.with(|share| share.set(next));
    let Some((track, sender)) = gone else {
        return;
    };
    wasm_bindgen_futures::spawn_local(async move {
        if let Some(sender) = sender {
            let _ = JsFuture::from(sender.replace_track(None)).await;
            activate(&sender, Encoding::Inactive, None).await;
            // The last packet of the screen left before the mark: the SFU drops nothing a
            // receiver still decodes. A share the SFU already took over reads as no share.
            to_sync(&SyncCommand::ShareStopped, None);
        }
        if let Some(track) = track {
            track.stop();
        }
    });
}

/// Whether the one encoding of the screen sender sends.
#[derive(Clone, Copy)]
pub(super) enum Encoding {
    Inactive,
    Active,
}

/// Turns the encoding of the screen sender on or off through its parameters, which renegotiates
/// nothing (`CALL-103`). An encoding off takes no share of the send bandwidth from the camera.
/// An encoding on scales down a `track` larger than the screen bound, which a browser that
/// ignores the size the capture asks for delivers (`CALL-178`).
pub(super) async fn activate(
    sender: &web_sys::RtcRtpSender,
    state: Encoding,
    track: Option<&web_sys::MediaStreamTrack>,
) {
    let call = |name: &str, args: &js_sys::Array| -> Option<JsValue> {
        let method: js_sys::Function = js_sys::Reflect::get(sender, &name.into())
            .ok()?
            .dyn_into()
            .ok()?;
        method.apply(sender, args).ok()
    };
    let Some(parameters) = call("getParameters", &js_sys::Array::new()) else {
        return;
    };
    let Ok(encodings) = js_sys::Reflect::get(&parameters, &"encodings".into()) else {
        return;
    };
    let active = JsValue::from_bool(matches!(state, Encoding::Active));
    let down = track.map_or(1.0, |track| {
        let settings = js_sys::Reflect::get(track, &"getSettings".into())
            .ok()
            .and_then(|read| read.dyn_into::<js_sys::Function>().ok())
            .and_then(|read| read.call0(track).ok())
            .unwrap_or(JsValue::UNDEFINED);
        let side = |name: &str| {
            js_sys::Reflect::get(&settings, &name.into())
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or_default()
        };
        down_by(side("width"), side("height"))
    });
    for encoding in js_sys::Array::from(&encodings).iter() {
        let _ = js_sys::Reflect::set(&encoding, &"active".into(), &active);
        if matches!(state, Encoding::Active) {
            let _ = js_sys::Reflect::set(&encoding, &"scaleResolutionDownBy".into(), &down.into());
        }
    }
    if let Some(set) = call("setParameters", &js_sys::Array::of1(&parameters))
        .and_then(|p| p.dyn_into::<js_sys::Promise>().ok())
    {
        let _ = JsFuture::from(set).await;
    }
}

/// The factor a screen of `width` by `height` scales down by to fit the screen bound,
/// [`SCREEN_WIDTH`] by [`SCREEN_HEIGHT`]: 1 for a screen within it. So no browser sends a
/// picture a receiver refuses to draw (`CALL-178`).
pub(super) fn down_by(width: f64, height: f64) -> f64 {
    (width / f64::from(SCREEN_WIDTH))
        .max(height / f64::from(SCREEN_HEIGHT))
        .max(1.0)
}

/// The screen or the window the member picks, at most the size and the frame rate of the call
/// screen row. The track carries the hint `detail`, so the encoder keeps the size of the text and
/// drops pictures. A failure answers the refusal the browser names (`CALL-109`).
async fn open_screen() -> Result<web_sys::MediaStreamTrack, ShareRefusal> {
    let devices = web_sys::window()
        .and_then(|window| window.navigator().media_devices().ok())
        .ok_or(ShareRefusal::Unavailable)?;
    let video = js_sys::Object::new();
    for (name, cap) in [
        ("width", SCREEN_WIDTH),
        ("height", SCREEN_HEIGHT),
        ("frameRate", SCREEN_CAPTURE_RATE),
    ] {
        let bound = js_sys::Object::new();
        js_sys::Reflect::set(&bound, &"max".into(), &cap.into())
            .and_then(|_| js_sys::Reflect::set(&video, &name.into(), &bound))
            .map_err(|_| ShareRefusal::Unavailable)?;
    }
    let constraints = web_sys::DisplayMediaStreamConstraints::new();
    constraints.set_video(&video);
    constraints.set_audio(&JsValue::FALSE);
    let refused = |e: JsValue| share_refusal_of(&e);
    let asked = devices
        .get_display_media_with_constraints(&constraints)
        .map_err(refused)?;
    let stream: web_sys::MediaStream = JsFuture::from(asked)
        .await
        .map_err(refused)?
        .dyn_into()
        .map_err(|_| ShareRefusal::Unavailable)?;
    let track: web_sys::MediaStreamTrack = stream
        .get_video_tracks()
        .get(0)
        .dyn_into()
        .map_err(|_| ShareRefusal::Missing)?;
    let _ = js_sys::Reflect::set(&track, &"contentHint".into(), &"detail".into());
    Ok(track)
}

/// Tells the SFU, through the Sync worker, that the screen sender took a track. A share starts,
/// and the SFU forwards the share that started last (`CALL-106`). A still screen sends no
/// packet for seconds, so the SFU reads no start from the packets. The command carries
/// nothing, and the Sync worker writes it on the socket of the SFU alone (`ZK-032`).
pub(super) fn mark_share() {
    to_sync(&SyncCommand::ShareStarted, None);
}

/// The SFU told the page that a later share took the screen of the room. A share of the page
/// that goes on stops, and the header says so (`CALL-107`). The SFU alone knows the order of the
/// starts. The screen slot cannot tell it. An unmute may never fire, and a chunk of the former
/// sharer may still be in flight when this page starts its own share.
pub(super) fn another_screen() {
    let before = SHARE.with(|share| share.get_untracked());
    let after = before.on_another_screen();
    if after != before {
        stop_share(after);
    }
}

/// Hands the camera `track` to the video sender of the call, by a replace. A call that ended
/// meanwhile stops the track.
async fn send_camera(track: web_sys::MediaStreamTrack) {
    let video = SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let session = slot.as_mut()?;
        session.camera = Some(Clone::clone(&track));
        Some(session.video.clone())
    });
    let Some(video) = video else {
        track.stop();
        return;
    };
    // The switch went on while the browser was asked, so the camera stays out of the call.
    // Turning the switch off opens it (the Murmure calls spec, audio only).
    if call_devices::audio_only().get_untracked() == AudioOnly::On {
        SESSION.with(|slot| {
            if let Some(session) = slot.borrow_mut().as_mut() {
                session.camera = None;
            }
        });
        track.stop();
        STOPPED.with(|stopped| stopped.set(Stopped::Camera));
        CAMERA.with(|camera| camera.set(Camera::Off));
        return;
    }
    CAMERA.with(|camera| camera.set(Camera::On));
    // A sender not made yet takes the camera from the session when the peer connection opens.
    if let Some(video) = video {
        let _ = JsFuture::from(video.replace_track(Some(&track))).await;
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "share_tests.rs"]
mod tests;
