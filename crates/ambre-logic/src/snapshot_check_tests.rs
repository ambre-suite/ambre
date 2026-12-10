use super::*;
use loro::{ExportMode, LoroDoc};

/// A document writing under `peer`.
fn doc(peer: PeerID) -> LoroDoc {
    let doc = LoroDoc::new();
    doc.set_peer_id(peer).expect("peer id");
    doc
}

/// The delta `doc` wrote since `from`.
fn delta(doc: &LoroDoc, from: &VersionVector) -> Vec<u8> {
    doc.export(ExportMode::updates(from)).expect("export")
}

/// Alice types and erases one key at a time, each a delta of its own. Bob
/// receives every delta and records its seq; Alice snapshots her copy.
fn typed_history() -> (LoroDoc, LoroDoc, SeqLedger) {
    let alice = doc(1);
    let bob = doc(2);
    let mut ledger = SeqLedger::default();
    let text = alice.get_text("t");
    let mut seq = 0;
    let mut send = |edit: &dyn Fn()| {
        let from = alice.oplog_vv();
        edit();
        alice.commit();
        let bytes = delta(&alice, &from);
        bob.import(&bytes).expect("import");
        seq += 1;
        ledger.record(
            ambre_core::Seq::<ambre_core::Relay>::new(seq),
            Some(&bytes.clone().into()),
        );
    };
    for (i, ch) in "hello world".chars().enumerate() {
        send(&|| text.insert(i, &ch.to_string()).expect("insert"));
    }
    // Backspace twice, then delete forward twice.
    send(&|| text.delete(10, 1).expect("delete"));
    send(&|| text.delete(9, 1).expect("delete"));
    send(&|| text.delete(0, 1).expect("delete"));
    send(&|| text.delete(0, 1).expect("delete"));
    (alice, bob, ledger)
}

/// Peer 1 writes `first` then `second`: one change when `apart` is false,
/// two changes when the commits lie past Loro's merge interval.
fn written(first: &str, second: &str, apart: bool) -> LoroDoc {
    let doc = doc(1);
    let text = doc.get_text("t");
    text.insert(0, first).expect("insert");
    doc.set_next_commit_timestamp(0);
    doc.commit();
    text.insert(first.len(), second).expect("insert");
    doc.set_next_commit_timestamp(if apart { 10_000 } else { 0 });
    doc.commit();
    doc
}

#[test]
fn one_history_cut_two_ways_holds_the_same_operations() {
    let merged = written("abc", "def", false);
    let split = written("abc", "def", true);
    let starts = |doc: &LoroDoc| {
        doc.export_json_in_id_span(IdSpan::new(1, 0, 6))
            .iter()
            .map(|change| change.id.counter)
            .collect::<Vec<_>>()
    };
    // The premise: the same operations, cut at different counters.
    assert_eq!((starts(&merged), starts(&split)), (vec![0], vec![0, 3]));
    assert_eq!(same_operations(&merged, &split, 1, 6), Some(true));
    let forged = written("abc", "deX", true);
    assert_eq!(same_operations(&merged, &forged, 1, 6), Some(false));
}

#[test]
fn a_snapshot_matches_the_deltas_it_covers() {
    let (alice, bob, ledger) = typed_history();
    let covered = ledger.contiguous_end();
    let snapshot = alice.export(ExportMode::Snapshot).expect("snapshot");
    assert_eq!(
        check_snapshot(
            &bob,
            &ledger,
            &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(snapshot.to_vec()),
            covered,
            Purpose::Confirm
        ),
        Outcome::Match { extras: vec![] }
    );
}

