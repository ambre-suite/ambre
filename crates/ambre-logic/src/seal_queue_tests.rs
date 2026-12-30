use super::*;
use ambre_bus::DocType;
use ambre_core::{DeltaBytes, Payload, SealedRowBytes, SnapshotBytes};

fn sealed(bytes: &[u8]) -> Payload<SealedRowBytes> {
    Payload::new(bytes.to_vec())
}

/// Each seal takes its own ticket, so no answer lands on another write.
/// A new queue hands out three tickets in order, none the zero one.
#[test]
fn each_seal_takes_its_own_ticket() {
    let mut queue = SealQueue::default();
    let tickets = [queue.ticket(), queue.ticket(), queue.ticket()];
    assert!(Seq::ZERO < tickets[0]);
    assert!(tickets.windows(2).all(|pair| pair[0] < pair[1]));
}

/// A write behind a seal waits for it, whatever it is. The store receives
/// each in the order Logic made them, sealed bytes in place of plaintext.
#[test]
fn writes_reach_the_store_in_order_with_their_sealed_bytes() {
    let doc = Id::<Document>::mint();
    let mut queue = SealQueue::default();
    let (first, plain) = queue
        .push(
            doc,
            PersistWrite::Snapshot(Payload::<SnapshotBytes>::new(b"whole".to_vec())),
        )
        .expect("a snapshot is sealed");
    assert_eq!(plain.into_plaintext(), b"whole");
    let (second, _) = queue
        .push(
            doc,
            PersistWrite::Delta(Payload::<DeltaBytes>::new(b"edit".to_vec())),
        )
        .expect("a delta is sealed");
    assert!(
        queue
            .push(
                doc,
                PersistWrite::ReadBack {
                    doc_type: DocType::Prose
                }
            )
            .is_none()
    );
    assert!(queue.ready().is_empty(), "nothing goes before its seal");

    // The second seal answers first: still nothing may go.
    queue.sealed(second, Some(sealed(b"sealed edit")));
    assert!(queue.ready().is_empty());
    queue.sealed(first, Some(sealed(b"sealed whole")));
    assert_eq!(
        queue.ready(),
        [
            (doc, SealedWrite::Snapshot(sealed(b"sealed whole"))),
            (doc, SealedWrite::Delta(sealed(b"sealed edit"))),
            (
                doc,
                SealedWrite::ReadBack {
                    doc_type: DocType::Prose
                }
            ),
        ]
    );
}

/// A seal answers with the row of the write that asked for it. A delta
/// sealed comes back a delta, never a snapshot, whichever seal answers
/// first.
#[test]
fn a_sealed_row_keeps_the_kind_of_its_write() {
    let doc = Id::<Document>::mint();
    let mut queue = SealQueue::default();
    let (delta, _) = queue
        .push(
            doc,
            PersistWrite::Delta(Payload::<DeltaBytes>::new(b"edit".to_vec())),
        )
        .expect("a delta is sealed");
    let (snapshot, _) = queue
        .push(
            doc,
            PersistWrite::Snapshot(Payload::<SnapshotBytes>::new(b"whole".to_vec())),
        )
        .expect("a snapshot is sealed");
    queue.sealed(snapshot, Some(sealed(b"s")));
    queue.sealed(delta, Some(sealed(b"d")));
    assert_eq!(
        queue.ready(),
        [
            (doc, SealedWrite::Delta(sealed(b"d"))),
            (doc, SealedWrite::Snapshot(sealed(b"s"))),
        ]
    );
}

/// A write with no content goes at once when nothing waits ahead of it.
#[test]
fn a_write_with_no_content_goes_at_once() {
    let doc = Id::<Document>::mint();
    let mut queue = SealQueue::default();
    assert!(queue.push(doc, PersistWrite::Shown).is_none());
    assert_eq!(queue.ready(), [(doc, SealedWrite::Shown)]);
}

