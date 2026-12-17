//! The word one tab of the origin sends the others when its session ends
//! (`CHROME-633`, audit `W419`).
//!
//! A sign-out ends the session of the tab that asked for it. Each other tab of
//! the origin kept its seed, its document keys and its open documents. Now the
//! tab that signs out posts one word on a channel of the origin. Each tab that
//! hears it leaves its session as the first one does.
//!
//! The word names no account. Any tab of the origin may post it. At worst, it signs the user out
//! of a tab of their own.

use std::cell::RefCell;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;

/// The name of the channel. One origin holds one Ambre, so one name serves.
const CHANNEL: ambre_core::StaticKey<ambre_core::StorageKeys> =
    ambre_core::StaticKey::new("ambre.session");

/// The word a tab posts when its session ends.
const SIGNED_OUT: &str = "signed-out";

/// The channel this tab listens on, and the listener it keeps alive.
struct Listening {
    /// The channel of the origin.
    channel: web_sys::BroadcastChannel,
    /// The listener the channel calls, held as long as the channel.
    _listener: Closure<dyn FnMut(web_sys::MessageEvent)>,
}

thread_local! {
    /// The channel this tab listens on, once its session is ready.
    static LISTENING: RefCell<Option<Listening>> = const { RefCell::new(None) };
}

/// Tells each other tab of the origin that the session ended. A browser
/// with no channel tells none, and the tab still leaves its own session.
pub(crate) fn announce_sign_out() {
    if let Ok(channel) = web_sys::BroadcastChannel::new(CHANNEL.as_str()) {
        let _ = channel.post_message(&wasm_bindgen::JsValue::from_str(SIGNED_OUT));
        channel.close();
    }
}

/// Runs `leave` once when another tab of the origin announces a sign-out.
/// A tab listens from the moment its session is ready. A channel never
/// delivers a tab its own post, so the tab that signs out never hears it.
pub(crate) fn on_sign_out(leave: impl FnOnce() + 'static) {
    let Ok(channel) = web_sys::BroadcastChannel::new(CHANNEL.as_str()) else {
        return;
    };
    let mut leave = Some(leave);
    let listener =
        Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| {
            if event.data().as_string().as_deref() == Some(SIGNED_OUT)
                && let Some(leave) = leave.take()
            {
                leave();
            }
        });
    channel.set_onmessage(Some(listener.as_ref().unchecked_ref()));
    LISTENING.with(|held| {
        let fresh = Listening {
            channel,
            _listener: listener,
        };
        if let Some(old) = held.borrow_mut().replace(fresh) {
            old.channel.close();
        }
    });
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "tab_signal_tests.rs"]
mod tests;
