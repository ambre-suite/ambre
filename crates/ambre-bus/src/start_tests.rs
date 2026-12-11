use super::*;
use crate::conduit::{Doorbell, to_main};
use crate::event::LogicEvent;

/// `SYNC-057`: commands sent while the worker starts wait, and reach it
/// in order once it announces itself. None is posted before.
#[test]
fn no_command_is_posted_before_the_worker_announces_itself() {
    let bell = Doorbell::new();
    let (tx, rx) = to_main::<u32>(
        ambre_core::Bounded::<crate::conduit::ChannelSlots>::of::<8>(),
        &bell,
    );
    let mut gate = StartGate::new();
    let mut posted = Vec::new();

    tx.send(1).unwrap();
    tx.send(2).unwrap();
    for _ in 0..3 {
        gate.drain(&rx, |command| posted.push(command));
    }
    assert!(posted.is_empty(), "the worker is not listening yet");

    let event =
        Payload::<WorkerPost>::new(postcard::to_allocvec(&LogicEvent::SetupRequired).unwrap());
    assert_eq!(gate.read(&event), Some(&event));
    assert!(!gate.is_open(), "an event is not the announcement");
    assert!(
        !event.as_bytes().is_empty(),
        "an encoded event is never empty"
    );
    assert_eq!(
        format!("{event:?}"),
        format!("WorkerPost({} bytes)", event.as_bytes().len()),
        "no byte is printed"
    );

    assert_eq!(gate.read(&ANNOUNCEMENT), None);
    tx.send(3).unwrap();
    gate.drain(&rx, |command| posted.push(command));
    assert_eq!(posted, [1, 2, 3]);
}
