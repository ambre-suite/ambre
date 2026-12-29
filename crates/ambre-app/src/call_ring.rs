//! The ring of the page (the Murmure calls spec, section 3, the ring).
//!
//! `ambre_murmure::ui::call_ring` decides each step. This module holds the state of the page.
//! That is the ring the alert reads, the timer of its timeout and the tone. It also holds what
//! the caller reads once a ring ends with no answer. A step asks the page to join, to write a decline, or to
//! hang up, and this module does it.
//!
//! Every open page of the user rings, so three things pass between the tabs: the word that a
//! page answered ([`tabs`]), the turn to sound ([`tone`]) and the call a new tab joins
//! ([`arrival`]).

use std::cell::RefCell;

use ambre_bus::{Authored, CallCue, CueKind, Embed, Instant};
use ambre_core::id::{Call, Channel, Id, User};
use ambre_core::{Ms, TimeSpan};
use ambre_logic::app::AppCommand;
use ambre_murmure::chrome::MurmureRelay;
use ambre_murmure::ui::call_controls::CallPhase;
use ambre_murmure::ui::call_ring::{
    Conversation, Line, Ring, RingAct, Unanswered, decline_command,
};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::outbox::ShellOutbox;

/// The call a page hands to the tab it opens.
pub(crate) mod arrival;
/// The line of a call nobody answered.
mod missed;
/// The words the tabs of the user say of a ring.
mod tabs;
/// The tone of a ring, on one page alone.
mod tone;

/// Where an accept of this page takes the call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answers {
    /// A Murmure page joins the call itself.
    Here,
    /// Any other page keeps its document, and Murmure opens in a new tab
    /// (the Murmure calls spec, the ring).
    InNewTab,
}

/// What the ring needs of the page it shows on.
#[derive(Clone)]
struct Installed {
    /// The outbox a decline leaves by.
    outbox: ShellOutbox,
    /// The Murmure chrome, which names this user and each caller.
    relay: MurmureRelay,
    /// Where the line of a missed call shows.
    toasts: ambre_chrome::Toasts,
    /// Where an accept takes the call.
    answers: Answers,
}

thread_local! {
    /// The ring of the page, which the alert and the header read.
    static RING: ArcRwSignal<Ring> = ArcRwSignal::new(Ring::Quiet);
    /// Why the last call this page started ended with no answer, until the next call gesture.
    static UNANSWERED: ArcRwSignal<Option<Unanswered>> = ArcRwSignal::new(None);
    /// What the ring needs of the page, once the Murmure mirror installs it.
    static PAGE: RefCell<Option<Installed>> = const { RefCell::new(None) };
}

/// The ring of the page, for the alert and the header.
pub(crate) fn ring() -> ArcRwSignal<Ring> {
    RING.with(ArcRwSignal::clone)
}

/// Why the last call of the page rang with no answer, for the header.
pub(crate) fn unanswered() -> ArcRwSignal<Option<Unanswered>> {
    UNANSWERED.with(ArcRwSignal::clone)
}

/// Lets a call ring this page: it gives the ring what it needs of the page, and hears the other
/// tabs of the user.
pub(crate) fn install(
    outbox: ShellOutbox,
    relay: MurmureRelay,
    toasts: ambre_chrome::Toasts,
    answers: Answers,
) {
    PAGE.with(|slot| {
        *slot.borrow_mut() = Some(Installed {
            outbox,
            relay,
            toasts,
            answers,
        });
    });
    tabs::listen(|word| match word {
        tabs::Word::Answered(call) => {
            let next = ring().get_untracked().answered_elsewhere(call);
            apply((next, None));
        }
        tabs::Word::Told(call) => missed::told(call),
    });
}

/// What the page installed, if a call may ring it.
fn page() -> Option<Installed> {
    PAGE.with(|slot| slot.borrow().clone())
}

/// The clock of the page, on the base of the instants a writer stamps.
fn now() -> Instant<Authored> {
    Instant::<Authored>::new(js_sys::Date::now() as u64)
}

/// Whether the page is in a call or opens one: a page on the line rings for no other call.
fn line() -> Line {
    match crate::call::phase().get_untracked() {
        CallPhase::Idle | CallPhase::Refused(_) => Line::Free,
        CallPhase::Asking | CallPhase::InCall(_) => Line::Busy,
    }
}

