//! The call proofs on a receiver of real hardware (`ambre-spec-call-proofs.md`).
//!
//! One run starts the relay and the SFU, and a proof host in front of them. The host serves the
//! application, built under the cargo profile of the release, to the receiver under test. That
//! receiver is a phone on the network, or a Chrome with its GPU on this desktop. It injects one
//! probe script into the page, and starts the call worker through a timer script
//! (`proof/probe.js`, `proof/call_shim.js`). The shipped code runs unchanged: the scripts read it
//! and post what they read to the host.
//!
//! Headless Chrome pages on this machine are the senders. Each is a member of one channel,
//! signed in through the relay, in one video call with a fake camera. They seal through their
//! own call worker, so the receiver opens real sealed chunks.
//!
//! The run measures in phases, then prints each figure against its threshold with a verdict.
//! No CI job runs it: `just call-proof-android`, `just call-proof-ios` and
//! `just call-proof-desktop` run it by hand.

pub use figures::{
    Figure, Sizes, Verdict, Window, chunk_figures, date, echo_figure, paint_figures, seal_figures,
    table, video_figures,
};

/// The figures a run measures, each judged against its threshold.
mod figures;
/// The plan, the proof host and the probe it injects.
mod host;
/// The run of one call proof, from the services to the result.
#[cfg(test)]
mod run;
/// The thresholds a proof reads its figures against.
pub mod threshold;

pub use host::{Bound, Host, Plan, Receiver};
