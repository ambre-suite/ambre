use super::*;
use ambre_core::id::Id;

/// A document command of no application. It holds one request that
/// changes nothing, and the three mutation shapes the gate must refuse.
/// It also holds a selection that stays lossless, and a mutation named
/// lossy by mistake.
#[derive(Debug)]
enum Probe {
    Viewport,
    InsertColumn,
    MoveColumn,
    ResizeColumn,
    Select,
    MislabelledDelete,
}

impl Mutation for Probe {
    fn is_mutating(&self) -> bool {
        !matches!(self, Self::Viewport | Self::Select)
    }

    fn traffic(&self) -> Traffic {
        match self {
            Self::Viewport | Self::MislabelledDelete => Traffic::Lossy,
            Self::InsertColumn | Self::MoveColumn | Self::ResizeColumn | Self::Select => {
                Traffic::Lossless
            }
        }
    }
}

fn app(command: Probe) -> LogicCommand<Probe> {
    LogicCommand::App {
        document_id: Id::from_bytes([1; 16]),
        command,
    }
}

fn port(
    slots: ambre_core::Bounded<crate::conduit::ChannelSlots>,
) -> (Port<Probe>, crate::conduit::Receiver<LogicCommand<Probe>>) {
    let (tx, rx) = crate::conduit::local(slots);
    (Port::direct(tx), rx)
}

fn viewport() -> LogicCommand<Probe> {
    app(Probe::Viewport)
}

fn mutations() -> Vec<LogicCommand<Probe>> {
    [Probe::InsertColumn, Probe::MoveColumn, Probe::ResizeColumn]
        .into_iter()
        .map(app)
        .collect()
}

#[test]
fn an_open_channel_takes_a_request_that_changes_nothing() {
    let (tx, rx) = port(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<2>());
    assert_eq!(send_lossy(&tx, viewport()), LossyOutcome::Sent);
    assert_eq!(rx.len().get(), 1);
}

#[test]
fn a_full_channel_drops_the_request_and_says_so() {
    let (tx, rx) = port(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<1>());
    assert_eq!(send_lossy(&tx, viewport()), LossyOutcome::Sent);
    assert_eq!(send_lossy(&tx, viewport()), LossyOutcome::Dropped);
    assert!(!LossyOutcome::Dropped.sent());
    assert_eq!(rx.len().get(), 1);
}

#[test]
fn a_command_that_changes_the_document_never_reaches_the_channel() {
    let (tx, rx) = port(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<8>());
    for cmd in mutations() {
        assert_eq!(send_lossy(&tx, cmd), LossyOutcome::Refused);
    }
    assert_eq!(rx.len().get(), 0);
}

#[test]
fn a_command_that_changes_nothing_but_is_not_named_lossy_is_refused() {
    let (tx, rx) = port(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<1>());
    assert_eq!(send_lossy(&tx, app(Probe::Select)), LossyOutcome::Refused);
    assert_eq!(rx.len().get(), 0);
}

#[test]
fn a_mutation_named_lossy_is_still_refused() {
    let (tx, rx) = port(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<1>());
    let cmd = app(Probe::MislabelledDelete);
    assert_eq!(send_lossy(&tx, cmd), LossyOutcome::Refused);
    assert_eq!(rx.len().get(), 0);
}

#[test]
fn a_command_of_another_plane_is_refused_with_the_mutations() {
    let (tx, rx) = port(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<1>());
    let close = LogicCommand::CloseDocument {
        document_id: Id::from_bytes([2; 16]),
    };
    assert_eq!(send_lossy(&tx, close), LossyOutcome::Refused);
    assert_eq!(rx.len().get(), 0);
}

/// A channel plane whose channel command is the probe, so the gate reads
/// a channel command as it reads a document one.
enum ProbePlane {}

impl ChannelPlane for ProbePlane {
    type Command = Probe;
    type SpaceCommand = std::convert::Infallible;
    type DirectDraft = std::convert::Infallible;
    type Event = std::convert::Infallible;
    type SpaceEvent = std::convert::Infallible;
    type DirectEvent = std::convert::Infallible;
    type Matches = std::convert::Infallible;
}

#[test]
fn a_channel_command_takes_the_class_its_application_names() {
    let (tx, rx) =
        crate::conduit::local(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<4>());
    let to_logic = Port::<std::convert::Infallible, ProbePlane>::direct(tx);
    let channel = |command| LogicCommand::Channel {
        channel_id: Id::from_bytes([3; 16]),
        command,
    };
    assert_eq!(
        send_lossy(&to_logic, channel(Probe::Viewport)),
        LossyOutcome::Sent
    );
    assert_eq!(
        send_lossy(&to_logic, channel(Probe::Select)),
        LossyOutcome::Refused
    );
    assert_eq!(
        send_lossy(&to_logic, channel(Probe::InsertColumn)),
        LossyOutcome::Refused
    );
    assert_eq!(rx.len().get(), 1);
}

#[test]
fn a_gone_logic_thread_is_reported_not_dropped() {
    let (tx, rx) = port(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<1>());
    drop(rx);
    assert_eq!(send_lossy(&tx, viewport()), LossyOutcome::Disconnected);
}
/// A request never passes a command the lane holds for another sender.
/// It drops while the lane holds, and the next frame offers it again.
#[test]
fn a_lossy_request_never_overtakes_a_held_command() {
    let (tx, rx) =
        crate::conduit::local(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<1>());
    let lane = crate::Lane::<Probe>::new(tx);
    let mut launcher = crate::Outbox::new(lane.port());
    let view = crate::Outbox::new(lane.port());
    assert_eq!(launcher.send(app(Probe::Select)), crate::SendOutcome::Sent);
    assert_eq!(launcher.send(app(Probe::Select)), crate::SendOutcome::Held);
    assert!(rx.try_recv().is_ok());
    assert_eq!(view.send_lossy(viewport()), LossyOutcome::Dropped);
    assert_eq!(launcher.flush(), crate::SendOutcome::Sent);
    assert!(matches!(
        rx.try_recv(),
        Ok(LogicCommand::App {
            command: Probe::Select,
            ..
        })
    ));
    assert_eq!(view.send_lossy(viewport()), LossyOutcome::Sent);
}