/// The page heard the cue `cue` of `channel` (the Murmure calls spec, the ring). The sidebar tells whether the
/// channel is a direct message, and the name of the other member.
pub(crate) fn heard(relay: &MurmureRelay, channel: Id<Channel>, cue: CallCue) {
    if page().is_none() {
        return;
    }
    // The call this page is in rings here no more, if its ring lands again. The caller still
    // hears the decline of the other member.
    let mine = crate::call::where_from().get_untracked();
    if cue.kind == CueKind::Ring && mine.is_some_and(|(at, _)| at == channel) {
        return;
    }
    // A conversation at the level Nothing rings nothing, as it notifies nothing.
    let level = relay.sidebar.with_untracked(|s| s.level_read(channel));
    if cue.kind == CueKind::Ring && level == Some(ambre_core::NotifyLevel::Nothing) {
        return;
    }
    let (conversation, caller) = relay.sidebar.with_untracked(|sidebar| {
        let conversation = if sidebar.is_direct(channel) {
            Conversation::Direct
        } else {
            Conversation::Channel
        };
        (conversation, sidebar.name_of(channel))
    });
    let current = ring().get_untracked();
    let step = current.heard(channel, cue, conversation, line(), caller, now());
    apply(step);
}

/// This page started `call` in `channel` from the call button (the Murmure calls spec, the ring). A call of a
/// direct message waits for the other member.
pub(crate) fn started(relay: &MurmureRelay, call: Id<Call>, channel: Id<Channel>) {
    let conversation = if relay.sidebar.with_untracked(|s| s.is_direct(channel)) {
        Conversation::Direct
    } else {
        Conversation::Channel
    };
    let next = ring()
        .get_untracked()
        .started(call, channel, conversation, now());
    apply((next, None));
}

/// The call of the page admitted `member`: another member answered (the Murmure calls spec, the ring).
pub(crate) fn admitted(member: Id<User>) {
    let me = page().and_then(|page| page.relay.me());
    let next = ring().get_untracked().admitted(member, me);
    apply((next, None));
}

/// The call of the page ended: it waits for nobody.
pub(crate) fn hung_up() {
    let next = ring().get_untracked().hung_up();
    apply((next, None));
}

/// The member pressed accept: the page joins the call, the microphone first (the Murmure calls spec, the ring).
pub(crate) fn accept() {
    let step = ring().get_untracked().accept();
    apply(step);
}

/// The member pressed decline: the page writes the decline (the Murmure calls spec, the ring).
pub(crate) fn decline() {
    let step = ring().get_untracked().decline();
    apply(step);
}

/// A new call gesture clears what the header said of the last ring.
pub(crate) fn clear_notice() {
    UNANSWERED.with(|unanswered| unanswered.set(None));
}

/// Takes the ring `next`, does `act`, then sounds the tone and arms the timer the ring needs.
fn apply((next, act): (Ring, Option<RingAct>)) {
    let rang = ring().get_untracked();
    if next != rang {
        RING.with(|ring| ring.set(next.clone()));
    }
    match act {
        None => {}
        Some(RingAct::Join { call, channel }) => {
            tabs::say(tabs::Word::Answered(call));
            match page().map(|page| page.answers) {
                Some(Answers::InNewTab) => arrival::open_murmure(arrival::Arrival {
                    channel,
                    call: Some(call),
                }),
                Some(Answers::Here) | None => crate::call::join(call, channel),
            }
        }
        Some(RingAct::Decline { call, channel }) => {
            tabs::say(tabs::Word::Answered(call));
            send_decline(call, channel);
        }
        Some(RingAct::Tell(call)) => missed::tell(call),
        Some(RingAct::HangUp(why)) => {
            UNANSWERED.with(|unanswered| unanswered.set(Some(why)));
            crate::call::leave_call();
        }
    }
    if next.rings_here() != rang.rings_here() {
        if next.rings_here() {
            tone::sound(next.deadline());
        } else {
            tone::silence();
        }
    }
    if next.deadline() != rang.deadline() {
        arm(next.deadline());
    }
}

/// Writes the decline of `call` into its call message. The Logic thread opens the channel
/// when it is not open (the Murmure calls spec, the ring).
fn send_decline(call: Id<Call>, channel: Id<Channel>) {
    let command = decline_command(call, channel, now());
    if let Some(page) = page() {
        page.outbox.send(command.map(AppCommand::embed));
    }
}

/// The time a timer waits past the deadline of a ring. A browser timer may fire a little before
/// its delay, and a tick before the deadline ends nothing.
const MARGIN: TimeSpan<Ms> = TimeSpan::new(100);

/// Arms a timer at `deadline`. A timer of an earlier ring may still fire: the tick reads the
/// ring of that instant, so it ends nothing before its deadline. A hidden tab may fire a timer
/// late, and the ring then ends late (the Murmure calls spec, the ring).
fn arm(deadline: Option<Instant<Authored>>) {
    let (Some(window), Some(deadline)) = (web_sys::window(), deadline) else {
        return;
    };
    let wait = deadline.plus(MARGIN).since(now());
    let fire = Closure::once_into_js(move || {
        let step = ring().get_untracked().tick(now());
        apply(step);
    });
    let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
        fire.unchecked_ref(),
        wait.to_timer_i32(),
    );
}

/// Waits for the words and the locks of the other tabs, which come in later tasks of the page.
#[cfg(test)]
pub(crate) async fn a_moment() {
    let wait = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 100);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(wait).await;
}
