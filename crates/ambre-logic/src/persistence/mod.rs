//! IndexedDB-backed persistence for Loro CRDT snapshots and deltas.
//!
//! Each user keeps a database of its own, named by the tag of the user and
//! opened once the session names that user (`RESID-037`). Its row keys hold
//! tags the Sync worker derives, never an identifier (`RESID-036`).
//!
//! Keeps a full Loro snapshot per document, and the deltas written since it.
//! An edit then survives a refresh straight from local storage
//! (offline-first), independent of the network. A keystroke appends its delta; a snapshot
//! replaces the document's row and drops the deltas it covers.
//!
//! Threading: every IndexedDB operation is async and resolves through a JS
//! callback, which only fires when an event loop is idle. The Logic thread
//! parks on its doorbell (Atomics-backed) and therefore starves its own event
//! loop. The store is owned and driven by the **Main thread** instead (see
//! `ambre-app`). Logic exports snapshot bytes over an `ambre_bus::conduit`
//! queue, and the Main thread persists them here. Reads/opens return a
//! one-shot receiver the Main thread awaits (never blocking the page).

/// The answer of one request, sent by whichever callback fires first.
mod answer;
/// The version and the object stores of the local store.
mod schema;
/// The IndexedDB store: its rows, its keys and every request it sends.
mod store;

use answer::answer;
use schema::{DB_VERSION, IdbShape, IdbStore, session_of};

pub use store::{Commit, Keep, PersistenceStore, Stored};
