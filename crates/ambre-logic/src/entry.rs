//! The entry point of the Logic thread: drain both inbound queues, answer what
//! the pass wrote, then park on the doorbell.

#[cfg(test)]
pub(super) use super::test_link;
pub(super) use super::{
    Document, Doorbell, Id, Instant, LogicCommand, LogicEvent, LogicState, PageLoad, PersistWrite,
    Receiver, SendClock, SyncCommand, UiEvent, WorkerSender, converter_thread,
};

impl LogicState {
    /// Apply the messages already queued on both channels, then answer.
    ///
    /// The pass takes only what waited when it began. A sender that never
    /// pauses therefore delays the answer by one queue's worth, not forever.
    ///
    /// A board whose import was running when the pass began then takes one
    /// more slice of it (`ARCH-030`). An import the pass started already
    /// applied its first slice, so no pass applies two. A history replay
    /// takes its next slice the same way (`SYNC-131`), and a deck export
    /// records its next page (`toile-pdf-export`).
    pub(super) fn drain_pass(
        &mut self,
        from_ui: &Receiver<LogicCommand>,
        from_sync: &Receiver<LogicEvent>,
    ) {
        let importing = self.boards_with_pending_work();
        let replaying = self.docs_replaying();
        let exporting = self.decks_exporting();
        for command in from_ui.try_iter_now() {
            self.handle_logic_command(command);
        }
        for event in from_sync.try_iter_now() {
            self.handle_logic_event(event);
        }
        self.take_converted();
        for document_id in importing {
            self.resume_import(document_id);
        }
        for document_id in replaying {
            self.resume_replay(document_id);
        }
        for document_id in exporting {
            self.resume_deck_export(document_id);
        }
        // Every conversion of the pass ran: a module that grew gives its
        // memory back now (`ARCH-125`).
        self.converters.give_back();
        self.answer_pass();
    }
}

/// The worker's clock, in milliseconds, or `None` off the browser.
#[cfg(target_arch = "wasm32")]
pub(super) fn pass_clock() -> Option<Instant<PageLoad>> {
    let performance = js_sys::Reflect::get(&js_sys::global(), &"performance".into()).ok()?;
    let now = js_sys::Reflect::get(&performance, &"now".into()).ok()?;
    let now: js_sys::Function = wasm_bindgen::JsCast::dyn_into(now).ok()?;
    now.call0(&performance)
        .ok()?
        .as_f64()
        .map(Instant::<PageLoad>::new)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn pass_clock() -> Option<Instant<PageLoad>> {
    None
}

/// Stamp one pass on the worker's timeline as `ambre:logic-pass`, beside the
/// keystroke probes of the view (`ambre-spec-budgets.md` section 1). It is
/// read on the worker's own clock, so it says how long the pass took, never
/// when against the view's marks.
#[cfg(target_arch = "wasm32")]
fn stamp_pass(start: Option<Instant<PageLoad>>) {
    let (Some(start), Some(end)) = (start, pass_clock()) else {
        return;
    };
    let Ok(performance) = js_sys::Reflect::get(&js_sys::global(), &"performance".into()) else {
        return;
    };
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"start".into(), &start.get().into());
    let _ = js_sys::Reflect::set(&options, &"end".into(), &end.get().into());
    let Ok(measure) = js_sys::Reflect::get(&performance, &"measure".into()) else {
        return;
    };
    let Ok(measure) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(measure) else {
        return;
    };
    let _ = measure.call2(&performance, &"ambre:logic-pass".into(), &options);
}

#[cfg(not(target_arch = "wasm32"))]
fn stamp_pass(_start: Option<Instant<PageLoad>>) {}

// -----------------------------------------------------------------------------
// Entry point: drain both inbound queues, then park on the doorbell.
// -----------------------------------------------------------------------------

/// Run the Logic thread to completion.
///
/// Binds `bell`, the doorbell both inbound queues ring, then loops. While
/// nothing is queued it parks. Once a message is queued it applies every
/// message waiting, then answers each document it wrote once (`ARCH-017`).
/// Exits when **both** inbound queues are drained and disconnected (the UI
/// thread and the Sync relay both gone).
///
/// Parking is `Atomics.wait` on this worker, which the browser allows off the
/// main thread. A send from the main thread unparks it with `Atomics.notify`,
/// and never waits itself (`ARCH-022`).
pub fn run(
    bell: Doorbell,
    from_ui: Receiver<LogicCommand>,
    to_ui: WorkerSender<UiEvent>,
    to_sync: WorkerSender<SyncCommand>,
    from_sync: Receiver<LogicEvent>,
    to_persist: WorkerSender<(Id<Document>, PersistWrite)>,
    converter: converter_thread::ConverterThreads,
) {
    tracing::info!("Ambre Logic thread starting");
    let Some(waiter) = bell.bind() else {
        // The thread cannot wait for work, so it ends here. The UI thread
        // hears why before the channels close (`ARCH-009`).
        tracing::error!("Ambre Logic thread: the doorbell is bound to another thread");
        let _ = to_ui.try_send(UiEvent::FatalError {
            cause: ambre_bus::FatalCause::DoorbellTaken,
        });
        return;
    };
    let mut state = LogicState::new(to_ui, to_sync, to_persist);
    state.offload = converter_thread::Offload::started(converter);
    state.clock = SendClock::Live;
    state.wall = crate::versions::WallClock::Live;

    loop {
        // A board still importing brings the loop back without a message: the
        // next pass applies its next slice (`ARCH-030`).
        // An answer of the converter thread rings the same bell (`ARCH-098`).
        // A job in flight bounds the park, so a thread that never answers
        // trips its deadline with nothing queued (`ARCH-108`).
        while from_ui.is_empty()
            && from_sync.is_empty()
            && !state.has_pending_work()
            && !state.offload.has_answers()
            && !state.offload.is_due(converter_thread::now())
        {
            if from_ui.is_disconnected() && from_sync.is_disconnected() {
                // Re-check: a last message may have landed before the drop.
                if from_ui.is_empty() && from_sync.is_empty() {
                    tracing::info!(
                        "Ambre Logic thread exiting (both inbound channels disconnected)"
                    );
                    // Dropping `state` closes the outbound senders, which the
                    // UI thread and the Sync relay observe as `Disconnected`.
                    return;
                }
                break;
            }
            // A window holding a delta brings the loop back at its end, with
            // no message (`SYNC-193`). A job in flight bounds the park at its
            // deadline (`ARCH-108`). The nearer of the two wins.
            let send_in = match (state.send_due(), state.clock.now()) {
                (Some(due), Some(now)) if due <= now => break,
                (Some(due), Some(now)) => Some(
                    std::time::Duration::try_from_secs_f64(
                        (due.since_epoch() - now.since_epoch()).get() / 1_000.0,
                    )
                    .unwrap_or(std::time::Duration::ZERO),
                ),
                _ => None,
            };
            let offload_in = state.offload.wake_in(converter_thread::now());
            match (send_in, offload_in) {
                (Some(a), Some(b)) => waiter.wait_at_most(a.min(b)),
                (Some(timeout), None) | (None, Some(timeout)) => waiter.wait_at_most(timeout),
                (None, None) => waiter.wait(),
            }
        }
        let start = pass_clock();
        state.drain_pass(&from_ui, &from_sync);
        stamp_pass(start);
    }
}

/// The host test of the thread's way out when it cannot wait.
#[cfg(test)]
#[path = "entry_tests.rs"]
mod tests;
