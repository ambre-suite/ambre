//! What happens to the edits a relay did not take: it fails, it restarts, or it
//! refuses them (`ambre-spec-sync.md`, `SYNC-159`, `BUS-070`).

/// The unit tests of this module.
#[cfg(test)]
#[path = "unsent_tests.rs"]
mod tests;
