//! The port the sender keys leave the Sync worker on, and the queue of the ports the join
//! commands bring (`CALL-064`).

use std::rc::Rc;

use ambre_crypto::call::KeyHandoff;

/// Where the handoffs of the sender keys leave the Sync worker for the call worker. It is
/// the port of a message channel the UI thread created, so no key crosses the Main instance
/// (`CALL-064`). A host test collects the handoffs.
#[derive(Clone)]
pub(crate) struct CallPort(Rc<dyn Fn(KeyHandoff)>);

impl CallPort {
    /// A port that hands each handoff to `hand`.
    #[cfg_attr(
        all(not(test), not(target_arch = "wasm32")),
        expect(dead_code, reason = "only the wasm transport and the tests read it")
    )]
    pub(crate) fn new(hand: impl Fn(KeyHandoff) + 'static) -> Self {
        Self(Rc::new(hand))
    }

    /// Hands `handoff` to the call worker.
    pub(crate) fn hand(&self, handoff: KeyHandoff) {
        (self.0)(handoff);
    }

    /// The port `port` the UI thread transferred with a join. Each handoff crosses as the
    /// bytes of [`KeyHandoff::to_port`], in a buffer the post moves rather than copies.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn over(port: web_sys::MessagePort) -> Self {
        Self::new(move |handoff| {
            handoff.to_port().with_plaintext(|bytes| {
                let array = js_sys::Uint8Array::new_with_length(
                    u32::try_from(bytes.len()).unwrap_or_default(),
                );
                array.copy_from(bytes);
                let buffer = array.buffer();
                if port
                    .post_message_with_transferable(&buffer, &js_sys::Array::of1(&buffer))
                    .is_err()
                {
                    crate::log::warning!("Sync: a key did not reach the call worker");
                }
            });
        })
    }
}

/// Whether `cmd` may bring the port of the call worker: a join or a start of a call alone.
/// The port of any other message is dropped, so it never takes the keys of the next call
/// (`CALL-182`, audit `W727`).
#[must_use]
#[cfg_attr(
    all(not(test), not(target_arch = "wasm32")),
    expect(dead_code, reason = "only the wasm transport and the tests read it")
)]
pub(crate) const fn brings_port(cmd: &ambre_bus::SyncCommand) -> bool {
    matches!(
        cmd,
        ambre_bus::SyncCommand::JoinCall { .. } | ambre_bus::SyncCommand::StartCall { .. }
    )
}

/// The ports the join commands brought, in arrival order, until each command takes one. The
/// worker entry reads the port of a message before it queues the command of that message. It
/// shares this queue with the state of the worker.
#[derive(Clone, Default)]
pub(crate) struct CallPorts(Rc<std::cell::RefCell<std::collections::VecDeque<CallPort>>>);

impl CallPorts {
    /// Holds the port that came with a join command, for [`SyncState::handle_join_call`].
    #[cfg_attr(
        all(not(test), not(target_arch = "wasm32")),
        expect(dead_code, reason = "only the wasm transport and the tests read it")
    )]
    pub(crate) fn offer(&self, port: CallPort) {
        self.0.borrow_mut().push_back(port);
    }

    /// The oldest port a join brought, which its command takes.
    pub(crate) fn take(&self) -> Option<CallPort> {
        self.0.borrow_mut().pop_front()
    }
}
