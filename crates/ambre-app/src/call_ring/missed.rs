//! The line of a call that nobody answered (the Murmure calls spec, the ring).
//!
//! The page the user looks at says it, with the way to write back. A hidden page waits until the
//! user comes back to it. The first page that says it tells the others, so the user reads it
//! once. A page that shows the direct message says nothing: the call is there, in the
//! conversation.

use std::cell::RefCell;
use std::collections::HashSet;

use ambre_bus::Embed;
use ambre_chrome::{ToastAction, ToastKind};
use ambre_core::id::{Call, Id};
use ambre_logic::app::AppCommand;
use ambre_murmure::ui::call_ring::Missed;
use leptos::prelude::*;

use super::arrival::{Arrival, open_murmure};
use super::page::Installed;
use super::{Answers, tabs};

/// The missed calls of the page.
#[derive(Default)]
struct Calls {
    /// Those a hidden page has yet to say.
    waiting: Vec<Missed>,
    /// Those a page said already. A cue can land twice.
    told: HashSet<Id<Call>>,
}

thread_local! {
    static CALLS: RefCell<Calls> = RefCell::new(Calls::default());
}

/// Says that `call` was missed, now or once the user looks at this page.
pub(super) fn tell(call: Missed) {
    let first = CALLS.with(|calls| {
        let mut calls = calls.borrow_mut();
        let first = calls.waiting.is_empty();
        if !calls.told.contains(&call.call) && !calls.waiting.contains(&call) {
            calls.waiting.push(call);
        }
        first
    });
    if crate::notify::page_visible() {
        say_all();
    } else if first {
        // The page says them the first time the user comes back.
        let seen = StoredValue::new_local(None::<WindowListenerHandle>);
        let handle = window_event_listener(leptos::ev::visibilitychange, move |_| {
            if crate::notify::page_visible() {
                say_all();
                if let Some(handle) = seen.try_update_value(Option::take).flatten() {
                    handle.remove();
                }
            }
        });
        seen.set_value(Some(handle));
    }
}

/// Another page of the user said that `call` was missed.
pub(super) fn told(call: Id<Call>) {
    CALLS.with(|calls| {
        let mut calls = calls.borrow_mut();
        calls.waiting.retain(|missed| missed.call != call);
        calls.told.insert(call);
    });
}

/// Says each missed call the page holds.
fn say_all() {
    let Some(page) = super::page::page() else {
        return;
    };
    let waiting = CALLS.with(|calls| std::mem::take(&mut calls.borrow_mut().waiting));
    for missed in waiting {
        told(missed.call);
        tabs::say(tabs::Word::Told(missed.call));
        let shown = page.relay.pane.get_untracked().shown_channel();
        if page.answers == Answers::InNewTab || shown != Some(missed.channel) {
            raise(&page, &missed);
        }
    }
}

/// Raises the line of `missed`, with the way to write back.
fn raise(page: &Installed, missed: &Missed) {
    let (relay, answers, channel) = (page.relay, page.answers, missed.channel);
    let outbox = StoredValue::new_local(page.outbox.clone());
    let write_back = move |()| match answers {
        Answers::InNewTab => open_murmure(Arrival {
            channel,
            call: None,
        }),
        Answers::Here => {
            if let Some(command) = relay.open_at(channel, None) {
                outbox.with_value(|outbox| {
                    outbox.send(command.map(AppCommand::embed));
                });
            }
        }
    };
    let hour = ambre_chrome::moment_of(missed.at);
    let _ = page.toasts.raise_with_action(
        ToastKind::Info,
        missed.words(&hour),
        ToastAction {
            label: ambre_chrome::commands::tr!("Write back").to_owned(),
            run: Callback::new(write_back),
        },
    );
}
