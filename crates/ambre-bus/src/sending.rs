//! How the local edits of a document leave for the relay (`BUS-070`). The Sync
//! worker tells the Logic thread, which tells the page.
//!
//! A warning is one moment, and a page that raised it forgets it. This is a
//! state: it stands until the worker tells another.

/// Whether the edits of a document leave.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Sending {
    /// The edits leave, or wait on the link or on the storage cap alone.
    #[default]
    Flows,
    /// The relay fails to take them through a fault of its own. The worker
    /// sends them again by itself until it does (`SYNC-159`).
    Retries,
    /// The relay refused one, or the worker dropped one it could not hold.
    /// Nothing more leaves until the document reopens (`SYNC-156`,
    /// `SYNC-234`).
    Stopped,
}