#[test]
fn a_forged_operation_is_a_mismatch() {
    let (_, bob, ledger) = typed_history();
    // Mallory rewrites Alice's history under Alice's PeerID.
    let forged = doc(1);
    let text = forged.get_text("t");
    for (i, ch) in "hello wOrld".chars().enumerate() {
        text.insert(i, &ch.to_string()).expect("insert");
        forged.commit();
    }
    for (pos, _) in [(10, ()), (9, ()), (0, ()), (0, ())] {
        text.delete(pos, 1).expect("delete");
        forged.commit();
    }
    let snapshot = forged.export(ExportMode::Snapshot).expect("snapshot");
    let covered = ledger.contiguous_end();
    assert_eq!(
        check_snapshot(
            &bob,
            &ledger,
            &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(snapshot.to_vec()),
            covered,
            Purpose::Confirm
        ),
        Outcome::Mismatch
    );
}

#[test]
fn a_snapshot_omitting_a_covered_delta_is_a_mismatch() {
    let (alice, bob, mut ledger) = typed_history();
    let early = alice.export(ExportMode::Snapshot).expect("snapshot");
    // Bob writes a delta the relay numbers next.
    let from = bob.oplog_vv();
    bob.get_text("t").insert(0, "B").expect("insert");
    bob.commit();
    let seq = ledger.contiguous_end().next();
    ledger.record(seq, Some(&delta(&bob, &from).into()));
    assert_eq!(
        check_snapshot(
            &bob,
            &ledger,
            &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(early.to_vec()),
            seq,
            Purpose::Confirm
        ),
        Outcome::Mismatch
    );
}

#[test]
fn a_gap_in_the_covered_deltas_leaves_the_snapshot_unchecked() {
    let (alice, bob, ledger) = typed_history();
    let snapshot = alice.export(ExportMode::Snapshot).expect("snapshot");
    let past = ledger.contiguous_end().next().next();
    assert_eq!(
        check_snapshot(
            &bob,
            &ledger,
            &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(snapshot.to_vec()),
            past,
            Purpose::Confirm
        ),
        Outcome::Unchecked
    );
}

#[test]
fn operations_only_the_snapshot_holds_are_named_with_their_entry() {
    let (alice, bob, ledger) = typed_history();
    let covered = ledger.contiguous_end();
    // Alice writes on, unsent, and registers her PeerID.
    alice.get_text("t").insert(0, "A").expect("insert");
    alice
        .get_map(ambre_core::crdt::FoundationRoot::Peers.as_str())
        .insert(
            ambre_core::PeerKey::of(ambre_core::PeerId::new(1)).as_str(),
            vec![7_u8; 4],
        )
        .expect("entry");
    alice.commit();
    let snapshot = alice.export(ExportMode::Snapshot).expect("snapshot");
    assert_eq!(
        check_snapshot(
            &bob,
            &ledger,
            &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(snapshot.to_vec()),
            covered,
            Purpose::Confirm
        ),
        Outcome::Match {
            extras: vec![(
                ambre_core::PeerId::new(1),
                ambre_core::Payload::<ambre_core::PeerEntryBytes>::new(vec![7_u8; 4])
            )]
        }
    );
}

#[test]
fn the_check_leaves_the_document_unchanged() {
    let (alice, bob, ledger) = typed_history();
    alice.get_text("t").insert(0, "A").expect("insert");
    alice.commit();
    let before = (bob.oplog_vv(), bob.get_deep_value());
    let snapshot = alice.export(ExportMode::Snapshot).expect("snapshot");
    let _ = check_snapshot(
        &bob,
        &ledger,
        &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(snapshot.to_vec()),
        ambre_core::Seq::<ambre_core::Relay>::new(1),
        Purpose::Confirm,
    );
    assert_eq!(before, (bob.oplog_vv(), bob.get_deep_value()));
}

#[test]
fn a_match_folds_the_covered_deltas_into_the_base() {
    let (_, bob, mut ledger) = typed_history();
    let end = ledger.contiguous_end();
    ledger.fold_through(end.before());
    assert_eq!(ledger.floor(), end.before());
    assert_eq!(ledger.ends_through(end).count(), 1);
    assert!(ledger.base().get(&1).is_some());
    let _ = bob;
}
