//! The typed result of a command: the events for the UI, and the payloads
//! for the Sync worker.

use crate::TrameEvent;

/// Outcome of processing a [`TrameCommand`](crate::TrameCommand): display events for the UI Thread,
/// plus optional CRDT and ephemeral payloads to forward to the Sync thread.
///
/// The Logic dispatcher sends `display` to the UI, `update` / `ephemeral` to
/// Sync as [`SyncCommand::SendUpdate`](ambre_bus::SyncCommand::SendUpdate) /
/// [`SyncCommand::SendEphemeral`](ambre_bus::SyncCommand::SendEphemeral). This
/// is the *lossless* path required by the architecture: no app content is
/// silently dropped.
pub struct TrameOutcome {
    /// Display events destined for the UI Thread.
    pub display: Vec<TrameEvent>,
    /// Binary CRDT delta (Loro `ExportMode::Updates`) to encrypt and broadcast.
    pub update: Option<ambre_core::Payload<ambre_core::DeltaBytes>>,
    /// Ephemeral (presence) payload to encrypt and broadcast.
    pub ephemeral: Option<ambre_core::Payload<ambre_core::EphemeralBytes>>,
}

impl TrameOutcome {
    /// Convenience: display events only, no sync payloads.
    pub fn display_only(events: Vec<TrameEvent>) -> Self {
        Self {
            display: events,
            update: None,
            ephemeral: None,
        }
    }
}
