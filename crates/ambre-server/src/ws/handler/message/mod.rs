// ambre-server/src/ws/handler/message/mod.rs

use super::*;

use ambre_core::Flag as _;

use ambre_core::{Sec, TimeSpan};

/// One handler per wire message of a document socket, and its gates.
mod handlers;
/// Whether an update adds a message, and the devices a new message wakes.
mod push_wake;
/// The answers to a wire message the relay refuses.
mod refusals;
pub(super) use handlers::{
    ClockFences, announce_departure, contiguous_prefix, handle_ephemeral, handle_routed_update,
    handle_subscribe, handle_unsubscribe,
};
#[cfg(test)]
pub(super) use handlers::{
    ObjectPut, store_index_row, store_numbered, subscribe_refusal, update_refusal,
};
pub(super) use push_wake::{Posting, handle_update};
#[cfg(test)]
pub(super) use refusals::refusal;
pub(super) use refusals::refuse;
/// Who the relay serves on a live socket.
// Who the relay serves on a live socket: the subscription set, the membership
// recheck, and the presence path kept apart from the history. Each test reads
// the stores back, so it needs Postgres and Redis.
#[cfg(test)]
mod access_tests;
/// The gates of a channel document.
// The gates of a channel document are the gates of any document (`SRV-047`,
// `SRV-048`). The access check resolves a segment to the member rows of its
// channel's `meta` document, so the handlers need no channel branch.
#[cfg(test)]
mod channel_gate_tests;
/// Where a delta lives once sequenced.
// Where a delta lives once sequenced: in its index row, in a batch object, or
// in an object of its own. Each test reads the stores back, so it needs
// Postgres and Redis.
#[cfg(test)]
mod delivery_tests;
/// The delta size cap, checked before any durable write.
// Test for the delta size cap in `handle_update`. The cap is checked before any
// durable write, so an oversized ciphertext must leave the Redis pending list
// empty. Needs a live Redis to observe the (non-)write, so it is gated by `db`.
#[cfg(test)]
mod delta_size_cap_tests;
/// The Ed25519 signature check of an update and of an ephemeral.
#[cfg(test)]
mod ed25519_tests;
/// The author-key check of an ephemeral message.
// Test for the ephemeral author-key check (same idea as the `handle_update`
// check). It needs a live Redis to observe the presence-hash side effect, so it
// is gated by the `db` feature like the other integration tests.
#[cfg(test)]
mod ephemeral_binding_tests;
/// Where the write path stores a delta, and the replay that reads it back.
#[cfg(test)]
mod hot_tail_tests;
/// The postcard round trip of each socket message.
#[cfg(test)]
mod postcard_tests;
/// The push worker's job a new message of a channel hands it.
#[cfg(test)]
mod push_route_tests;
/// The refusals a handler sends, and the fence a refused clock sets.
#[cfg(test)]
mod refusal_tests;
