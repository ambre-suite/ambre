//! The call worker: the third instance of the client during a call
//! (`ambre-spec-call-media.md section 3`, `ambre-spec-architecture.md section 2`).
//!
//! The browser hands each encoded audio and video chunk to a transform that runs here. The worker
//! seals each chunk a sender hands it, and opens each chunk a receiver hands it, before the
//! decoder reads it (`CALL-001`, `CALL-003`, `CALL-022`). It holds the sender keys of its
//! current call alone, which the Sync worker hands it on a port of their own (`CALL-004`,
//! `CALL-064`). The end of the call drops every one of them (`CALL-029`).
//!
//! The wasm entry in `worker.rs` carries the frames and the port.

/// The watch of the sender of one receive slot.
mod slot;
/// The call worker and what each of its steps answers.
mod state;
/// The wasm entry of the worker: the port and the frames of each transform.
#[cfg(target_arch = "wasm32")]
mod worker;

pub use slot::SlotWatch;
pub use state::{CallWorker, Handled, Opened, Unsealed};

/// The host tests of the seal, the open and the erase.
#[cfg(test)]
mod tests;
