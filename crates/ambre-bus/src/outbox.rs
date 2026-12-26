// ambre-bus/src/outbox.rs
// ============================================================================
// A view's one way to write to the Logic thread (`BUS-011`, `BUS-016`,
// `BUS-018`, `BUS-023`).
//
// A view holds a bounded queue to the Logic thread and must never block, so
// every send is a try. The outbox owns the view's `Port`, which has no send of
// its own outside this crate, and offers two sends.
//
// A lossy command drops itself on a full queue, and the next frame resends the
// state. A lossless one carries intent the user gave once. The outbox holds
// such a command instead, reads busy while it holds anything, and the view
// refuses input until the queue drains. Past `HOLD_CAPACITY` it refuses the
// command and says so, and the view then leaves its own state alone
// (`BUS-018`).
// ============================================================================

use std::cell::{Cell, RefCell};
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;

use ambre_core::id::{Document, Id};
use ambre_core::{Count, NarrowCount, Role};

use crate::conduit::{Sender, TrySendError};
use crate::lossy::send_lossy;
use crate::{ChannelPlane, Embed, LogicCommand, LossyOutcome, Mutation, NoChannels, PlaneOf, Port};

/// Commands one lane holds before it refuses the next.
///
/// A view stops accepting input on the first held command, so the lane takes
/// what one frame already had in flight and nothing more. Sixty-four is well
/// above that and still a bound.
pub const HOLD_CAPACITY: Count<HeldCommands> = Count::new(64);

/// The lossless commands a lane holds for a full queue.
pub enum HeldCommands {}

impl NarrowCount for HeldCommands {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("HeldCommands");
}

/// What one lossless send did, and what the outbox holds after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendOutcome {
    /// The command reached the queue, and the outbox holds nothing.
    Sent,
    /// The queue was full, or the lane held an older command. The lane holds
    /// this one for a later frame, and the view is busy until the queue
    /// drains.
    Held,
    /// The hold queue is full, so the outbox took nothing. Nothing carries the
    /// command any further, and the view MUST NOT act as though it left
    /// (`BUS-018`).
    Refused,
    /// The command writes a document this user may only read (`BUS-050`).
    /// Nothing left, and the view MUST NOT act as though it did.
    ReadOnly,
    /// The Logic thread is gone. This queue carries nothing again.
    Disconnected,
}

/// Whether a refused write waits for the shell to tell the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Attempt {
    #[default]
    Told,
    Untold,
}

impl SendOutcome {
    /// Whether the command is on its way to the Logic thread.
    ///
    /// The view reflects a command in its own state only when this is `true`.
    pub fn accepted(self) -> bool {
        matches!(self, Self::Sent | Self::Held)
    }
}

/// The one hold queue of a UI to Logic queue, which every port over that
/// queue shares (`BUS-037`).
///
/// A view and the launcher each own an outbox, and each outbox holds through
/// its port. Were each to hold apart, a close the launcher sent after an edit
/// could leave first, and the Logic thread would drop the edit (`BUS-005`).
/// One lane gives every sender one order, the order of the calls.
///
/// Every call runs on the Main thread, so a `Cell` is the whole guard and no
/// lock is taken (`ARCH-020`). The lane is `!Send`, as each end it serves is.
pub struct Lane<S, Q: ChannelPlane = NoChannels> {
    shared: Rc<Held<S, Q>>,
}

impl<S, Q: ChannelPlane> Clone for Lane<S, Q> {
    fn clone(&self) -> Self {
        Self {
            shared: Rc::clone(&self.shared),
        }
    }
}

impl<S: Mutation + 'static, Q: ChannelPlane + 'static> Lane<S, Q> {
    /// The lane of `to_logic`, holding up to [`HOLD_CAPACITY`] commands.
    pub fn new(to_logic: Sender<LogicCommand<S, Q>>) -> Self {
        Self::with_capacity(to_logic, HOLD_CAPACITY)
    }

    /// A lane with an explicit hold bound. A test drives the refusal branch
    /// through a small one instead of filling sixty-four slots.
    pub fn with_capacity(
        to_logic: Sender<LogicCommand<S, Q>>,
        capacity: Count<HeldCommands>,
    ) -> Self {
        Self {
            shared: Rc::new(Held {
                to_logic,
                queue: Cell::new(VecDeque::new()),
                capacity,
                read_only: RefCell::new(HashSet::new()),
                attempt: Cell::new(Attempt::Told),
            }),
        }
    }

    /// Take the role of the user on `document_id`. From now on the lane
    /// refuses each write of a document they may only read (`BUS-050`).
    /// Answers whether the right to write changed.
    pub fn set_role(&self, document_id: Id<Document>, role: Role) -> bool {
        let mut read_only = self.shared.read_only.borrow_mut();
        if role.can_write_document() {
            read_only.remove(&document_id)
        } else {
            read_only.insert(document_id)
        }
    }

