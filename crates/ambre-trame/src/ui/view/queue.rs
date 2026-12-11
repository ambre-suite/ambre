//! The outbound queue of the view: the viewport requests it coalesces, and the
//! refusal of a send.

use crate::message::TrameCommand;

/// The one-slot viewport queue (`TRAME-UI-025`). Every request source writes
/// through [`coalesce`](Self::coalesce) or
/// [`coalesce_cells`](Self::coalesce_cells), so the slot holds at most one
/// request. The frame flush drains it once.
#[derive(Default)]
pub(super) struct ViewportQueue {
    pending: Option<PendingViewport>,
}

/// The request the slot holds, and what it covers.
#[derive(Debug, Clone)]
pub(super) enum PendingViewport {
    /// The whole window.
    Window(TrameCommand),
    /// The cells of a ranged change alone (`TRAME-UI-184`).
    Cells(TrameCommand),
}

impl PendingViewport {
    /// The command to send.
    pub(super) fn command(&self) -> &TrameCommand {
        match self {
            Self::Window(cmd) | Self::Cells(cmd) => cmd,
        }
    }
}

impl ViewportQueue {
    /// Replace the pending request with `cmd`, a request for the whole
    /// window; the newest request wins.
    pub(super) fn coalesce(&mut self, cmd: TrameCommand) {
        self.pending = Some(PendingViewport::Window(cmd));
    }

    /// Hold `cmd`, a request for the cells of a ranged change. A pending
    /// request for the whole window covers it, and two ranged requests become
    /// one over both, under the newer version.
    pub(super) fn coalesce_cells(&mut self, cmd: TrameCommand) {
        self.pending = match self.pending.take() {
            None => Some(PendingViewport::Cells(cmd)),
            Some(window @ PendingViewport::Window(_)) => Some(window),
            Some(PendingViewport::Cells(held)) => {
                Some(PendingViewport::Cells(spanning(&held, cmd)))
            }
        };
    }

    /// Take the one pending request, if any, leaving the slot empty.
    pub(super) fn take(&mut self) -> Option<PendingViewport> {
        self.pending.take()
    }

    /// Restore a request the queue just dropped (`BUS-024`).
    pub(super) fn re_offer(&mut self, pending: PendingViewport) {
        self.pending = Some(pending);
    }
}

/// One request over the cells `held` and `newer` ask for, under the version
/// of `newer`. Either one that is no viewport request is kept as it is.
pub(super) fn spanning(held: &TrameCommand, newer: TrameCommand) -> TrameCommand {
    let (
        TrameCommand::ScrollViewport {
            row_start: r0,
            row_end: r1,
            col_start: c0,
            col_end: c1,
            ..
        },
        TrameCommand::ScrollViewport {
            version,
            row_start,
            row_end,
            col_start,
            col_end,
        },
    ) = (held, &newer)
    else {
        return newer;
    };
    TrameCommand::ScrollViewport {
        version: *version,
        row_start: (*row_start).min(*r0),
        row_end: (*row_end).max(*r1),
        col_start: (*col_start).min(*c0),
        col_end: (*col_end).max(*c1),
    }
}

/// Backpressure outcome of a lossless UI->Logic send. Mirrors the two
/// `ambre_bus::conduit::TrySendError` variants without carrying the (large) `LogicCommand`
/// payload, so the `Err` path stays cheap (see `clippy::result_large_err`).
pub(crate) enum SendError {
    /// The outbox took the command nowhere: the queue was full and the hold
    /// queue already stood at its bound. Nothing carries it further, so the
    /// caller MUST NOT reflect it in the view state (`BUS-018`).
    Refused,
    /// The Logic thread is gone; the queue is permanently disconnected.
    Disconnected,
}
