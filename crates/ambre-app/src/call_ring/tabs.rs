//! What the tabs of the user say to each other of a ring (the Murmure calls spec, the ring).
//!
//! Every open page rings. A page that answers or declines says so on a channel of the origin,
//! and each other page falls silent at once. A page that said the line of a missed call says
//! so too, so the user reads it once.
//!
//! A word names a call and nothing more. Only a page of the origin can say one, and at worst it
//! silences a ring.

use std::cell::RefCell;

use ambre_core::id::{Call, Id};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;

/// The name of the channel. One origin holds one Ambre, so one name serves.
const CHANNEL: ambre_core::StaticKey<ambre_core::StorageKeys> =
    ambre_core::StaticKey::new("ambre.ring");

/// The mark that opens each kind of word.
const ANSWERED: &str = "answered ";
const TOLD: &str = "told ";

/// One word of a tab to the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Word {
    /// This page answered the call, or declined it.
    Answered(Id<Call>),
    /// This page said that the call was missed.
    Told(Id<Call>),
}

impl Word {
    /// The word as it travels. Inverse of [`Word::read`].
    fn text(self) -> String {
        match self {
            Self::Answered(call) => format!("{ANSWERED}{call}"),
            Self::Told(call) => format!("{TOLD}{call}"),
        }
    }

    /// The word `text` spells, `None` for any other text.
    fn read(text: &str) -> Option<Self> {
        let call = |id: &str| Id::<Call>::parse_str(id).ok();
        match text.strip_prefix(ANSWERED) {
            Some(id) => call(id).map(Self::Answered),
            None => call(text.strip_prefix(TOLD)?).map(Self::Told),
        }
    }
}

/// The channel this tab listens and speaks on, and the listener it keeps alive.
struct Listening {
    channel: web_sys::BroadcastChannel,
    _listener: Closure<dyn FnMut(web_sys::MessageEvent)>,
}

thread_local! {
    /// The channel of this tab, once a call may ring it.
    static LISTENING: RefCell<Option<Listening>> = const { RefCell::new(None) };
}

/// Says `word` to the other tabs of the user. A browser with no channel tells none: each of its
/// pages then rings until the timeout.
pub(super) fn say(word: Word) {
    LISTENING.with(|held| {
        if let Some(listening) = held.borrow().as_ref() {
            let _ = listening.channel.post_message(&word.text().into());
        }
    });
}

/// Runs `hear` on each word of another tab. A channel never delivers a tab its own words.
pub(super) fn listen(hear: impl Fn(Word) + 'static) {
    let Ok(channel) = web_sys::BroadcastChannel::new(CHANNEL.as_str()) else {
        return;
    };
    let listener = Closure::<dyn FnMut(_)>::new(move |event: web_sys::MessageEvent| {
        if let Some(word) = event.data().as_string().and_then(|text| Word::read(&text)) {
            hear(word);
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
#[path = "tabs_tests.rs"]
mod tests;
