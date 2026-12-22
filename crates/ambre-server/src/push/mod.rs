//! Web Push: the relay wakes a device with every tab closed
//! (`ambre-spec-murmure-notifications.md` section 3).
//!
//! A push carries no payload. The relay signs it with its VAPID key, posts it
//! to the push service the subscription names, and learns no more than
//! `ZK-016` allows.

/// The endpoint of a subscription and the push services the relay lists.
pub mod endpoint;
/// The queue of pushes and the worker that sends them.
pub mod send;
/// The VAPID key and the header it signs.
pub mod vapid;

pub use send::{FanOut, PushState, Pusher};
