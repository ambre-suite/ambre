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
            &Waiting::default(),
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
            &Waiting::default(),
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
            &Waiting::default(),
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
            &Waiting::default(),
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
            &Waiting::default(),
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
        &Waiting::default(),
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

/// The registry entry of the session that writes `doc`, as a check names it.
fn enter(doc: &LoroDoc, peer: PeerID) {
    doc.get_map(ambre_core::crdt::FoundationRoot::Peers.as_str())
        .insert(
            ambre_core::PeerKey::of(ambre_core::PeerId::new(peer)).as_str(),
            LoroValue::Binary(peer.to_le_bytes().to_vec().into()),
        )
        .expect("entry");
}

/// What `doc` writes in `edit`, as one delta.
fn sent(doc: &LoroDoc, edit: impl FnOnce(&LoroDoc)) -> Vec<u8> {
    let from = doc.oplog_vv();
    edit(doc);
    doc.commit();
    delta(doc, &from)
}

/// Carol opens after the relay dropped Alice's deltas under the snapshot Alice
/// confirmed alone (`SRV-130`). `kept` holds the deltas of the others, each
/// with its number. Returns the PeerIDs the check names as extras.
fn cold(kept: &[(u64, Vec<u8>)], covered: u64, theirs: &LoroDoc) -> Result<Vec<PeerID>, Outcome> {
    let carol = doc(9);
    let mut ledger = SeqLedger::default();
    let mut waiting = Waiting::default();
    for (seq, bytes) in kept {
        let seq = ambre_core::Seq::<ambre_core::Relay>::new(*seq);
        let payload = ambre_core::Payload::from(bytes.clone());
        carol.import(bytes).expect("import");
        ledger.record(seq, Some(&payload));
        waiting.note(seq, &payload, &carol);
    }
    waiting.settle(&carol);
    let snapshot = theirs.export(ExportMode::Snapshot).expect("snapshot");
    match check_snapshot(
        &carol,
        &ledger,
        &waiting,
        &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(snapshot),
        ambre_core::Seq::<ambre_core::Relay>::new(covered),
        Purpose::Open,
    ) {
        Outcome::Match { extras } => Ok(extras.iter().map(|(peer, _)| peer.get()).collect()),
        refused => Err(refused),
    }
}

/// Alice writes, Bob writes on top of her words twice, and Alice writes
/// between the two. Returns her copy, and the two deltas the relay keeps.
fn exchange() -> (LoroDoc, Vec<(u64, Vec<u8>)>) {
    let (alice, bob) = (doc(1), doc(2));
    let first = sent(&alice, |doc| {
        enter(doc, 1);
        doc.get_text("t").insert(0, "Alice").expect("insert");
    });
    bob.import(&first).expect("import");
    let second = sent(&bob, |doc| {
        enter(doc, 2);
        doc.get_text("t").insert(5, " and Bob").expect("insert");
    });
    alice.import(&second).expect("import");
    let third = sent(&alice, |doc| {
        doc.get_text("t").insert(0, "Dear ").expect("insert");
    });
    bob.import(&third).expect("import");
    let fourth = sent(&bob, |doc| {
        doc.get_text("t").insert(0, "Oh ").expect("insert");
    });
    alice.import(&fourth).expect("import");
    (alice, vec![(2, second), (4, fourth)])
}

/// `AUTHOR-049`: the snapshot holds Bob's operations as his kept deltas carry
/// them, so only Alice's are named as the ones no delta carried.
#[test]
fn a_kept_delta_that_waits_on_a_trimmed_one_is_no_extra() {
    let (alice, kept) = exchange();
    assert_eq!(cold(&kept, 4, &alice), Ok(vec![1]), "Alice alone");
}

/// `AUTHOR-049`: a delta of two changes, the second on top of words Alice
/// sent after the first, lands whole too.
#[test]
fn a_waiting_delta_of_two_changes_is_no_extra() {
    let (alice, bob) = (doc(1), doc(2));
    let first = sent(&alice, |doc| {
        enter(doc, 1);
        doc.get_text("t").insert(0, "Alice").expect("insert");
    });
    let second = sent(&alice, |doc| {
        doc.get_text("t").insert(0, "Dear ").expect("insert");
    });
    bob.import(&first).expect("import");
    let from = bob.oplog_vv();
    enter(&bob, 2);
    bob.get_text("t").insert(5, " and Bob").expect("insert");
    bob.commit();
    bob.import(&second).expect("import");
    bob.get_text("t").insert(0, "Oh ").expect("insert");
    bob.commit();
    let spans = [IdSpan::new(
        2,
        from.get(&2).copied().unwrap_or(0),
        bob.oplog_vv()[&2],
    )];
    let third = bob
        .export(ExportMode::updates_in_range(spans.to_vec()))
        .expect("export");
    alice.import(&third).expect("import");
    assert_eq!(cold(&[(3, third)], 3, &alice), Ok(vec![1]));
}

/// `AUTHOR-049`: Alice rewrites what Bob said in the snapshot she confirms
/// alone. His kept delta waits on hers, and still contradicts her.
#[test]
fn words_put_in_the_mouth_of_a_waiting_author_are_a_mismatch() {
    let (honest, kept) = exchange();
    let forged = doc(1);
    enter(&forged, 1);
    forged.get_text("t").insert(0, "Alice").expect("insert");
    forged.commit();
    forged.set_peer_id(2).expect("peer");
    enter(&forged, 2);
    forged.get_text("t").insert(5, " not Bob").expect("insert");
    forged.commit();
    assert_eq!(forged.oplog_vv()[&2], 9, "as many operations as he sent");
    assert_eq!(cold(&kept[..1], 2, &forged), Err(Outcome::Mismatch));
    assert!(cold(&kept, 4, &honest).is_ok());
}

/// `AUTHOR-049`: Alice adds words under the PeerID of Bob past what his kept
/// deltas carry. The check names Bob, whose entry never resolves to Alice.
#[test]
fn words_added_after_a_waiting_delta_name_its_author() {
    let (alice, kept) = exchange();
    let snapshot = doc(2);
    snapshot
        .import(&alice.export(ExportMode::all_updates()).expect("export"))
        .expect("import");
    snapshot
        .get_text("t")
        .insert(0, "I resign. ")
        .expect("insert");
    snapshot.commit();
    assert_eq!(cold(&kept, 4, &snapshot), Ok(vec![1, 2]));
}
