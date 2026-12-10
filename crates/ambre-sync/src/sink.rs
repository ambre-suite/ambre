//! The way out of the worker. Every event bound for the Logic thread leaves
//! through [`LogicSink`]. It reads a failure that asks the user for a step as
//! that step.

use super::*;

/// Sink for events flowing Sync -> Logic. Sync no longer shares memory with the
/// Logic thread, so it cannot hold a queue `Sender<LogicEvent>` directly:
/// instead it calls this type-erased closure. In the wasm worker the closure
/// postcard-encodes the event and `postMessage`s it to the Main instance. In
/// native tests it pushes into a `conduit` queue (see [`LogicSink::queue`]).
///
/// `Rc`-backed (clonable, `'static`) so it can be captured by the `spawn_local`
/// HTTP tasks and JS callbacks. Single-threaded by construction (one worker).
#[derive(Clone)]
pub struct LogicSink(std::rc::Rc<dyn Fn(LogicEvent)>);

/// Returned by [`LogicSink::send`]. The send is infallible in practice (the
/// closure always accepts the event); the type mirrors a queue `SendError` so
/// existing call sites are unchanged. The failed event is boxed so the `Err`
/// variant stays small, the `LogicEvent` payload being large. `send` is in
/// practice infallible, so this never allocates on the hot path.
pub struct SendError(pub(super) Box<LogicEvent>);

impl SendError {
    /// Wraps a raw value. The constructor checks nothing.
    pub const fn new(value: Box<LogicEvent>) -> Self {
        Self(value)
    }

    /// Returns the wrapped value.
    pub fn into_inner(self) -> Box<LogicEvent> {
        self.0
    }
}

impl LogicSink {
    /// Wrap an arbitrary emit closure.
    pub fn new(f: impl Fn(LogicEvent) + 'static) -> Self {
        Self(std::rc::Rc::new(f))
    }

    /// A sink backed by a fresh `conduit` queue, returning the receiver so a
    /// (native) test can drain what Sync emits.
    pub fn channel() -> (Self, ambre_bus::conduit::Receiver<LogicEvent>) {
        let (tx, rx) = ambre_bus::conduit::unbounded();
        (
            Self::new(move |ev| {
                let _ = tx.send(ev);
            }),
            rx,
        )
    }

    /// Emit one event to the Logic thread.
    ///
    /// # Errors
    ///
    /// Never today. The sink owns a closure that swallows a closed queue, and
    /// the signature keeps the `Result` for a sink that can refuse.
    pub fn send(&self, event: LogicEvent) -> Result<(), SendError> {
        (self.0)(as_step_owed(event));
        Ok(())
    }
}

/// Tells a failure that asks the user for a step as that step, never as a
/// generic error. A key setup still owed reads as the setup (`SYNC-134`). An
/// answer naming a word this build does not know reads as an update to
/// install (`SYNC-152`). Every error leaves the worker through
/// [`LogicSink::send`], so this one mapping covers every request.
fn as_step_owed(event: LogicEvent) -> LogicEvent {
    match &event {
        LogicEvent::ApiError { failure, .. } => step_owed(*failure).unwrap_or(event),
        _ => event,
    }
}

/// The step `failure` asks the user for, if it asks for one.
fn step_owed(failure: ApiFailure) -> Option<LogicEvent> {
    match failure {
        ApiFailure::Relay {
            code: Some(ambre_core::RefusalCode::SetupRequired),
            ..
        } => Some(LogicEvent::SetupRequired),
        ApiFailure::Unreadable {
            cause: ambre_core::UnreadableCause::UnknownWord,
        } => Some(LogicEvent::UpdateRequired),
        _ => None,
    }
}

/// The event a sign-in or an unlock that `error` ended reads as: the step
/// it asks for, or an authentication error with its failure.
pub(super) fn auth_failed(error: impl http::Reported) -> LogicEvent {
    step_owed(error.failure()).unwrap_or_else(|| {
        crate::log::warning!("Sync: authentication failed: {error}");
        LogicEvent::AuthError {
            cause: ambre_bus::AuthFailure::Api(error.failure()),
        }
    })
}
