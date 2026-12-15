#[cfg(test)]
pub(super) use handler::PANIC_DOCUMENT;
pub use handler::{call_upgrade, ws_upgrade};
#[cfg(test)]
pub use pubsub_hub::ConnectionId;
pub use pubsub_hub::{PubSubHub, Topic};

/// The two sockets of the relay: the document plane and the call plane.
mod handler;
/// The one subscription per topic an instance holds, fanned out to its sockets.
mod pubsub_hub;
