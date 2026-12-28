// ambre-trame/src/logic/test_support.rs
// ============================================================================
// MockSyncHandle -- a test double for the Sync thread.
//
// Controller tests exercise `TrameState` against a realistic collaboration loop
// without a network. A `MockSyncHandle` plays the Sync worker, capturing the
// `SyncCommand`s a controller emits through the `ambre_bus::CommandSink` seam.
// It relays the captured CRDT deltas to a peer controller's `apply_remote`.
//
// In production the Logic dispatcher (`ambre-logic::LogicState`) reads a
// `TrameOutcome` and pushes `SyncCommand::SendUpdate` / `SendEphemeral` onto the
// Logic->Sync queue. `TrameState` is a typed `DocState` variant that holds no
// transport handle of its own (see `trame-engine` and
// `ambre-spec-message-bus.md`). `MockSyncHandle::absorb` reproduces that exact
// relay step over the `TrameOutcome` API, so tests drive the same `SyncCommand`s
// through the same `CommandSink` seam the dispatcher emits.
// ============================================================================

use ambre_core::index::{Len, Pos};
use std::cell::RefCell;
use std::rc::Rc;

use crate::message::TrameEvent;
use ambre_bus::{CommandSink, SyncCommand};
use ambre_core::id::{Document, Id};

use crate::{TrameOutcome, TrameState};

/// In-memory stand-in for the Sync thread.
///
/// Implements [`CommandSink`], so a controller (or, today, [`Self::absorb`])
/// pushes `SyncCommand`s into it; tests then inspect them or relay the CRDT
/// deltas to a peer. Cheap to [`Clone`] -- clones share one buffer (`Rc`),
/// matching how a single Sync handle is shared by reference in production.
#[derive(Clone, Default)]
pub struct MockSyncHandle {
    sent: Rc<RefCell<Vec<SyncCommand>>>,
}

impl CommandSink for MockSyncHandle {
    fn send(&self, cmd: SyncCommand) {
        self.sent.borrow_mut().push(cmd);
    }
}

impl MockSyncHandle {
    /// A fresh handle with an empty capture buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Push a controller outcome through the sink exactly as the Logic
    /// dispatcher does in production: a CRDT delta becomes
    /// [`SyncCommand::SendUpdate`], an ephemeral payload becomes
    /// [`SyncCommand::SendEphemeral`]. Both are tagged with `document_id`.
    pub fn absorb(&self, document_id: Id<Document>, outcome: &TrameOutcome) {
        if let Some(payload) = &outcome.update {
            self.send(SyncCommand::SendUpdate {
                document_id,
                payload: payload.clone(),
                summary: None,
            });
        }
        if let Some(payload) = &outcome.ephemeral {
            self.send(SyncCommand::SendEphemeral {
                document_id,
                payload: payload.clone(),
            });
        }
    }

    /// Number of commands captured so far.
    pub fn len(&self) -> usize {
        self.sent.borrow().len()
    }

    /// Whether anything has been captured.
    pub fn is_empty(&self) -> bool {
        self.sent.borrow().is_empty()
    }

    /// Drain and return every captured command, leaving the buffer empty.
    pub fn drain(&self) -> Vec<SyncCommand> {
        std::mem::take(&mut *self.sent.borrow_mut())
    }

    /// Drain only the CRDT-update payloads (`SendUpdate`), in capture order.
    /// Other captured commands are dropped -- this is the relay payload a
    /// peer needs.
    pub fn drain_update_payloads(&self) -> Vec<ambre_core::Payload<ambre_core::DeltaBytes>> {
        self.drain()
            .into_iter()
            .filter_map(|cmd| match cmd {
                SyncCommand::SendUpdate { payload, .. } => Some(payload),
                _ => None,
            })
            .collect()
    }

