//! The Murmure chrome, fed from the Logic thread's events.
//!
//! The Murmure chrome fills its pane and its sidebar from each event, and
//! answers the commands they call for. It also decides which message raises
//! a system notification. On a Murmure page, an interval refreshes this
//! user's presence on each space.

use std::cell::Cell;
use std::rc::Rc;

use ambre_bus::{Authored, Embed, Instant};
use ambre_core::id::{Channel, Id};
use ambre_logic::app::{AppCommand, UiEvent};
use ambre_murmure::MessageRef;
use ambre_murmure::chrome::MurmureRelay;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::notify;
use crate::outbox::ShellOutbox;

/// What this page asks of the channels of its user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    /// The page shows channels, or marks the spaces that hold something new.
    Channels,
    /// The page shows a document. It listens to the direct messages alone, for
    /// a call that rings there (the Murmure calls spec, the ring).
    Calls,
}

impl Reach {
    /// What `command` becomes on this page. The events of a page that shows a
    /// document still call for the commands of a sidebar: it lists its calls
    /// again, and opens nothing.
    fn lets(
        self,
        command: ambre_murmure::message::LogicCommand,
    ) -> Option<ambre_murmure::message::LogicCommand> {
        use ambre_murmure::message::LogicCommand;
        match (self, command) {
            (Self::Channels, command) => Some(command),
            (Self::Calls, LogicCommand::ListMemberChannels) => Some(LogicCommand::WatchCalls),
            (Self::Calls, _) => None,
        }
    }
}

/// The Murmure chrome, the outbox its commands leave by, and the state of
/// its system notifications.
pub(crate) struct MurmureMirror {
    chrome: MurmureRelay,
    to_logic: ShellOutbox,
    /// Where the answer to a pin shows.
    toasts: ambre_chrome::Toasts,
    /// What the page asks of the channels.
    reach: Rc<Cell<Reach>>,
    /// Whether the page asked for the notification permission. The
    /// permission is asked once per page.
    notice_asked: Rc<Cell<notify::Question>>,
    /// A click on a notification opens its channel at its message (the
    /// Murmure notifications spec).
    open_noticed: Rc<dyn Fn(Id<Channel>, Option<MessageRef>)>,
}

impl MurmureMirror {
    /// A mirror that has asked no permission yet.
    pub(crate) fn new(
        chrome: MurmureRelay,
        to_logic: ShellOutbox,
        toasts: ambre_chrome::Toasts,
    ) -> Self {
        let open_noticed: Rc<dyn Fn(Id<Channel>, Option<MessageRef>)> = {
            let tx = to_logic.clone();
            Rc::new(move |channel, at| {
                if let Some(command) = chrome.open_at(channel, at) {
                    tx.send(command.map(AppCommand::embed));
                }
            })
        };
        Self {
            chrome,
            to_logic,
            toasts,
            reach: Rc::new(Cell::new(Reach::Calls)),
            notice_asked: Rc::new(Cell::new(notify::Question::Unasked)),
            open_noticed,
        }
    }

    /// Sends a command of the chrome to the Logic thread.
    fn send(&self) -> leptos::prelude::Callback<ambre_murmure::message::LogicCommand> {
        let tx = self.to_logic.clone();
        leptos::prelude::Callback::new(move |command: ambre_murmure::message::LogicCommand| {
            tx.send(command.map(AppCommand::embed));
        })
    }

    /// Let a call of a direct message ring this page, as it rings each open page of the user
    /// (the Murmure calls spec, the ring). `answers` says where an accept takes the call.
    pub(crate) fn ring_here(&self, answers: crate::call_ring::Answers) {
        crate::call_ring::install(self.to_logic.clone(), self.chrome, self.toasts, answers);
    }

    /// What the page asks of the channels, which the launcher sets once it knows the page.
    pub(crate) fn reach(&self) -> Rc<Cell<Reach>> {
        Rc::clone(&self.reach)
    }

    /// Do what the page that opened this tab asked: show the direct message, and join its call
    /// (the Murmure calls spec, the ring). The sidebar names the channel first, so nothing opens before it.
    fn arrive(&self) {
        let known = |channel| {
            leptos::prelude::WithUntracked::with_untracked(&self.chrome.sidebar, |s| {
                s.is_direct(channel)
            })
        };
        let Some(arrival) = crate::call_ring::arrival::take_if(known) else {
            return;
        };
        if let Some(command) = self.chrome.open_at(arrival.channel, None) {
            self.to_logic.send(command.map(AppCommand::embed));
        }
        if let Some(call) = arrival.call {
            crate::call::join(call, arrival.channel);
        }
    }

    /// Refresh this user's presence on each space once per refresh period
    /// (the Murmure members spec). The tick reaches the shown channel too
    /// (the Murmure typing spec). An interval, not the frame loop: a hidden
    /// tab pauses its frames, yet holds its spaces open. The interval lives
    /// as long as the page.
    pub(crate) fn keep_presence(&self) {
        let chrome = self.chrome;
        let presence_tx = self.to_logic.clone();
        let refresh = Closure::<dyn FnMut()>::new(move || {
            let now = Instant::<Authored>::new(js_sys::Date::now() as u64);
            // The tick is lossy and the next period offers it again. The
            // presence refresh of a space is not, so the outbox holds it.
            for command in chrome.refresh_presence(now) {
                presence_tx.offer(command.map(AppCommand::embed));
            }
        });
        if let Some(window) = web_sys::window() {
            let _ = window.set_interval_with_callback_and_timeout_and_arguments_0(
                refresh.as_ref().unchecked_ref(),
                ambre_murmure::REFRESH_PERIOD.to_timer_i32(),
            );
        }
        refresh.forget();
    }

    /// Fill the Murmure pane and sidebar from one event, send the commands
    /// it calls for, and raise its system notification, if any.
    pub(crate) fn mirror(&self, ev: &UiEvent) {
        let reach = self.reach.get();
        for command in self.chrome.absorb(ev) {
            if let Some(command) = reach.lets(command) {
                self.to_logic.send(command.map(AppCommand::embed));
            }
        }
        if reach == Reach::Channels && matches!(ev, UiEvent::MemberChannels { .. }) {
            self.arrive();
        }
        ambre_murmure::chrome::notify_pin(self.toasts, self.chrome, self.send(), ev);
        ambre_murmure::chrome::notify_placed(self.toasts, self.chrome, ev);
        ambre_murmure::chrome::notify_read(self.toasts, ev);
        // A call message of a direct message rings the page (the Murmure calls spec, the
        // ring).
        if let UiEvent::Rest {
            evt: ambre_bus::RestEvent::CallAnswered { call },
            ..
        } = ev
        {
            crate::call_ring::answered(*call);
        }
        if let UiEvent::CallCue { channel_id, cue } = ev {
            crate::call_ring::heard(&self.chrome, *channel_id, *cue);
        }
        // A page that shows a document hears a direct message for its calls. The message itself
        // notifies on the pages of Murmure, and by a push once none is open.
        if reach == Reach::Calls {
            return;
        }
        if let Some(notice) = self.chrome.notice(
            ev,
            ambre_murmure::chrome::PageVisibility::visible_if(notify::page_visible()),
        ) {
            notify::deliver(notice, &self.notice_asked, Rc::clone(&self.open_noticed));
        }
    }
}
