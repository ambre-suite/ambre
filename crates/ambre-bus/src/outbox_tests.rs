use super::*;
use ambre_core::id::Id;

/// One control command, distinguishable by the document it names.
fn cmd(n: u8) -> LogicCommand {
    LogicCommand::CloseDocument {
        document_id: Id::from_bytes([n; 16]),
    }
}

/// The document a `CloseDocument` names, so a test reads the order back.
fn document_byte(cmd: &LogicCommand) -> u8 {
    match cmd {
        LogicCommand::CloseDocument { document_id } => document_id.as_bytes()[0],
        _ => 0,
    }
}

#[test]
fn an_open_channel_takes_the_command_and_the_outbox_stays_idle() {
    let (tx, rx) =
        crate::conduit::local(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<2>());
    let mut outbox = Outbox::new(Port::direct(tx));
    assert_eq!(outbox.send(cmd(1)), SendOutcome::Sent);
    assert!(!outbox.is_busy());
    assert_eq!(rx.len().get(), 1);
}

#[test]
fn a_full_channel_holds_the_command_instead_of_dropping_it() {
    let (tx, rx) =
        crate::conduit::local(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<1>());
    let mut outbox = Outbox::new(Port::direct(tx));
    assert_eq!(outbox.send(cmd(1)), SendOutcome::Sent);
    assert_eq!(outbox.send(cmd(2)), SendOutcome::Held);
    assert!(outbox.is_busy());
    // The queue took one and the outbox holds the other, so it kept both.
    assert_eq!(rx.len().get(), 1);
    assert_eq!(outbox.held(), Count::new(1));
}

#[test]
fn a_flush_after_the_reader_drains_sends_the_held_command() {
    let (tx, rx) =
        crate::conduit::local(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<1>());
    let mut outbox = Outbox::new(Port::direct(tx));
    outbox.send(cmd(1));
    outbox.send(cmd(2));
    assert!(rx.try_recv().is_ok());
    assert_eq!(outbox.flush(), SendOutcome::Sent);
    assert!(!outbox.is_busy());
    assert_eq!(document_byte(&rx.try_recv().unwrap()), 2);
}

#[test]
fn a_held_queue_keeps_the_order_the_user_typed() {
    let (tx, rx) =
        crate::conduit::local(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<1>());
    let mut outbox =
        Outbox::new(Lane::<std::convert::Infallible>::with_capacity(tx, Count::new(4)).port());
    outbox.send(cmd(1));
    outbox.send(cmd(2));
    outbox.send(cmd(3));
    // The reader takes one slot at a time, so the flush is partial first.
    assert!(rx.try_recv().is_ok());
    assert_eq!(outbox.flush(), SendOutcome::Held);
    assert_eq!(document_byte(&rx.try_recv().unwrap()), 2);
    assert_eq!(outbox.flush(), SendOutcome::Sent);
    assert_eq!(document_byte(&rx.try_recv().unwrap()), 3);
}

#[test]
fn a_send_while_busy_never_overtakes_a_held_command() {
    let (tx, rx) =
        crate::conduit::local(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<2>());
    let mut outbox =
        Outbox::new(Lane::<std::convert::Infallible>::with_capacity(tx, Count::new(4)).port());
    outbox.send(cmd(1));
    outbox.send(cmd(2));
    // The queue is full, so the outbox holds this one.
    assert_eq!(outbox.send(cmd(3)), SendOutcome::Held);
    // The reader frees a slot, and the next send must still queue behind 3.
    assert!(rx.try_recv().is_ok());
    assert_eq!(outbox.send(cmd(4)), SendOutcome::Held);
    assert!(rx.try_recv().is_ok());
    assert_eq!(outbox.flush(), SendOutcome::Sent);
    assert_eq!(document_byte(&rx.try_recv().unwrap()), 3);
    assert_eq!(document_byte(&rx.try_recv().unwrap()), 4);
}

#[test]
fn the_hold_bound_refuses_rather_than_grows() {
    let (tx, _rx) =
        crate::conduit::local(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<1>());
    let mut outbox =
        Outbox::new(Lane::<std::convert::Infallible>::with_capacity(tx, Count::new(2)).port());
    outbox.send(cmd(1));
    assert_eq!(outbox.send(cmd(2)), SendOutcome::Held);
    assert_eq!(outbox.send(cmd(3)), SendOutcome::Held);
    assert_eq!(outbox.send(cmd(4)), SendOutcome::Refused);
    assert_eq!(outbox.held(), Count::new(2));
    assert!(!SendOutcome::Refused.accepted());
}

