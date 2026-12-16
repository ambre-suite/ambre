use super::*;
use ambre_bus::{LinkReceipt, LogicEvent, SyncCommand};
use ambre_core::FixedBytes;
use ambre_core::id::{Channel, Document, Id, Message};

/// The receipt the key of the public dev seed signs over `thread` in
/// `channel`, as a development relay does.
fn dev_receipt(channel: Id<Channel>, thread: Id<Document>) -> LinkReceipt {
    let transcript = ambre_protocol::thread_erasure::link_transcript(channel, thread);
    let relay = ed25519_dalek::SigningKey::from_bytes(&[0x4c; 32]);
    LinkReceipt {
        thread,
        signature: FixedBytes::from_array(
            ed25519_dalek::Signer::sign(&relay, transcript.as_bytes()).to_bytes(),
        ),
    }
}

/// `SYNC-372`: a check vouches for a thread under a receipt the link key
/// signed over that channel and that thread. It answers nothing under a
/// receipt of another thread, of another channel, or none.
#[test]
fn a_check_vouches_for_a_thread_only_under_a_receipt_that_counts() {
    let (sink, rx) = crate::LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let (channel_id, thread, root) = (
        Id::<Channel>::mint(),
        Id::<Document>::mint(),
        Id::<Message>::mint(),
    );
    let check = |receipts: Vec<LinkReceipt>| SyncCommand::CheckThread {
        channel_id,
        root,
        thread,
        receipts,
    };
    for receipts in [
        Vec::new(),
        vec![dev_receipt(Id::<Channel>::mint(), thread)],
        vec![LinkReceipt {
            thread,
            ..dev_receipt(channel_id, Id::<Document>::mint())
        }],
    ] {
        state.handle_command(check(receipts));
    }
    assert!(rx.try_iter().next().is_none(), "no receipt counts");
    state.handle_command(check(vec![dev_receipt(channel_id, thread)]));
    let answered: Vec<LogicEvent> = rx.try_iter().collect();
    assert!(
        matches!(answered.as_slice(), [LogicEvent::ThreadVouched { channel_id: c, root: r, thread: t }]
            if *c == channel_id && *r == root && *t == thread),
        "{answered:?}"
    );
}
