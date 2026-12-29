//! The tone of a ring, which one page of the user sounds alone (the Murmure calls spec, the ring).
//!
//! Every open page shows the alert. Each page whose browser lets it sound asks for one lock of
//! the origin, and the page that holds it sounds. It gives the lock back when its ring ends. A
//! page that closes gives it back too, and the next page then takes the ring over.

use std::cell::RefCell;

use ambre_bus::{Authored, Instant};
use wasm_bindgen::prelude::*;

/// The name of the lock. One origin holds one Ambre, so one name serves.
const LOCK: &str = "ambre.ring";

#[wasm_bindgen]
extern "C" {
    /// Calls `held` once this page holds the lock `name`, until the promise it answers settles.
    /// A browser with no locks throws.
    #[wasm_bindgen(catch, js_namespace = ["navigator", "locks"], js_name = request)]
    fn request_lock(name: &str, held: &JsValue) -> Result<js_sys::Promise, JsValue>;
}

/// The tone this page sounds, or waits to sound.
struct Tone {
    context: web_sys::AudioContext,
    /// Gives the lock back, once the page holds it.
    release: Option<js_sys::Function>,
}

thread_local! {
    static TONE: RefCell<Option<Tone>> = const { RefCell::new(None) };
}

/// Sounds the tone of a ring until `deadline`, once this page has its turn. A browser that holds
/// the audio until a gesture keeps the page out of the turn, so a page that can sound takes it.
/// The alert shows in any case.
pub(super) fn sound(deadline: Option<Instant<Authored>>) {
    silence();
    let (Some(deadline), Ok(context)) = (deadline, web_sys::AudioContext::new()) else {
        return;
    };
    TONE.with(|slot| {
        *slot.borrow_mut() = Some(Tone {
            context: context.clone(),
            release: None,
        });
    });
    leptos::task::spawn_local(async move {
        // A context made outside a gesture may start suspended. The answer waits for the
        // gesture, or never comes.
        if let Ok(resumed) = context.resume() {
            let _ = wasm_bindgen_futures::JsFuture::from(resumed).await;
        }
        take_turn(context, deadline);
    });
}

/// Rings `context` once this page holds the lock. A browser with no locks rings at once.
fn take_turn(context: web_sys::AudioContext, deadline: Instant<Authored>) {
    let turn = context.clone();
    let held = Closure::once_into_js(move || {
        js_sys::Promise::new(&mut |release, _| {
            let waits = TONE.with(|slot| match slot.borrow_mut().as_mut() {
                Some(tone) if tone.context == turn => {
                    tone.release = Some(release.clone());
                    true
                }
                // The ring ended while the page waited for its turn.
                _ => false,
            });
            if waits {
                ring(&turn, deadline);
            } else {
                let _ = release.call0(&JsValue::UNDEFINED);
            }
        })
    });
    if request_lock(LOCK, &held).is_err() {
        ring(&context, deadline);
    }
}

/// Plays two tones together, one second on and two off, as a telephone rings. The page
/// synthesizes them, so it ships no sound file.
fn ring(context: &web_sys::AudioContext, deadline: Instant<Authored>) {
    let Ok(gain) = context.create_gain() else {
        return;
    };
    let start = context.current_time();
    let span = deadline.since(super::page::now()).get() as f64 / 1_000.0;
    let level = gain.gain();
    level.set_value(0.0);
    // One ring each three seconds, for the span of the ring.
    let mut at = start;
    while at < start + span {
        let _ = level.set_value_at_time(0.2, at);
        let _ = level.set_value_at_time(0.0, at + 1.0);
        at += 3.0;
    }
    let _ = gain.connect_with_audio_node(&context.destination());
    for pitch in [440.0, 480.0] {
        if let Ok(tone) = context.create_oscillator() {
            tone.frequency().set_value(pitch);
            let _ = tone.connect_with_audio_node(&gain);
            let _ = tone.start();
        }
    }
}

/// Stops the tone, if one sounds, and gives the turn back.
pub(super) fn silence() {
    if let Some(Tone { context, release }) = TONE.with(|slot| slot.borrow_mut().take()) {
        let _ = context.close();
        if let Some(release) = release {
            let _ = release.call0(&JsValue::UNDEFINED);
        }
    }
}

/// Whether this page holds the turn to sound.
#[cfg(test)]
fn sounds() -> bool {
    TONE.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|tone| tone.release.is_some())
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "tone_tests.rs"]
mod tests;
