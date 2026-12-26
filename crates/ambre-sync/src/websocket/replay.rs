//! A document asks the relay for the deltas past its cursor. Two asks on one
//! socket keep a spacing that outlasts the relay's window (`SYNC-191`). A
//! replay that stops is asked again within a budget (`SYNC-154`).

use super::*;

/// The delay before Sync asks again for the first stopped replay of a
/// document. Each later stop doubles it (`ambre-spec-budgets.md` section 8).
const REPLAY_RETRY_BASE: TimeSpan<Ms> = TimeSpan::<Ms>::new(1_000);

/// The stops Sync asks again after. One more reaches Logic as an error
/// (`ambre-spec-budgets.md` section 8, `SYNC-154`).
pub(super) const REPLAY_RETRY_LIMIT: Count<ReplayStopCount> = Count::new(5);

/// The stops of one replay counted against its budget, from one.
pub(crate) enum ReplayStopCount {}

impl ambre_core::NarrowCount for ReplayStopCount {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ReplayStops");
}

/// The delay before asking again after the `stop`-th stop of one replay,
/// counted from one. Past the budget there is none (`SYNC-154`).
pub(super) fn replay_retry_delay(stop: Count<ReplayStopCount>) -> Option<TimeSpan<Ms>> {
    let doublings = stop
        .get()
        .checked_sub(1)
        .filter(|doublings| *doublings < REPLAY_RETRY_LIMIT.get())?;
    2_u64
        .checked_pow(doublings)
        .and_then(|factor| REPLAY_RETRY_BASE.get().checked_mul(factor))
        .map(TimeSpan::<Ms>::new)
}

/// The shortest time between two replay asks of one document on one socket.
/// The relay answers nothing to a second ask inside its window (`SRV-086`).
/// So the spacing outlasts that window, with a margin for the frames in
/// flight (`ambre-spec-budgets.md` section 8).
const REPLAY_ASK_SPACING: TimeSpan<Ms> = TimeSpan::<Ms>::new(1_250);

// The relay's window is a protocol constant, and a relay that raised it past
// the spacing would drop the second ask with no answer (`SYNC-191`).
const _: () = assert!(
    REPLAY_ASK_SPACING.get() > ambre_protocol::ws::REPLAY_MIN_INTERVAL.get(),
    "REPLAY_ASK_SPACING must outlast the relay's REPLAY_MIN_INTERVAL"
);

/// Whether a replay ask leaves now, or waits for the relay's window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AskSlot {
    Now,
    Held,
}

/// The last replay ask of one document on the open socket.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ReplayAsk {
    /// When the socket sent it.
    at: ambre_core::Instant<ambre_core::UnixMs>,
    /// The cursor of an ask that came inside the window, sent once the
    /// window passes. Two such asks keep the lower cursor.
    held: Option<Seq<Relay>>,
}

/// The stops of one document's replay since its budget last started.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ReplayStops {
    /// The stops counted against the budget, from one.
    pub(super) count: Count<ReplayStopCount>,
    /// The last delta the latest stop named.
    after: Seq<Relay>,
    /// The ticket of the timer armed for the latest stop, if any.
    pub(super) ticket: ambre_core::Seq<crate::generation::ReplayTicket>,
}

