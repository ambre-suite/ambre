use ambre_bus::conduit::{self, ChannelSlots, Receiver};
use ambre_core::Bounded;
use ambre_core::id::{Document, Id};
use wasm_bindgen_test::wasm_bindgen_test;

use super::*;

/// One control command, told apart by the document it names.
fn close(n: u8) -> LogicCommand {
    LogicCommand::CloseDocument {
        document_id: Id::<Document>::from_bytes([n; 16]),
    }
}

/// The document byte of each command on `rx`, in queue order.
fn drained(rx: &Receiver<LogicCommand>) -> Vec<u8> {
    rx.try_iter()
        .map(|cmd| match cmd {
            LogicCommand::CloseDocument { document_id } => document_id.as_bytes()[0],
            _ => 0,
        })
        .collect()
}

/// Two launcher senders on one full queue: what each sent is held, not
/// dropped, and the relay's flush hands it over in call order.
#[wasm_bindgen_test]
fn two_senders_on_a_full_queue_hold_their_commands_in_call_order() {
    let (tx, rx) = conduit::local(Bounded::<ChannelSlots>::of::<1>());
    let shell = ShellOutbox::new(tx);
    let relay = shell.clone();
    assert_eq!(shell.send(close(1)), SendOutcome::Sent);
    assert_eq!(relay.send(close(2)), SendOutcome::Held);
    assert_eq!(shell.send(close(3)), SendOutcome::Held);
    assert!(relay.is_busy());
    assert_eq!(drained(&rx), [1]);
    assert_eq!(relay.flush(), SendOutcome::Held);
    assert_eq!(drained(&rx), [2]);
    assert_eq!(shell.flush(), SendOutcome::Sent);
    assert_eq!(drained(&rx), [3]);
    assert!(!shell.is_busy());
}

/// Past the hold bound the command is refused, and the refusal waits for
/// the relay to tell the user once.
#[wasm_bindgen_test]
fn a_refusal_past_the_bound_is_kept_for_the_relay_to_tell() {
    let (tx, _rx) = conduit::local(Bounded::<ChannelSlots>::of::<1>());
    let shell = ShellOutbox::with_capacity(tx, ambre_core::Count::new(1));
    shell.send(close(1));
    assert_eq!(shell.send(close(2)), SendOutcome::Held);
    assert!(!shell.take_refusal());
    assert_eq!(shell.send(close(3)), SendOutcome::Refused);
    assert!(shell.take_refusal());
    assert!(!shell.take_refusal());
}
