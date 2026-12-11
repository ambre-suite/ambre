use super::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

/// Another channel than the channel of the call shows no video region. The channel of the call
/// shows it (the Murmure calls spec, section 3).
#[wasm_bindgen_test]
fn another_channel_shows_no_video_region() {
    use ambre_core::id::{Channel, Id};
    use ambre_murmure::ui::call_controls::Microphone;
    let (call, other) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let phase = crate::call::phase();
    crate::call::where_from().set(Some((call, crate::host::now())));
    phase.set(CallPhase::InCall(Microphone::Live));
    let elsewhere = stage(None, Some(other));
    let home = stage(None, Some(call));
    phase.set(CallPhase::Idle);
    crate::call::where_from().set(None);
    forget();
    assert_eq!(elsewhere, None, "another channel");
    assert!(home.is_some(), "the channel of the call");
}

/// A page under the phone width asks for the phone count of videos, and a wider one for the
/// desktop count. Both are nine today.
#[wasm_bindgen_test]
fn the_choice_names_the_count_of_videos_of_its_width() {
    assert_eq!(videos_of(Width::Phone), ambre_core::Count::new(9));
    assert_eq!(videos_of(Width::Wider), ambre_core::Count::new(9));
}

/// A receiver whose `getSynchronizationSources` answers `sources`, a script.
fn receiver(sources: &str) -> web_sys::RtcRtpReceiver {
    let read = js_sys::Function::new_no_args(&format!("return {sources};"));
    let receiver = js_sys::Object::new();
    js_sys::Reflect::set(&receiver, &"getSynchronizationSources".into(), &read).unwrap();
    receiver.unchecked_into()
}

/// The camera the member sends goes to the render runtime under `OWN_SLOT`,
/// and leaves it once the camera stops. A new camera track takes the slot over.
#[wasm_bindgen_test]
fn the_own_camera_reaches_the_render_runtime_while_it_is_on() {
    let track = || {
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.create_element("canvas").ok())
            .unwrap();
        let capture: js_sys::Function = js_sys::Reflect::get(&canvas, &"captureStream".into())
            .unwrap()
            .unchecked_into();
        let stream: web_sys::MediaStream = capture.call0(&canvas).unwrap().unchecked_into();
        stream
            .get_video_tracks()
            .get(0)
            .unchecked_into::<web_sys::MediaStreamTrack>()
    };
    assert!(!ambre_canvas::video::holds(OWN_SLOT));
    let first = track();
    // `Clone::clone` shares the track: the inherent `clone` of a track makes a new one.
    own_camera(Some(Clone::clone(&first)));
    assert!(ambre_canvas::video::holds(OWN_SLOT), "the camera is drawn");
    let second = track();
    own_camera(Some(Clone::clone(&second)));
    assert_eq!(
        OWN_CAMERA.with(|own| own.borrow().as_ref().map(web_sys::MediaStreamTrack::id)),
        Some(second.id())
    );
    own_camera(None);
    assert!(
        !ambre_canvas::video::holds(OWN_SLOT),
        "a stopped camera is drawn no more"
    );
    first.stop();
}

/// The page reads the level of a receiver from the source it heard last (the Murmure calls
/// spec, section 3). So a slot that moved to a new sender reads the new one. A receiver that heard no source, or
/// a browser without the read, gives no level.
#[wasm_bindgen_test]
fn the_level_of_a_slot_is_that_of_its_latest_source() {
    let heard = receiver(
        "[{timestamp: 2, audioLevel: 0.5}, {timestamp: 9, audioLevel: 0.04}, \
         {timestamp: 5, audioLevel: 0.9}]",
    );
    assert_eq!(level_of(&heard), Bounded::<MeterLevel>::new(0.04));
    assert_eq!(level_of(&receiver("[]")), None);
    let without: web_sys::RtcRtpReceiver = js_sys::Object::new().unchecked_into();
    assert_eq!(level_of(&without), None);
}