#[test]
fn a_gone_logic_thread_is_reported_not_held() {
    let (tx, rx) =
        crate::conduit::local(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<1>());
    drop(rx);
    let mut outbox = Outbox::new(Port::direct(tx));
    assert_eq!(outbox.send(cmd(1)), SendOutcome::Disconnected);
    assert!(!outbox.is_busy());
}
/// A view and the launcher over one queue, each with its own outbox. The
/// view holds an edit, then the launcher closes the document. The close
/// joins the lane behind the edit, so the Logic thread reads the edit
/// while the document is still open (`BUS-037`).
#[test]
fn a_close_never_overtakes_an_edit_another_outbox_holds() {
    let (tx, rx) =
        crate::conduit::local(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<1>());
    let lane = Lane::<std::convert::Infallible>::new(tx);
    let mut view = Outbox::new(lane.port());
    let mut launcher = Outbox::new(lane.port());
    assert_eq!(view.send(cmd(1)), SendOutcome::Sent);
    assert_eq!(view.send(cmd(2)), SendOutcome::Held);
    // The Logic thread frees the one slot before the launcher sends.
    assert_eq!(rx.try_recv().map(|c| document_byte(&c)), Ok(1));
    assert_eq!(launcher.send(cmd(9)), SendOutcome::Held);
    assert!(launcher.is_busy());
    assert_eq!(view.flush(), SendOutcome::Held);
    assert_eq!(rx.try_recv().map(|c| document_byte(&c)), Ok(2));
    assert_eq!(launcher.flush(), SendOutcome::Sent);
    assert_eq!(rx.try_recv().map(|c| document_byte(&c)), Ok(9));
    assert!(!view.is_busy());
}

/// The other direction: what the launcher holds, an open for example,
/// leaves before an edit a view sends after it.
#[test]
fn an_edit_never_overtakes_a_command_the_launcher_holds() {
    let (tx, rx) =
        crate::conduit::local(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<1>());
    let lane = Lane::<std::convert::Infallible>::new(tx);
    let mut launcher = Outbox::new(lane.port());
    let mut view = Outbox::new(lane.port());
    assert_eq!(launcher.send(cmd(1)), SendOutcome::Sent);
    assert_eq!(launcher.send(cmd(2)), SendOutcome::Held);
    assert!(rx.try_recv().is_ok());
    assert_eq!(view.send(cmd(3)), SendOutcome::Held);
    assert_eq!(view.flush(), SendOutcome::Held);
    assert_eq!(rx.try_recv().map(|c| document_byte(&c)), Ok(2));
    assert_eq!(view.flush(), SendOutcome::Sent);
    assert_eq!(rx.try_recv().map(|c| document_byte(&c)), Ok(3));
}

/// The hold bound belongs to the lane, so two outboxes on it share it.
#[test]
fn two_outboxes_on_one_lane_share_its_hold_bound() {
    let (tx, _rx) =
        crate::conduit::local(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<1>());
    let lane = Lane::<std::convert::Infallible>::with_capacity(tx, Count::new(2));
    let mut view = Outbox::new(lane.port());
    let mut launcher = Outbox::new(lane.port());
    view.send(cmd(1));
    assert_eq!(view.send(cmd(2)), SendOutcome::Held);
    assert_eq!(launcher.send(cmd(3)), SendOutcome::Held);
    assert_eq!(launcher.send(cmd(4)), SendOutcome::Refused);
    assert_eq!(view.held(), Count::new(2));
}

/// A port over no queue reports the Logic thread gone, and holds nothing.
#[test]
fn a_closed_port_reports_the_logic_thread_gone() {
    let mut outbox = Outbox::new(Port::<std::convert::Infallible>::closed());
    assert_eq!(outbox.send(cmd(1)), SendOutcome::Disconnected);
    assert!(!outbox.is_busy());
}

/// A command that writes, or one that reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Doing {
    Write,
    Read,
}

impl Mutation for Doing {
    fn is_mutating(&self) -> bool {
        *self == Self::Write
    }

    fn traffic(&self) -> crate::Traffic {
        crate::Traffic::Lossless
    }
}

/// `BUS-050`: a write of a document the user may only read is refused before
/// the queue, and told once however many follow. A read passes, another
/// document is not touched, and a role given back opens the lane again.
#[test]
fn a_reader_writes_nothing_and_still_reads() {
    let (tx, rx) =
        crate::conduit::local(ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<8>());
    let lane = Lane::<Doing>::new(tx);
    let mut view: Outbox<Doing> = Outbox::new(lane.port());
    let [read, own] = [1, 2].map(|n| Id::<Document>::from_bytes([n; 16]));
    let doing = |document_id, command| LogicCommand::App {
        document_id,
        command,
    };
    lane.set_role(read, Role::Viewer);
    for _ in 0..3 {
        assert_eq!(view.send(doing(read, Doing::Write)), SendOutcome::ReadOnly);
    }
    assert!(lane.take_read_only_attempt());
    assert!(!lane.take_read_only_attempt(), "one burst is told once");
    assert_eq!(view.send(doing(read, Doing::Read)), SendOutcome::Sent);
    assert_eq!(view.send(doing(own, Doing::Write)), SendOutcome::Sent);
    assert_eq!(view.right_to(read), WriteRight::Refused);
    assert_eq!(view.right_to(own), WriteRight::Granted);
    assert!(!lane.take_read_only_attempt(), "a page may ask in silence");
    assert!(!view.ask_write(read));
    lane.set_role(read, Role::Editor);
    assert!(view.ask_write(read));
    assert_eq!(view.send(doing(read, Doing::Write)), SendOutcome::Sent);
    assert_eq!(rx.try_iter().count(), 3);
}
