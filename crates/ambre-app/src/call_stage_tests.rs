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

/// Waits `ms` on the event loop.
async fn sleep(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
            .unwrap();
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// An audio track of `context` that carries a tone at `gain`, standing in for the decoded
/// audio of a receiver.
fn tone(context: &web_sys::AudioContext, gain: f32) -> web_sys::MediaStreamTrack {
    let oscillator = context.create_oscillator().unwrap();
    let level = context.create_gain().unwrap();
    level.gain().set_value(gain);
    let out = context.create_media_stream_destination().unwrap();
    oscillator.connect_with_audio_node(&level).unwrap();
    level.connect_with_audio_node(&out).unwrap();
    oscillator.start().unwrap();
    out.stream().get_audio_tracks().get(0).unchecked_into()
}

/// The page reads the level of a slot from the decoded audio of its receiver (the Murmure calls
/// spec, section 3, audit `W717`). It never reads the header extension the SFU can rewrite. A tone
/// reads past the level of speech and a silent track under it. A new track of the slot takes a
/// new analyser, and a slot no receiver carries loses its own.
#[wasm_bindgen_test]
async fn the_level_of_a_slot_is_read_from_its_decoded_audio() {
    let context = web_sys::AudioContext::new().unwrap();
    let _ = context.resume();
    let (loud, silent) = (tone(&context, 0.5), tone(&context, 0.0));
    let mut ears = Ears::new().expect("a graph");
    let slot = Pos::<ambre_core::AudioSlots>::new(0);
    let mut read = (None, None);
    // The context starts on its own clock: poll until the tone reaches the analyser.
    for _ in 0..40 {
        sleep(50).await;
        read = (ears.level(slot, &loud), None);
        if read
            .0
            .is_some_and(|level| level >= Bounded::<MeterLevel>::SPEECH)
        {
            break;
        }
    }
    let loud_level = read.0.expect("a level");
    assert!(
        loud_level >= Bounded::<MeterLevel>::SPEECH,
        "a tone speaks: {loud_level:?}"
    );
    assert_eq!(ears.slots.len(), 1);
    let first = ears.slots[0].track.clone();
    sleep(150).await;
    read.1 = ears.level(slot, &silent);
    for _ in 0..10 {
        sleep(50).await;
        read.1 = ears.level(slot, &silent);
    }
    let quiet = read.1.expect("a level");
    assert!(quiet < Bounded::<MeterLevel>::SPEECH, "silence: {quiet:?}");
    assert_eq!(ears.slots.len(), 1, "one analyser per slot");
    assert_ne!(ears.slots[0].track, first, "the new track took the slot");
    ears.keep(&[]);
    assert!(
        ears.slots.is_empty(),
        "a slot no receiver carries is dropped"
    );
    ears.close();
    let _ = context.close();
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
