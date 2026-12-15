// ambre-logic/src/data/mod.rs
// ============================================================================
// Application data plane: route typed app commands to a document's state, apply
// remote CRDT deltas / ephemeral payloads, and export snapshots for compaction.
// All methods borrow `LogicState` and emit through its outbound senders.
// ============================================================================

use super::{
    AppCommand, AppEvent, DocState, DocType, Document, FixedBytes, HELD_EDITS_LIMIT, HashMap, Id,
    LogicState, PersistWrite, Readiness, Relay, Request, RestCommand, RestEvent, Restore, Seq,
    SessionNonce, SignedDelta, Snapshot, SnapshotPurpose, SnapshotVerdict, SyncCommand,
    ToileRequest, ToileState, UiEvent, User, authored_by, converting, deck_export, snapshot_check,
};
// The deck's PDF export is answered here rather than inside `ToileState`.
// This file therefore names the two Toile bus types the rest of the module
// reaches only through `AppCommand` / `AppEvent`. A command that needs the
// converter module waits in `converting` first.
use ambre_bus::Mutation;
use ambre_bus::interop::{
    Direction, ExportedFile, FileFormat, InteropAnswer, InteropError, InteropRequest,
};
use ambre_bus::sync_warning::SyncWarningCode;
use ambre_toile::message::{ToileCommand, ToileEvent, ToileExport, ToileReport};

use ambre_core::LoroPayloadRef;

/// The gate on edits, and the routing of an application command.
mod command;
/// The exports of the data plane and the files they answer with.
mod export;
/// The restore, the creation and the seed of a document.
mod lifecycle;
/// The media of a Prose document, and the files each engine offloads.
mod media;
/// The outcome of a command, fanned out to the UI thread, Sync and the store.
mod outcome;
/// The slices of the loop: an import or a conversion still under way.
mod pending;
/// The print of a Trame sheet, run in slices.
mod print;
/// Signed deltas, ephemerals, peers and snapshots from the other side.
mod remote;
/// The lowering of a service request, and the routing of its answer.
mod service;

pub(crate) use export::deck_file_answer;
