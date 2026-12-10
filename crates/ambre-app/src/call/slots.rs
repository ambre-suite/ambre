//! Each received track takes a slot, and the transform of the call worker
//! opens it. Each audio slot plays through an element of its own.

use super::*;

/// The note of the call worker that a slot carries a new sender, when `data` is one: its bytes
/// in a typed array. A number is a [`CallWorkerNote`].
pub(super) fn slot_sender(data: &JsValue) -> Option<SlotSender> {
    let bytes = data.dyn_ref::<js_sys::Uint8Array>()?.to_vec();
    FixedBytes::from_slice(&bytes)
        .ok()
        .and_then(|bytes| SlotSender::from_bytes(&bytes))
}

/// Sets the element of the slot `slot` to `volume`, once the element exists.
pub(super) fn play_at(slot: Pos<AudioSlots>, volume: Bounded<ParticipantVolume>) {
    SESSION.with(|session| {
        let Some(session) = session.borrow().as_ref().map(|s| Rc::clone(&s.players)) else {
            return;
        };
        for player in session.borrow().iter().filter(|p| p.slot == slot) {
            player.element.set_volume(f64::from(volume.get()));
        }
    });
}

/// Sets the volume of `member` from the panel: each slot that carries it plays at it now
/// (`CALL-085`, `CALL-087`). Nothing reaches a worker (`CALL-095`).
pub(crate) fn set_volume(
    member: ambre_core::id::Id<ambre_core::id::User>,
    volume: Bounded<ParticipantVolume>,
) {
    for (slot, volume) in call_volumes::set(member, volume) {
        play_at(slot, volume);
    }
}

/// The next slot of the call: the count of receivers whose transform the page attached.
pub(super) fn next_slot(receiver: &web_sys::RtcRtpReceiver) -> Option<Pos<AudioSlots>> {
    SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let session = slot.as_mut()?;
        let at = Pos::new(u32::try_from(session.receivers.len()).ok()?);
        session.receivers.push((receiver.clone(), at));
        Some(at)
    })
}

/// The slot of the next video receiver, which the page numbers in order of arrival.
pub(super) fn next_video_slot() -> Option<Pos<VideoSlots>> {
    SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let session = slot.as_mut()?;
        let at = session.next_video;
        session.next_video = at.next();
        Some(at)
    })
}

/// The track of the camera, while the camera goes into the call of the page. The member's own
/// tile draws it (the Murmure calls spec, section 3).
pub(crate) fn camera_track() -> Option<web_sys::MediaStreamTrack> {
    SESSION.with(|slot| slot.borrow().as_ref()?.camera.clone())
}

/// The receiver of each audio slot of the call of the page, with its slot. The video region
/// reads the level of each to outline who speaks (the Murmure calls spec, section 3).
pub(crate) fn audio_receivers() -> Vec<(web_sys::RtcRtpReceiver, Pos<AudioSlots>)> {
    SESSION.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|session| session.receivers.clone())
            .unwrap_or_default()
    })
}

/// The slot the page gave the receiver `receiver`.
pub(super) fn slot_of(receiver: &web_sys::RtcRtpReceiver) -> Option<Pos<AudioSlots>> {
    SESSION.with(|slot| {
        slot.borrow()
            .as_ref()?
            .receivers
            .iter()
            .find(|(r, _)| r == receiver)
            .map(|(_, at)| *at)
    })
}

/// A transform of the call worker, for one side of the track `track`, and for the slot `slot`
/// of a receiver. The track tells the call worker the kind of the slot.
pub(super) fn transform(
    worker: &web_sys::Worker,
    side: TransformSide,
    track: Track,
    slot: Option<MediaSlot>,
) -> Option<JsValue> {
    let options = js_sys::Object::new();
    js_sys::Reflect::set(&options, &"side".into(), &side.as_str().into()).ok()?;
    js_sys::Reflect::set(&options, &"track".into(), &track.bits().into()).ok()?;
    let number = slot.map(|slot| match slot {
        MediaSlot::Audio(slot) => slot.get(),
        MediaSlot::Video(slot) => slot.get(),
    });
    if let Some(number) = number {
        js_sys::Reflect::set(&options, &"slot".into(), &number.into()).ok()?;
    }
    let class = js_sys::Reflect::get(&js_sys::global(), &"RTCRtpScriptTransform".into()).ok()?;
    let class: js_sys::Function = class.dyn_into().ok()?;
    js_sys::Reflect::construct(&class, &js_sys::Array::of2(worker, &options)).ok()
}

/// Attaches a transform of `side` of the track `track` to `target`, a sender or a receiver of
/// the slot `slot`. Answers `None` when the browser has no chunk transform.
pub(super) fn attach(
    target: &JsValue,
    worker: &web_sys::Worker,
    side: TransformSide,
    track: Track,
    slot: Option<MediaSlot>,
) -> Option<()> {
    let t = transform(worker, side, track, slot)?;
    js_sys::Reflect::set(target, &"transform".into(), &t)
        .ok()
        .filter(|set| *set)?;
    // An engine that accepted the assignment and kept no transform reads back another value:
    // the attach failed, whatever the assignment answered (`CALL-146`).
    js_sys::Reflect::get(target, &"transform".into())
        .ok()
        .filter(|kept| *kept == t)
        .map(|_| ())
}
