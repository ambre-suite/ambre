// ambre-bus/src/lossy.rs
// ============================================================================
// The send discipline of the lossy class (`BUS-023`, `BUS-024`).
//
// A lossy command asks the Logic thread for something the screen already shows:
// a viewport slice, a hit test, a set of aggregates. A full queue drops it,
// and the next frame offers it again. The application names each such command
// through `Mutation::traffic`. Any other command carries intent given once, so
// the lossy class refuses it and the caller owes the outbox (`BUS-011`).
//
// The caller reads the outcome. A dropped command it does not re-offer leaves
// the screen ahead of the document, which is the state `BUS-018` bans.
// ============================================================================

use crate::{ChannelPlane, LogicCommand, Mutation, Port, Traffic};

/// What one lossy send did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LossyOutcome {
    /// The command reached the queue.
    Sent,
    /// The queue was full. Nothing holds the command, so the caller re-offers
    /// it on the next frame or undoes what it drew for it (`BUS-024`).
    Dropped,
    /// The command changes the document, and the lossy class carries no such
    /// command (`BUS-023`). Nothing was sent: the caller owes it the outbox.
    Refused,
    /// The Logic thread is gone. This queue carries nothing again.
    Disconnected,
}

impl LossyOutcome {
    /// Whether the command reached the Logic thread.
    ///
    /// The caller reflects a command in its own state only when this is `true`.
    pub fn sent(self) -> bool {
        matches!(self, Self::Sent)
    }
}

/// Whether the lossy class may carry `cmd`.
///
/// The class is one document or channel command that its application names
/// lossy and that changes nothing. Every other command belongs to the
/// lossless path: a mutation, a command its application leaves lossless, and
/// every command of the service and control planes.
pub fn is_lossy_class<A: Mutation, P: ChannelPlane>(cmd: &LogicCommand<A, P>) -> bool {
    match cmd {
        LogicCommand::App { command, .. } => lossy(command),
        LogicCommand::Channel { command, .. } => lossy(command),
        _ => false,
    }
}

/// Whether one content command is lossy and changes nothing. A mutation
/// named lossy by mistake still takes the lossless path (`BUS-023`).
fn lossy<C: Mutation>(command: &C) -> bool {
    command.traffic() == Traffic::Lossy && !command.is_mutating()
}

/// Send one lossy command, and say what became of it.
///
/// Never blocks: the UI thread runs the frame. A full queue drops the
/// command rather than holding it, because the next frame carries the same
/// request over a state that has moved on. So does a lane that holds an older
/// command, which the request must not overtake (`BUS-037`). A view reaches it through
/// [`Outbox::send_lossy`](crate::Outbox::send_lossy).
pub(crate) fn send_lossy<A: Mutation, P: ChannelPlane>(
    to_logic: &Port<A, P>,
    cmd: LogicCommand<A, P>,
) -> LossyOutcome {
    if !is_lossy_class(&cmd) {
        return LossyOutcome::Refused;
    }
    to_logic.send_now(cmd)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "lossy_tests.rs"]
mod tests;