    /// Whether the last role the lane took lets the user only read
    /// `document_id`.
    pub fn reads_only(&self, document_id: Id<Document>) -> bool {
        self.shared.read_only.borrow().contains(&document_id)
    }

    /// Whether a write was refused on its role since the last call. The shell
    /// asks once per turn, so a burst of letters gives one notice.
    pub fn take_read_only_attempt(&self) -> bool {
        self.shared.attempt.take() == Attempt::Untold
    }

    /// A port for one sender of commands `A` on the plane `P`, which this
    /// lane embeds into `S` and `Q` on the way in.
    pub fn port<A, P>(&self) -> Port<A, P>
    where
        S: Embed<A>,
        Q: PlaneOf<P>,
        P: ChannelPlane,
    {
        Port::over(Rc::clone(&self.shared) as Rc<dyn Queue<A, P>>)
    }
}

/// What a port does with a command, whatever the vocabulary of the lane under
/// it. The lane embeds the command first, so it holds the queue's own type.
pub(crate) trait Queue<A, P: ChannelPlane> {
    fn send(&self, cmd: LogicCommand<A, P>) -> SendOutcome;
    fn send_now(&self, cmd: LogicCommand<A, P>) -> LossyOutcome;
    fn flush(&self) -> SendOutcome;
    fn held(&self) -> Count<HeldCommands>;
    fn ask_write(&self, document_id: Id<Document>) -> bool;
    fn right_to(&self, document_id: Id<Document>) -> WriteRight;
}

/// What the role of the user lets a page do to its document (`BUS-050`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteRight {
    /// The user may change it, or no role is known yet.
    Granted,
    /// The user may only read it.
    Refused,
}

/// The queue's sender and what the lane holds for it, oldest first.
struct Held<S, Q: ChannelPlane> {
    to_logic: Sender<LogicCommand<S, Q>>,
    queue: Cell<VecDeque<LogicCommand<S, Q>>>,
    capacity: Count<HeldCommands>,
    /// The documents this user may only read.
    read_only: RefCell<HashSet<Id<Document>>>,
    attempt: Cell<Attempt>,
}

impl<S, Q: ChannelPlane> Held<S, Q> {
    /// Whether the user may write `document_id`. A `false` is kept as an
    /// attempt for the shell to tell.
    fn may_write(&self, document_id: Id<Document>) -> bool {
        let right = self.right(document_id);
        if right == WriteRight::Refused {
            self.attempt.set(Attempt::Untold);
        }
        right == WriteRight::Granted
    }

    fn right(&self, document_id: Id<Document>) -> WriteRight {
        if self.read_only.borrow().contains(&document_id) {
            WriteRight::Refused
        } else {
            WriteRight::Granted
        }
    }

    /// Run `f` over the held commands. `f` sends on the queue and calls back
    /// into no lane, so nothing reads the cell while it is out.
    fn with_queue<R>(&self, f: impl FnOnce(&mut VecDeque<LogicCommand<S, Q>>) -> R) -> R {
        let mut queue = self.queue.take();
        let outcome = f(&mut queue);
        self.queue.set(queue);
        outcome
    }

    /// Take one command into the hold queue, or refuse it at the bound.
    fn hold(
        &self,
        queue: &mut VecDeque<LogicCommand<S, Q>>,
        cmd: LogicCommand<S, Q>,
    ) -> SendOutcome {
        if Count::of(queue.len()) >= self.capacity {
            return SendOutcome::Refused;
        }
        queue.push_back(cmd);
        SendOutcome::Held
    }
}

impl<A, P, S, Q> Queue<A, P> for Held<S, Q>
where
    P: ChannelPlane,
    Q: PlaneOf<P>,
    S: Embed<A> + Mutation,
{
    /// A command sent while the lane holds anything joins the back of it,
    /// whichever port sent the older one. The Logic thread applies the
    /// commands in the order of the calls, and an overtaking command would
    /// reorder them.
    fn send(&self, cmd: LogicCommand<A, P>) -> SendOutcome {
        self.send_embedded(cmd.embed_into::<S, Q>())
    }

    /// A lossy command does not wait behind the held ones, and does not pass
    /// them either: it drops, and its sender offers it again (`BUS-024`).
    fn send_now(&self, cmd: LogicCommand<A, P>) -> LossyOutcome {
        self.send_now_embedded(cmd.embed_into::<S, Q>())
    }

    fn flush(&self) -> SendOutcome {
        self.flush_held()
    }

    fn held(&self) -> Count<HeldCommands> {
        self.held_count()
    }

    fn ask_write(&self, document_id: Id<Document>) -> bool {
        self.may_write(document_id)
    }

    fn right_to(&self, document_id: Id<Document>) -> WriteRight {
        self.right(document_id)
    }
}