impl SyncState {
    /// The relay stopped a replay. Ask again after a delay that doubles at
    /// each stop (`SYNC-153`). A stop past the one before starts the budget
    /// again (`SYNC-158`). Past the budget, report it once and wait for the
    /// next reconnect (`SYNC-154`).
    pub(super) fn replay_stopped(&mut self, document_id: Id<Document>, after_seq: Seq<Relay>) {
        // A stop for a document neither open nor watched starts no state and
        // no timer: the relay names any identifier it likes (`SYNC-362`,
        // audit `W630`).
        if !self.documents.contains_key(&document_id) && !self.light.contains_key(&document_id) {
            return;
        }
        let stop = match self.replay_stops.get(&document_id) {
            Some(last) if after_seq <= last.after => last.count.incremented(),
            _ => Count::new(1),
        };
        crate::log::warning!(
            "Sync: replay of {document_id:?} stopped after {after_seq:?} (stop {stop})"
        );
        let delay = replay_retry_delay(stop);
        let ticket = if delay.is_some() {
            self.replay_ticket.issue()
        } else {
            self.replay_ticket.latest()
        };
        self.replay_stops.insert(
            document_id,
            ReplayStops {
                count: stop,
                after: after_seq,
                ticket,
            },
        );
        if let Some(delay) = delay {
            let retry = SyncEvent::ReplayRetry {
                document_id,
                ticket,
            };
            self.arm_event_timer(retry, delay);
        } else if stop == REPLAY_RETRY_LIMIT.incremented() {
            crate::log::warning!("Sync: replay of {document_id:?} stopped {stop} times");
            // A first replay given up is an open that failed: no ready would
            // ever follow it, and nothing of the document is kept (`SYNC-157`).
            let opening = self
                .documents
                .get(&document_id)
                .is_some_and(|doc| doc.awaiting_initial_hydration == InitialReplay::Awaiting);
            if opening {
                self.handle_close_document(document_id);
                self.replay_stops.remove(&document_id);
                self.send_to_logic(LogicEvent::DocumentOpenFailed {
                    document_id,
                    cause: OpenFailure::Transient,
                });
            } else {
                self.send_to_logic(LogicEvent::ApiError {
                    id: None,
                    request: ApiRequest::Websocket,
                    failure: ApiFailure::refused(RefusalCode::InternalError),
                });
            }
        }
    }

    /// Whether a replay ask of `document_id` may leave now. The relay answers
    /// nothing to a second ask inside its window (`SRV-086`). So an ask that
    /// comes inside it is held, and leaves once the window passes
    /// (`SYNC-188`).
    pub(crate) fn space_replay_ask(
        &self,
        document_id: Id<Document>,
        after_seq: Seq<Relay>,
    ) -> AskSlot {
        let now = (self.clock)();
        let mut asks = self.replay_asks.borrow_mut();
        let Some(ask) = asks.get_mut(&document_id) else {
            asks.insert(
                document_id,
                ReplayAsk {
                    at: now,
                    held: None,
                },
            );
            return AskSlot::Now;
        };
        let due = ask.at.plus(REPLAY_ASK_SPACING);
        if now >= due {
            *ask = ReplayAsk {
                at: now,
                held: None,
            };
            return AskSlot::Now;
        }
        match ask.held {
            Some(held) => ask.held = Some(held.min(after_seq)),
            None => {
                ask.held = Some(after_seq);
                self.arm_event_timer(SyncEvent::ReplayAskDue { document_id }, due.since(now));
            }
        }
        AskSlot::Held
    }

    /// Move the worker's clock past the relay's replay window, as the time
    /// between two asks a test models does.
    #[cfg(test)]
    pub(crate) fn pass_replay_window(&mut self) {
        let before = Rc::clone(&self.clock);
        self.clock = Rc::new(move || before().plus(REPLAY_ASK_SPACING));
    }

    /// The window of a held replay ask passed. A document let go since asks
    /// nothing. A timer that fires early holds the ask again.
    pub(super) fn replay_ask_due(&mut self, document_id: Id<Document>) {
        let held = self
            .replay_asks
            .borrow_mut()
            .get_mut(&document_id)
            .and_then(|ask| ask.held.take());
        let subscribed =
            self.documents.contains_key(&document_id) || self.light.contains_key(&document_id);
        if let Some(after_seq) = held.filter(|_| subscribed) {
            self.ws_send(&WsClientMsg::RequestMissing {
                document_id,
                after_seq,
            });
        }
    }

    /// A replay timer fired. A later stop or a reconnect since it was armed
    /// makes it stale. Otherwise ask again from the document's own cursor,
    /// which the delivered part of the replay already advanced (`SYNC-153`).
    pub(super) fn retry_replay(
        &mut self,
        document_id: Id<Document>,
        ticket: ambre_core::Seq<crate::generation::ReplayTicket>,
    ) {
        let live = self
            .replay_stops
            .get(&document_id)
            .is_some_and(|stops| stops.ticket == ticket && stops.count <= REPLAY_RETRY_LIMIT);
        if !live {
            return;
        }
        let cursor = match self.documents.get(&document_id) {
            Some(doc) if doc.existence == crate::Existence::OnRelay => Some(doc.numbers.through()),
            Some(_) => None,
            None => self.light_cursor(document_id),
        };
        if let Some(after_seq) = cursor {
            self.ws_send(&WsClientMsg::RequestMissing {
                document_id,
                after_seq,
            });
        }
    }
}
