// ambre-logic/src/lib.rs
// ============================================================================
// Logic thread entry point -- runs in a dedicated wasm_thread, shares the heap
// with the UI Thread and the Sync thread.
//
// Responsibilities:
//   - Own all per-document state via the typed `DocState` registry.
//   - Dispatch typed `LogicCommand`s from the UI Thread: `App` commands route
//     to the owning document's state; lifecycle commands forward to Sync.
//   - Dispatch `LogicEvent`s from the Sync thread back to the UI as `UiEvent`s.
//   - Compute viewport display events (P1 < 15 ms, P2 < 50 ms).
//
// Out of scope:
//   - Cryptography, compression, network -- handled exclusively by ambre-sync.
//   - Rendering -- handled by the UI Thread (wgpu + QuadRenderer + GlyphAtlas).
//
// Transport: UI <-> Logic uses `ambre_bus::conduit` queues in the shared memory
// of the Main instance, carrying typed Rust values by move (no postcard, no
// `Any`). Logic-bound `SyncCommand`s are sent to a link whose receiver is on
// the Main thread, which relays them to the separate Sync worker via
// `postMessage`. `LogicEvent`s arrive the same way in reverse.
// ============================================================================

use ambre_core::Count;
use std::collections::{HashMap, HashSet};

/// The inviter pins of the account, between the settings document and the opens.
mod account_inviters;
/// The closed sums of the content plane over every application's command and event.
pub mod app;
/// The host tests of Murmure's channels, driven through the dispatch.
#[cfg(test)]
mod channels;
/// How long a job of each converter family may run.
mod converter_deadline;
/// The envelopes between the Logic thread and the converter thread.
mod converter_messages;
/// The converter thread, a third thread of the Main instance.
pub mod converter_thread;
/// The converter slots: one module per format family, loaded on first use.
mod converting;
/// The part of a copy the converter thread runs.
pub mod copy_task;
/// The application data plane of `LogicState`.
mod data;
/// The deck's PDF export, recorded one page per pass.
mod deck_export;
/// A long run of operations, cut into deltas the relay takes.
mod delta_cut;
/// The host tests of Murmure's direct messages, driven through the dispatch.
#[cfg(test)]
mod direct;
/// The two inbound dispatchers, and the one route to Murmure (`ARCH-121`).
mod dispatch;
/// Per-document state, one variant per application: [`DocState`].
mod doc_state;
/// The copy of a document.
mod duplicate;
/// The entry point of the Logic thread: [`run`].
mod entry;
/// The avatar picture of a user, decoded for the canvas of the page.
mod faces;
/// The document-fixture loader, registry and driver, behind `fixtures` (I4).
#[cfg(feature = "fixtures")]
pub mod fixtures;
/// The commands held until the session identity, and their replay under it.
mod held_edits;
/// An open document and the caller's role on it.
mod live_doc;
/// The writes to local persistence: [`PersistWrite`].
mod persist_write;
/// The IndexedDB store of snapshots and deltas, which the Main thread drives.
#[cfg(target_arch = "wasm32")]
pub mod persistence;
/// The image of a message, fetched and decoded for its preview.
mod pictures;
/// A history replay imported in slices (`SYNC-131`).
mod replay;
/// Which documents this thread holds, and the reopen of one that left.
mod residency;
/// The order of the local store's writes while their rows are sealed.
pub mod seal_queue;
/// The window that sends a burst of a document's deltas as one.
mod send_window;
/// The settings document of the signed-in user.
pub mod settings;
/// How the settings document rides the Logic thread.
mod settings_flow;
/// The snapshot check against the signed deltas (`AUTHOR-016`).
mod snapshot_check;
/// The host tests of Murmure's spaces, driven through the dispatch.
#[cfg(test)]
mod spaces;
/// Whether this build reads an open document (`RESID-053`).
mod standing;
/// The Logic thread's state and what one pass owes each document.
mod state;
/// What the local store holds, and which copies leave it (`RESID-002`).
pub mod store_ledger;
/// The rows of a user's local store, whose keys name no identifier.
pub mod store_rows;
/// The helpers the host tests of the crate share.
#[cfg(test)]
mod test_support;
/// The host tests of the channels never opened, driven through the dispatch.
#[cfg(test)]
mod unopened;
/// The versions of an open document: their list, an open one, the restore.
mod versions;
/// The load bench of a view's queue (`ambre-spec-budgets.md section 6`).
#[cfg(test)]
mod view_load;
/// The deltas that wait on an operation no delta carries (`AUTHOR-025`).
mod waiting;
/// The send window through the thread (`SYNC-192` to `SYNC-196`).
#[cfg(test)]
mod window_tests;

use ambre_bus::conduit::{Doorbell, Receiver, WorkerSender};
use ambre_bus::{
    DocType, LogicEvent, Relay, Request, RestCommand, RestEvent, Role, Seq, SignedDelta,
    SnapshotPurpose, SnapshotVerdict, SyncCommand,
};
pub use app::{AppCommand, AppEvent, LogicCommand, UiEvent};

use ambre_core::id::{Channel, Document, Id, Snapshot, User};
#[cfg(test)]
use ambre_core::id::{Message, Meta, Segment, Space};
use ambre_core::schema::SchemaError;
use ambre_core::{ConverterModule, FixedBytes, PageLoad, SessionNonce};

use ambre_bus::Instant;
use ambre_prose::ProseState;
use ambre_toile::{ToileRequest, ToileState};
use ambre_trame::TrameState;

pub use doc_state::DocState;
use doc_state::{authored_by, peer_unclaimed};
#[cfg(target_arch = "wasm32")]
use entry::pass_clock;
pub use entry::run;
use held_edits::{HELD_EDITS_LIMIT, HeldEdit, Hold};
use live_doc::{
    DELTAS_PER_SNAPSHOT, HeldReady, HeldRestore, LiveDoc, LoggedDeltas, Readiness, Restore,
};
pub use persist_write::{PersistWrite, SealedWrite};
use standing::{Edits, Standing};
use state::{AnswerFor, Creation, LogicState, PendingSeal, SendClock};
#[cfg(test)]
use test_support::{
    KeptDeltas, identified, remote_delta, sent_by, test_entry, test_link, test_peer, unreadable,
    waiting_delta,
};

/// The tests of one pass: what each document is owed at its end.
#[cfg(test)]
#[path = "pass_tests.rs"]
mod pass_tests;

/// The tests of the authorship of a delta.
#[cfg(test)]
#[path = "authorship_tests.rs"]
mod authorship_tests;

/// The tests of a page rebuilt under its session identity.
#[cfg(test)]
#[path = "rebuilt_tests.rs"]
mod rebuilt_tests;

/// The tests of what a reopened document sends.
#[cfg(test)]
#[path = "own_deltas_tests.rs"]
mod own_deltas_tests;

/// The tests of a document this build cannot read.
#[cfg(test)]
#[path = "standing_tests.rs"]
mod standing_tests;
