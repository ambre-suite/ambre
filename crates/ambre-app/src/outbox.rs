// ambre-app/src/outbox.rs
// ============================================================================
// The launcher's one writer on the UI to Logic queue (`BUS-011`, `BUS-035`).
//
// Several launcher parts send commands of their own: the shell, the landing,
// the route poll, the switchboard, the local store and the vault. None of
// them owns a frame, so none can drive an outbox of its own. They share this
// one, over one `ambre_bus::Outbox`. Their commands leave in call order, and a
// full queue holds a lossless command rather than dropping it.
//
// The switchboard flushes it. That relay runs on every animation frame,
// and on the timer of a hidden page (`CANVAS-075`). A held command thus leaves
// whether the page shows or not.
//
// The handle crosses the shell router's `Send` boundary, so it holds the
// outbox in a Leptos `StoredValue` with local storage. Every call runs on the
// page's main thread. No lock guards it: the Logic thread never reaches it
// (`ARCH-020`).
//
// The raw sender of the queue lives here and nowhere else in the launcher.
// It moves into the queue's one lane, and the views take their ports from that
// lane. So a view and the launcher hold in one order (`BUS-035`, `BUS-037`).
// ============================================================================

use ambre_bus::conduit::Sender;
use ambre_bus::{
    ChannelPlane, Embed, Lane, LossyOutcome, Mutation, Outbox, PlaneOf, Port, SendOutcome,
    is_lossy_class,
};
use ambre_core::Role;
use ambre_core::id::{Document, Id};
use ambre_logic::app::{AppCommand, LogicCommand};
use ambre_murmure::message::Murmure;
use leptos::prelude::{LocalStorage, StoredValue, UpdateValue, WithValue};

/// Whether the outbox refused a command the relay has not told the user of
/// yet (`BUS-018`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Refusal {
    #[default]
    Told,
    Untold,
}

/// The queue's one lane, the launcher's outbox on it, and the refusal the
/// relay still owes the user.
struct Hold {
    lane: Lane<AppCommand, Murmure>,
    outbox: Outbox<AppCommand, Murmure>,
    refusal: Refusal,
}

/// The send path of every launcher sender that has no frame of its own.
///
/// One per page. Cheap to clone, and every clone writes into the same outbox,
/// so the order across all of them is the order of the calls.
#[derive(Clone)]
pub(crate) struct ShellOutbox {
    hold: StoredValue<Hold, LocalStorage>,
}

impl ShellOutbox {
    /// The outbox over `to_logic`, the one sender of the UI to Logic queue
    /// the launcher keeps. The queue's one lane is made here (`BUS-037`).
    pub(crate) fn new(to_logic: Sender<LogicCommand>) -> Self {
        Self::with_lane(Lane::new(to_logic))
    }

    /// The outbox with an explicit hold bound, so a test reaches the refusal
    /// without sixty-four commands.
    #[cfg(test)]
    pub(crate) fn with_capacity(
        to_logic: Sender<LogicCommand>,
        capacity: ambre_core::Count<ambre_bus::outbox::HeldCommands>,
    ) -> Self {
        Self::with_lane(Lane::with_capacity(to_logic, capacity))
    }

    fn with_lane(lane: Lane<AppCommand, Murmure>) -> Self {
        let outbox = Outbox::new(lane.port());
        Self {
            hold: StoredValue::new_local(Hold {
                lane,
                outbox,
                refusal: Refusal::Told,
            }),
        }
    }

    /// A port over the same lane, for one view's own outbox (`BUS-033`).
    ///
    /// The view holds through the launcher's lane, so a close the launcher
    /// sends never overtakes an edit the view holds (`BUS-037`). Once the
    /// page drops the lane, the port carries nothing.
    pub(crate) fn port<A: Mutation + 'static, P: ChannelPlane + PlaneOf<P> + 'static>(
        &self,
    ) -> Port<A, P>
    where
        AppCommand: Embed<A>,
        Murmure: PlaneOf<P>,
    {
        self.hold
            .try_with_value(|hold| hold.lane.port())
            .unwrap_or_else(Port::closed)
    }

    /// Send one lossless command, or hold it for the relay to flush.
    ///
    /// A command the outbox refuses at its bound is lost, and the relay tells
    /// the user on its next turn. The caller reflects the command in its own
    /// state only when the outcome is accepted (`BUS-018`).
    pub(crate) fn send(&self, cmd: LogicCommand) -> SendOutcome {
        self.hold
            .try_update_value(|hold| {
                let outcome = hold.outbox.send(cmd);
                if outcome == SendOutcome::Refused {
                    hold.refusal = Refusal::Untold;
                }
                outcome
            })
            .unwrap_or(SendOutcome::Disconnected)
    }

    /// Send one command on the class its application names for it.
    ///
    /// A lossy command takes the lossy send and drops on a full queue, since
    /// its sender offers it again (`BUS-024`). Every other command takes
    /// [`send`](Self::send).
    pub(crate) fn offer(&self, cmd: LogicCommand) {
        if is_lossy_class(&cmd) {
            let outcome = self
                .hold
                .try_with_value(|hold| hold.outbox.send_lossy(cmd))
                .unwrap_or(LossyOutcome::Disconnected);
            if outcome == LossyOutcome::Dropped {
                tracing::debug!("a lossy launcher command dropped, its sender offers it again");
            }
        } else {
            self.send(cmd);
        }
    }

    /// Offer the held commands to the queue, oldest first. The relay calls it
    /// once per turn, before anything newer leaves.
    pub(crate) fn flush(&self) -> SendOutcome {
        self.hold
            .try_update_value(|hold| hold.outbox.flush())
            .unwrap_or(SendOutcome::Disconnected)
    }

    /// Whether the outbox holds a command the Logic thread has not taken.
    /// The relay raises the busy notice while it is `true` (`BUS-016`).
    pub(crate) fn is_busy(&self) -> bool {
        self.hold
            .try_with_value(|hold| hold.outbox.is_busy())
            .unwrap_or(false)
    }

    /// Take the role of the user on a document, and answer whether the right
    /// to write changed (`BUS-050`).
    pub(crate) fn set_role(&self, document_id: Id<Document>, role: Role) -> bool {
        self.hold
            .try_with_value(|hold| hold.lane.set_role(document_id, role))
            .unwrap_or(false)
    }

    /// Whether the user can write `document_id`, by the last role the lane
    /// took.
    pub(crate) fn writing(&self, document_id: Id<Document>) -> ambre_chrome::Writing {
        let read_only = self
            .hold
            .try_with_value(|hold| hold.lane.reads_only(document_id))
            .unwrap_or(false);
        if read_only {
            ambre_chrome::Writing::ReadOnly
        } else {
            ambre_chrome::Writing::Allowed
        }
    }

    /// Whether the user tried to write a document they may only read since
    /// the last call.
    pub(crate) fn take_read_only_attempt(&self) -> bool {
        self.hold
            .try_with_value(|hold| hold.lane.take_read_only_attempt())
            .unwrap_or(false)
    }

    /// Whether a command was refused since the last call. The relay tells the
    /// user once per refusal episode, rather than writing a log line nobody
    /// reads (`BUS-018`).
    pub(crate) fn take_refusal(&self) -> bool {
        self.hold
            .try_update_value(|hold| std::mem::take(&mut hold.refusal) == Refusal::Untold)
            .unwrap_or(false)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "outbox_tests.rs"]
mod tests;