    /// Deliver every pending CRDT delta to `peer` via [`TrameState::apply_remote`],
    /// draining the buffer. Returns the peer's flattened display events, so a
    /// test can assert on conflict detection or viewport resets triggered by the
    /// merge. This is the "B receives A's edits" half of a two-peer loop.
    pub fn deliver_updates_to(&self, peer: &mut TrameState) -> Vec<TrameEvent> {
        self.drain_update_payloads()
            .iter()
            .flat_map(|payload| peer.apply_remote(payload))
            .collect()
    }
}

/// The cell at `row`, `col`.
pub fn at(row: u32, col: u32) -> crate::CellPos {
    crate::CellPos::new(Pos::<crate::Row>::new(row), Pos::<crate::Col>::new(col))
}

/// The rectangle from `(r1, c1)` to `(r2, c2)`, both corners included.
pub fn rect(r1: u32, c1: u32, r2: u32, c2: u32) -> crate::CellRect {
    crate::CellRect::spanning(at(r1, c1), at(r2, c2))
}

/// A merge block `rows` tall and `cols` wide.
pub fn span(rows: u32, cols: u32) -> crate::MergeSpan {
    crate::MergeSpan::new(Len::<crate::Row>::new(rows), Len::<crate::Col>::new(cols))
}

/// The commands of a cut of `from` pasted at `to`, on the sheet on screen or,
/// with `over`, on that one, which stays on screen. The payload is blank, so a
/// block that can no longer move pastes nothing.
pub fn move_commands(
    from: crate::CellRect,
    to: crate::CellPos,
    over: Option<ambre_core::id::Id<ambre_core::id::Sheet>>,
) -> Vec<crate::TrameCommand> {
    use crate::TrameCommand;
    let mut commands = vec![
        TrameCommand::SetActiveCell {
            row: from.top_left.row,
            col: from.top_left.col,
            corner_row: from.bottom_right.row,
            corner_col: from.bottom_right.col,
            extra: vec![],
            kind: crate::SelectionKind::Cells,
        },
        TrameCommand::CutRange(ambre_bus::CopyTicket::FIRST),
    ];
    commands.extend(over.map(|sheet_id| TrameCommand::ActivateSheet { sheet_id }));
    commands.push(TrameCommand::PasteCut {
        ticket: ambre_bus::CopyTicket::FIRST,
        target: to,
        payload: crate::ClipboardPayload::default(),
    });
    commands
}

/// The `n`-th edit session token a view mints, counting from one.
pub fn session(n: u64) -> ambre_bus::Token<crate::EditSession> {
    (1..n).fold(ambre_bus::Token::FIRST, |token, _| token.next())
}

/// The defined name `text`, which a test writes with a name's shape.
///
/// # Panics
///
/// When `text` does not have a name's shape.
pub fn name(text: &str) -> ambre_core::Validated<crate::DefinedName> {
    ambre_core::Validated::<crate::DefinedName>::parse(text)
        .expect("a test name has a name's shape")
}

/// The sheet name `text`, which a test writes under the rule a rename obeys.
///
/// # Panics
///
/// When the rule refuses `text`.
pub fn sheet(text: &str) -> crate::message::SheetName {
    crate::message::SheetName::new(text).expect("a test sheet name obeys the rule")
}

#[cfg(not(target_arch = "wasm32"))]
impl TrameState {
    /// What the panels of the rules read, as the Logic thread tells it.
    pub(crate) fn data_rules_shown(&self) -> crate::message::TrameEvent {
        self.data_rules_event()
    }

    /// The sheet on screen.
    pub(crate) fn shown_sheet(&self) -> ambre_core::Id<ambre_core::id::Sheet> {
        self.active_sheet.clone()
    }

    /// The active cell and the far corner of the tracked selection.
    pub(crate) fn selection_corners(&self) -> (ambre_bus::CellPos, ambre_bus::CellPos) {
        (self.active, self.selection.corner)
    }
}

/// Run a whole sweep, one slice per call, and count the slices that wrote:
/// the slices of the lines, then the one of their generations.
pub fn sweep(state: &mut TrameState) -> usize {
    state.start_sweep();
    let mut slices = 0;
    while state.has_pending_work() {
        if state.resume().update.is_some() {
            slices += 1;
        }
    }
    slices
}
