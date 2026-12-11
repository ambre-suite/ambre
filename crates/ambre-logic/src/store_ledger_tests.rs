use super::*;
use ambre_core::{Payload, SealedRowBytes};

fn doc(n: u8) -> Id<Document> {
    Id::from_bytes([n; 16])
}

/// A document written once, then acknowledged by the relay and closed.
/// Returns every copy that left on the way.
fn settled(ledger: &mut StoreLedger, id: Id<Document>, bytes: usize) -> Vec<Id<Document>> {
    [
        SealedWrite::Shown,
        SealedWrite::Snapshot(Payload::<SealedRowBytes>::new(vec![0; bytes])),
        SealedWrite::Hidden,
        SealedWrite::Sent,
    ]
    .iter()
    .flat_map(|write| ledger.observe(id, write).evict)
    .collect()
}

/// `CHROME-529`: a copy is a document with bytes in the store. A shown
/// document with nothing written holds none, and an erased copy leaves.
#[test]
fn a_copy_is_a_document_with_bytes_in_the_store() {
    let mut ledger = StoreLedger::default();
    ledger.observe(doc(1), &SealedWrite::Shown);
    settled(&mut ledger, doc(2), 10);
    ledger.restore(doc(3), ledger.meta(doc(2)).expect("a row"));
    let held: std::collections::HashSet<Id<Document>> = ledger.copies().collect();
    assert_eq!(held, [doc(2), doc(3)].into_iter().collect());

    ledger.observe(doc(2), &SealedWrite::Erase);
    assert_eq!(ledger.copies().collect::<Vec<_>>(), [doc(3)]);
}

/// `RESID-002`: past its budget, the store names the copies to delete
/// until the rest fits, and stops counting them.
#[test]
fn the_store_stays_within_its_budget() {
    let mut ledger = StoreLedger::new(Count::<Octets>::new(100));
    assert!(settled(&mut ledger, doc(1), 60).is_empty());
    assert_eq!(settled(&mut ledger, doc(2), 60), vec![doc(1)]);
    assert_eq!(ledger.bytes(), Count::<Octets>::new(60));
    assert!(ledger.meta(doc(1)).is_none());
}

/// `SYNC-233`: an erased copy leaves the count whole, unsent or not, and
/// the store keeps no row of it.
#[test]
fn an_erased_copy_leaves_the_count() {
    let mut ledger = StoreLedger::new(Count::<Octets>::new(100));
    ledger.observe(
        doc(1),
        &SealedWrite::Snapshot(Payload::<SealedRowBytes>::new(vec![0; 80])),
    );
    assert!(ledger.unsent(doc(1)));
    ledger.observe(doc(1), &SealedWrite::Erase);
    assert_eq!(ledger.bytes(), Count::<Octets>::new(0));
    assert!(ledger.meta(doc(1)).is_none());
    assert!(!ledger.unsent(doc(1)));
}

/// `RESID-019`: a copy shown, or holding a change the relay has not
/// acknowledged, never leaves, even past the budget.
#[test]
fn a_shown_or_unsent_copy_never_leaves() {
    let mut ledger = StoreLedger::new(Count::<Octets>::new(100));
    ledger.observe(doc(1), &SealedWrite::Shown);
    ledger.observe(
        doc(1),
        &SealedWrite::Snapshot(Payload::<SealedRowBytes>::new(vec![0; 80])),
    );
    ledger.observe(doc(1), &SealedWrite::Hidden);
    assert!(ledger.unsent(doc(1)));
    ledger.observe(doc(2), &SealedWrite::Shown);
    let observed = ledger.observe(
        doc(2),
        &SealedWrite::Delta(Payload::<SealedRowBytes>::new(vec![0; 80])),
    );
    assert!(observed.evict.is_empty(), "both stay");
    assert_eq!(
        ledger.refused(doc(2), Count::<Octets>::new(10), QuotaAttempt::First),
        Refusal::Full
    );
    let observed = ledger.observe(doc(1), &SealedWrite::Sent);
    assert_eq!(observed.evict, vec![doc(1)], "once acknowledged, it may go");
}

/// `RESID-017`: a refused write frees what the relay holds, then retries
/// once. A second refusal stops editing only for an unsent change.
#[test]
fn a_refused_write_frees_what_the_relay_holds_then_retries_once() {
    let mut ledger = StoreLedger::new(Count::<Octets>::new(1_000));
    settled(&mut ledger, doc(1), 30);
    settled(&mut ledger, doc(2), 30);
    settled(&mut ledger, doc(3), 30);
    ledger.observe(doc(4), &SealedWrite::Shown);
    ledger.observe(
        doc(4),
        &SealedWrite::Delta(Payload::<SealedRowBytes>::new(vec![0; 10])),
    );
    assert_eq!(
        ledger.refused(doc(4), Count::<Octets>::new(50), QuotaAttempt::First),
        Refusal::Retry {
            evict: vec![doc(1), doc(2)]
        },
        "the least recently viewed leave until the write fits"
    );
    assert_eq!(ledger.bytes(), Count::<Octets>::new(40));
    assert_eq!(
        ledger.refused(doc(4), Count::<Octets>::new(50), QuotaAttempt::Retried),
        Refusal::Full
    );
    assert_eq!(
        ledger.refused(doc(3), Count::<Octets>::new(50), QuotaAttempt::Retried),
        Refusal::Drop
    );
}

/// `RESID-008`: what a reload restores keeps the order of the views.
#[test]
fn a_reload_keeps_the_order_of_the_views() {
    let mut ledger = StoreLedger::new(Count::<Octets>::new(100));
    settled(&mut ledger, doc(1), 40);
    settled(&mut ledger, doc(2), 40);
    ledger.observe(doc(1), &SealedWrite::Shown);
    ledger.observe(doc(1), &SealedWrite::Hidden);
    let mut reloaded = StoreLedger::new(Count::<Octets>::new(100));
    for id in [doc(1), doc(2)] {
        let row = ledger.meta(id).map(|meta| meta.encode());
        let meta = row.and_then(|row| Meta::decode(&row));
        assert_eq!(meta, ledger.meta(id), "the row round-trips");
        if let Some(meta) = meta {
            reloaded.restore(id, meta);
        }
    }
    assert_eq!(
        settled(&mut reloaded, doc(3), 40),
        vec![doc(2)],
        "the one viewed longest ago"
    );
}

/// A write that changes nothing the row keeps is not recorded again.
#[test]
fn only_a_change_of_the_row_is_recorded() {
    let mut ledger = StoreLedger::default();
    assert_eq!(
        ledger.observe(doc(1), &SealedWrite::Shown).record,
        RowChange::Changed
    );
    assert_eq!(
        ledger
            .observe(
                doc(1),
                &SealedWrite::Delta(Payload::<SealedRowBytes>::new(vec![1]))
            )
            .record,
        RowChange::Changed
    );
    assert_eq!(
        ledger
            .observe(
                doc(1),
                &SealedWrite::ForgetSession {
                    peer: ambre_core::PeerId::new(1)
                }
            )
            .record,
        RowChange::Unchanged
    );
    assert_eq!(Meta::decode(&[0; 3]), None);
}