/// The bodies of [`Queue`] for [`Held`]. They read the queue's own command
/// type alone, so the wasm holds one copy per queue, not one per port.
impl<S: Mutation, Q: ChannelPlane> Held<S, Q> {
    fn send_embedded(&self, cmd: LogicCommand<S, Q>) -> SendOutcome {
        if let LogicCommand::App {
            document_id,
            command,
        } = &cmd
            && command.is_mutating()
            && !self.may_write(*document_id)
        {
            return SendOutcome::ReadOnly;
        }
        self.with_queue(|queue| {
            if !queue.is_empty() {
                return self.hold(queue, cmd);
            }
            match self.to_logic.try_send(cmd) {
                Ok(()) => SendOutcome::Sent,
                Err(TrySendError::Full(cmd)) => self.hold(queue, cmd),
                Err(TrySendError::Disconnected(_)) => SendOutcome::Disconnected,
            }
        })
    }

    fn send_now_embedded(&self, cmd: LogicCommand<S, Q>) -> LossyOutcome {
        if !self.held_count().is_zero() {
            return LossyOutcome::Dropped;
        }
        match self.to_logic.try_send(cmd) {
            Ok(()) => LossyOutcome::Sent,
            Err(TrySendError::Full(_)) => LossyOutcome::Dropped,
            Err(TrySendError::Disconnected(_)) => LossyOutcome::Disconnected,
        }
    }

    fn flush_held(&self) -> SendOutcome {
        self.with_queue(|queue| {
            while let Some(cmd) = queue.pop_front() {
                match self.to_logic.try_send(cmd) {
                    Ok(()) => {}
                    Err(TrySendError::Full(cmd)) => {
                        queue.push_front(cmd);
                        return SendOutcome::Held;
                    }
                    Err(TrySendError::Disconnected(_)) => return SendOutcome::Disconnected,
                }
            }
            SendOutcome::Sent
        })
    }

    fn held_count(&self) -> Count<HeldCommands> {
        self.with_queue(|queue| Count::of(queue.len()))
    }
}

/// The send path from one view to the Logic thread, and the only one.
///
/// Wraps the view's port, which holds through the lane of its queue. A view
/// owns one per open document and drives it from two places. The command
/// emitters call [`send`](Self::send) or [`send_lossy`](Self::send_lossy), and
/// the frame hook calls [`flush`](Self::flush).
pub struct Outbox<A, P: ChannelPlane = NoChannels> {
    to_logic: Port<A, P>,
}

impl<A, P: ChannelPlane> Outbox<A, P> {
    /// An outbox over `to_logic`. Its hold bound is the lane's.
    pub fn new(to_logic: Port<A, P>) -> Self {
        Self { to_logic }
    }

    /// Whether the lane holds a command the Logic thread has not taken.
    ///
    /// The view refuses input while it is `true`, and publishes it every frame
    /// as its busy signal (`BUS-016`). A command another sender holds makes
    /// it `true` too: the queue is full for every sender alike.
    pub fn is_busy(&self) -> bool {
        !self.held().is_zero()
    }

    /// How many commands the lane holds. For a test and a diagnostic.
    pub fn held(&self) -> Count<HeldCommands> {
        self.to_logic.held()
    }

    /// Send one lossless command, or hold it for a later frame.
    ///
    /// A command sent while the lane holds anything joins the back of the
    /// lane. The Logic thread applies an edit stream in the order the user
    /// typed it, and a command overtaking a held one would reorder that stream.
    pub fn send(&mut self, cmd: LogicCommand<A, P>) -> SendOutcome {
        self.to_logic.send(cmd)
    }

    /// Whether the user may write `document_id` (`BUS-050`). A view asks
    /// before it opens an editor that sends nothing until it closes. The
    /// letters typed there would otherwise be drawn, then refused.
    pub fn ask_write(&self, document_id: Id<Document>) -> bool {
        self.to_logic.ask_write(document_id)
    }

    /// The right of the user on `document_id`, with no attempt behind the
    /// question: the shell tells nothing.
    pub fn right_to(&self, document_id: Id<Document>) -> WriteRight {
        self.to_logic.right_to(document_id)
    }

    /// Offer the held commands to the queue, oldest first, whichever sender
    /// holds them.
    ///
    /// Stops on the first one the queue refuses, so the queue keeps its
    /// order. Returns what the lane holds afterwards: `Sent` when it is
    /// empty, `Held` when the queue filled again.
    pub fn flush(&mut self) -> SendOutcome {
        self.to_logic.flush()
    }

    /// Send one lossy command, or drop it on a full queue (`BUS-024`).
    ///
    /// Refuses, and sends nothing, unless the command's application names it
    /// lossy and it changes nothing (`BUS-023`). The refused command owes
    /// [`send`](Self::send). A lossy command never waits behind the held
    /// ones. It drops while the lane holds anything, and the next frame offers
    /// it again. Its answer carries a version the view checks (`BUS-017`).
    pub fn send_lossy(&self, cmd: LogicCommand<A, P>) -> LossyOutcome
    where
        A: Mutation,
    {
        send_lossy(&self.to_logic, cmd)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "outbox_tests.rs"]
mod tests;