/// A seal that did not happen drops its write and nothing else: the store
/// never receives the plaintext, and the writes behind it go.
#[test]
fn a_seal_that_did_not_happen_drops_only_its_write() {
    let doc = Id::<Document>::mint();
    let mut queue = SealQueue::default();
    let (ticket, _) = queue
        .push(
            doc,
            PersistWrite::Delta(Payload::<DeltaBytes>::new(b"edit".to_vec())),
        )
        .expect("a delta is sealed");
    queue.push(doc, PersistWrite::Hidden);
    queue.sealed(ticket, None);
    assert_eq!(queue.ready(), [(doc, SealedWrite::Hidden)]);
}

/// `RESID-055`: a session row goes alone. The copy that holds what the session
/// wrote, sealed or not, and the answer behind it wait until the store kept
/// the row. The next session row holds the queue again.
#[test]
fn nothing_passes_a_session_row_on_its_way_to_the_store() {
    let doc = Id::<Document>::mint();
    let mut queue = SealQueue::default();
    let session = |peer: u64| PersistWrite::Session {
        peer: ambre_core::PeerId::new(peer),
        nonce: ambre_core::FixedBytes::from_array([7; 16]),
    };
    assert!(queue.push(doc, session(1)).is_none());
    let (copy, _) = queue
        .push(
            doc,
            PersistWrite::Snapshot(Payload::<SnapshotBytes>::new(b"whole".to_vec())),
        )
        .expect("a snapshot is sealed");
    assert!(queue.push(doc, PersistWrite::Ack).is_none());
    assert!(queue.push(doc, session(2)).is_none());
    assert!(queue.push(doc, PersistWrite::Sent).is_none());

    assert!(matches!(
        queue.ready().as_slice(),
        [(_, SealedWrite::Session { .. })]
    ));
    queue.sealed(copy, Some(sealed(b"sealed whole")));
    assert!(queue.ready().is_empty(), "the copy passed the session row");
    queue.session_kept();
    assert!(matches!(
        queue.ready().as_slice(),
        [
            (_, SealedWrite::Snapshot(_)),
            (_, SealedWrite::Ack),
            (_, SealedWrite::Session { .. })
        ]
    ));
    assert!(queue.ready().is_empty());
    queue.session_kept();
    assert_eq!(queue.ready(), [(doc, SealedWrite::Sent)]);
}

/// Holds `RESID-056`: a proved inviter passes a row that waits for its seal,
/// and a session row on its way. An erase of its document goes first, or it
/// would take the pin. An erase of another document holds nothing back.
#[test]
fn a_proved_inviter_waits_for_no_other_row() {
    let (doc, other) = (Id::<Document>::mint(), Id::<Document>::mint());
    let pin = ambre_core::FixedBytes::from_array([7; 32]);
    let snapshot = || PersistWrite::Snapshot(Payload::<SnapshotBytes>::new(b"whole".to_vec()));
    let mut queue = SealQueue::default();
    let _ = queue.push(doc, snapshot()).expect("a snapshot is sealed");
    assert!(queue.push(other, PersistWrite::Erase).is_none());
    assert!(queue.push(doc, PersistWrite::KeepInviter(pin)).is_none());
    assert_eq!(queue.ready(), [(doc, SealedWrite::KeepInviter(pin))]);
    assert!(queue.ready().is_empty(), "it goes once");

    let mut queue = SealQueue::default();
    let (ticket, _) = queue.push(doc, snapshot()).expect("a snapshot is sealed");
    assert!(queue.push(doc, PersistWrite::Erase).is_none());
    assert!(queue.push(doc, PersistWrite::KeepInviter(pin)).is_none());
    assert!(queue.ready().is_empty(), "the erase goes first");
    queue.sealed(ticket, None);
    assert_eq!(
        queue.ready(),
        [
            (doc, SealedWrite::Erase),
            (doc, SealedWrite::KeepInviter(pin))
        ]
    );
}
