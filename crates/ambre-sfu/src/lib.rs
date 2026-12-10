//! The selective forwarding unit of a call (`ambre-spec-call-media.md`).
//!
//! It forwards the sealed chunks of a call and opens none of them. Each participant reaches it
//! over str0m with the RustCrypto backend, so no C library holds a key of the hop (`CALL-013`).

/// The check of the admission token a participant presents.
pub mod admit;
/// The str0m configuration of a participant connection.
mod config;
/// The congestion control of each receiver.
pub mod congestion;
/// The forwarding core, which does no I/O.
pub mod forward;
/// The layer of each video track the SFU forwards to one receiver.
pub mod layer;
/// The metrics and their listener.
pub mod metrics;
/// The header fields of one receive slot across switches.
pub mod rewrite;
/// The one module that reads a secret.
pub mod secrets;
/// The process: the media socket and the signalling socket.
pub mod serve;
/// The TURN credentials minted for each participant.
pub mod turn;

/// The simulation of a call over impaired links.
#[cfg(test)]
mod sim;
/// The host tests of the participant connection.
#[cfg(test)]
mod tests;

pub use config::participant_config;
