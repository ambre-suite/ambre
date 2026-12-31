//! The authorship check on the Logic side (`ambre-spec-op-authorship.md`):
//! Sync derived the PeerID from the signer, and Logic compares it with
//! every operation a delta carries.
use ambre_core::crdt::CrdtName as _;
use ambre_core::index::Pos;
use ambre_trame::logic::gestures;
use ambre_trame::{TrameCommand, TrameEvent};

use super::*;
use ambre_bus::{Col, Row};
use loro::{ExportMode, LoroDoc, LoroValue, VersionVector};

const ALICE: ambre_core::PeerId = ambre_core::PeerId::new(0xA11CE);
const MALLORY: ambre_core::PeerId = ambre_core::PeerId::new(0xBAD);

struct Rig {
    state: LogicState,
    sync: Receiver<SyncCommand>,
    ui: Receiver<UiEvent>,
    document_id: Id<Document>,
    peer: ambre_core::PeerId,
}

/// One open workbook holding its session identity, its opening drained.
fn rig() -> Rig {
    let (to_ui, ui) = test_link();
    let (to_sync, sync) = test_link();
    let (to_persist, persist) = test_link();
    std::mem::forget(persist);
    let mut state = LogicState::new(to_ui, to_sync, to_persist);
    let document_id = Id::<Document>::mint();
    state.handle_logic_command(LogicCommand::OpenDocument {
        document_id,
        doc_type: DocType::Trame,
    });
    let peer = state.grant_identity(document_id);
    sync.try_iter().for_each(drop);
    Rig {
        state,
        sync,
        ui,
        document_id,
        peer,
    }
}

/// The delta a session writing under `peer` sends for one cell edit.
fn written_by(peer: ambre_core::PeerId, text: &str) -> ambre_core::Payload<ambre_core::DeltaBytes> {
    let mut author = TrameState::new();
    assert!(author.adopt_session(peer, crate::test_entry(peer)));
    author
        .enter_text(Pos::<Row>::new(0), Pos::<Col>::new(0), text.to_owned())
        .update
        .expect("an edit writes a delta")
}

/// One delta carrying the operations of every delta in `deltas`.
fn merged(
    deltas: &[ambre_core::Payload<ambre_core::DeltaBytes>],
) -> ambre_core::Payload<ambre_core::DeltaBytes> {
    let doc = LoroDoc::new();
    doc.import(TrameState::new().export_snapshot().as_bytes())
        .expect("the scaffolding");
    let base = doc.oplog_vv();
    for delta in deltas {
        doc.import(delta.as_bytes()).expect("a delta");
    }
    doc.export(ExportMode::updates(&base))
        .expect("an export")
        .into()
}

fn signed(
    payload: ambre_core::Payload<ambre_core::DeltaBytes>,
    peer: ambre_core::PeerId,
) -> SignedDelta {
    SignedDelta {
        seq: ambre_core::Seq::<ambre_core::Relay>::new(0),
        payload,
        nonce: FixedBytes::from_array([0; 16]),
        peer,
        user: None,
        summary: None,
    }
}

/// Every operation the document holds, read back from its snapshot.
fn held(rig: &Rig) -> VersionVector {
    let doc = LoroDoc::new();
    doc.import(
        rig.state.docs[&rig.document_id]
            .state
            .export_snapshot()
            .as_bytes(),
    )
    .expect("the document's own snapshot");
    doc.oplog_vv()
}

fn edit(rig: &mut Rig, text: &str) -> ambre_core::Payload<ambre_core::DeltaBytes> {
    rig.state.handle_logic_command(LogicCommand::App {
        document_id: rig.document_id,
        command: AppCommand::Trame(gestures::write(
            Pos::<Row>::new(1),
            Pos::<Col>::new(1),
            text,
        )),
    });
    rig.state.answer_pass();
    rig.sync
        .try_iter()
        .find_map(|cmd| match cmd {
            SyncCommand::SendUpdate { payload, .. } => Some(payload),
            _ => None,
        })
        .expect("a local edit sends a delta")
}

/// The PeerIDs whose operations a delta carries.
fn authors(delta: &ambre_core::Payload<ambre_core::DeltaBytes>) -> Vec<ambre_core::PeerId> {
    let meta = LoroDoc::decode_import_blob_meta(delta.as_bytes(), false).expect("a readable delta");
    meta.partial_end_vv
        .keys()
        .copied()
        .map(ambre_core::PeerId::new)
        .collect()
}

/// `AUTHOR-012`, `AUTHOR-014`: a delta Mallory signs over Alice's
/// operation is refused, and so is one that mixes both. Neither changes
/// the document, its registry or its export cursor.
#[test]
fn a_delta_carrying_an_operation_not_its_signers_is_refused_whole() {
    let mut rig = rig();
    let before = held(&rig);
    let forged = written_by(ALICE, "forged");
    let mixed = merged(&[written_by(MALLORY, "mine"), written_by(ALICE, "hers")]);
    rig.state.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: rig.document_id,
        delta: signed(forged, MALLORY),
    });
    rig.state.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: rig.document_id,
        delta: signed(mixed.clone(), MALLORY),
    });
    rig.state.handle_logic_event(LogicEvent::RemoteUpdateBatch {
        document_id: rig.document_id,
        deltas: vec![signed(mixed, MALLORY)],
    });
    assert_eq!(held(&rig), before, "a refused delta reached the document");
    assert!(rig.sync.try_recv().is_err(), "a refusal sent something");
    // The cursor did not move: the next edit carries this session alone.
    assert_eq!(authors(&edit(&mut rig, "after")), vec![rig.peer]);
}

/// `AUTHOR-012`: the delta its signer wrote is imported, and in a batch
/// only the refused delta is left out.
#[test]
fn a_delta_its_signer_wrote_reaches_the_document() {
    let mut rig = rig();
    rig.state.handle_logic_event(LogicEvent::RemoteUpdateBatch {
        document_id: rig.document_id,
        deltas: vec![
            signed(written_by(ALICE, "hers"), ALICE),
            signed(written_by(MALLORY, "forged"), ALICE),
        ],
    });
    let held = held(&rig);
    assert!(
        held.get(&ALICE.get()).is_some(),
        "the honest delta was dropped"
    );
    assert!(
        held.get(&MALLORY.get()).is_none(),
        "the forged delta landed"
    );
}

/// Two deltas one session writing under `peer` sends, the second after
/// the first: the second carries operations the first does not.
fn two_by(peer: ambre_core::PeerId) -> [ambre_core::Payload<ambre_core::DeltaBytes>; 2] {
    let mut author = TrameState::new();
    assert!(author.adopt_session(peer, crate::test_entry(peer)));
    ["first", "second"].map(|text| {
        author
            .enter_text(Pos::<Row>::new(0), Pos::<Col>::new(0), text.to_owned())
            .update
            .expect("an edit writes a delta")
    })
}

/// `signed`, with the nonce of a session other than the one `test_entry`
/// registers: the shape of a second preimage of its PeerID.
fn colliding(
    payload: ambre_core::Payload<ambre_core::DeltaBytes>,
    peer: ambre_core::PeerId,
) -> SignedDelta {
    SignedDelta {
        nonce: FixedBytes::from_array([9; 16]),
        ..signed(payload, peer)
    }
}

/// `AUTHOR-032`: once Alice's session registered its PeerID, a delta under
/// that PeerID with another nonce is refused. It is refused live and in a
/// replay, and the document stays as it was.
#[test]
fn a_peer_id_another_session_registered_is_refused() {
    let mut rig = rig();
    let [hers, forged] = two_by(ALICE);
    rig.state.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: rig.document_id,
        delta: signed(hers, ALICE),
    });
    let before = held(&rig);
    assert!(
        before.get(&ALICE.get()).is_some(),
        "the honest delta was dropped"
    );
    rig.state.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: rig.document_id,
        delta: colliding(forged.clone(), ALICE),
    });
    rig.state.handle_logic_event(LogicEvent::RemoteUpdateBatch {
        document_id: rig.document_id,
        deltas: vec![colliding(forged, ALICE)],
    });
    assert_eq!(held(&rig), before, "a delta under a held PeerID landed");
}

/// `AUTHOR-032`: inside one replay, the first session of a PeerID keeps it
/// before the registry holds its entry, and a free PeerID still lands.
#[test]
fn a_replay_keeps_a_peer_id_for_its_first_session() {
    let mut rig = rig();
    let other = ambre_core::PeerId::new(ALICE.get() + 7);
    let [hers, forged] = two_by(ALICE);
    let alone = {
        let doc = LoroDoc::new();
        doc.import(TrameState::new().export_snapshot().as_bytes())
            .expect("the scaffolding");
        doc.import(hers.as_bytes()).expect("a delta");
        doc.oplog_vv().get(&ALICE.get()).copied()
    };
    rig.state.handle_logic_event(LogicEvent::RemoteUpdateBatch {
        document_id: rig.document_id,
        deltas: vec![
            signed(hers, ALICE),
            colliding(forged, ALICE),
            colliding(written_by(other, "theirs"), other),
        ],
    });
    let held = held(&rig);
    assert_eq!(
        held.get(&ALICE.get()).copied(),
        alone,
        "the second session of the PeerID landed, or the first was dropped"
    );
    assert!(
        held.get(&other.get()).is_some(),
        "a free PeerID was refused"
    );
}

/// `AUTHOR-032`: an entry that another peer wrote under Alice's PeerID
/// claims nothing, so Alice's own delta still lands.
#[test]
fn an_entry_planted_by_another_peer_claims_nothing() {
    let mut rig = rig();
    let planter = LoroDoc::new();
    planter
        .import(TrameState::new().export_snapshot().as_bytes())
        .expect("the scaffolding");
    planter.set_peer_id(MALLORY.get()).expect("a PeerID");
    let base = planter.oplog_vv();
    let mut planted = crate::test_entry(ALICE);
    planted.nonce = FixedBytes::from_array([7; 16]);
    planter
        .get_map(ambre_core::crdt::FoundationRoot::Peers.as_str())
        .insert(ambre_core::PeerKey::of(ALICE).as_str(), planted.to_bytes())
        .expect("a planted entry");
    let planting: ambre_core::Payload<ambre_core::DeltaBytes> = planter
        .export(ExportMode::updates(&base))
        .expect("an export")
        .into();
    rig.state.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: rig.document_id,
        delta: signed(planting, MALLORY),
    });
    rig.state.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: rig.document_id,
        delta: signed(written_by(ALICE, "hers"), ALICE),
    });
    assert!(
        held(&rig).get(&ALICE.get()).is_some(),
        "a planted entry stalled Alice"
    );
}

/// `AUTHOR-040`: a writer who rewrites the registry key of Alice's PeerID,
/// with her own entry's bytes, lifts no claim. The next delta under that
/// PeerID from another session is refused (audit `W430`).
#[test]
fn a_registry_key_another_peer_rewrote_keeps_the_claim() {
    let mut rig = rig();
    let [hers, forged] = two_by(ALICE);
    rig.state.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: rig.document_id,
        delta: signed(hers, ALICE),
    });
    // Mallory writes the registry key of Alice's PeerID, under her own.
    let rewriter = LoroDoc::new();
    rewriter
        .import(
            &rig.state.docs[&rig.document_id]
                .state
                .crdt()
                .export(ExportMode::all_updates())
                .expect("an export"),
        )
        .expect("the document");
    rewriter.set_peer_id(MALLORY.get()).expect("a PeerID");
    // Loro takes an insert of the value a key already holds as no change.
    // An import that deletes it and writes it back in one batch is none
    // either. So the key is deleted in one delta and written in the next,
    // each under Mallory's PeerID.
    let registry = rewriter.get_map(ambre_core::crdt::FoundationRoot::Peers.as_str());
    let base = rewriter.oplog_vv();
    registry
        .delete(ambre_core::PeerKey::of(ALICE).as_str())
        .expect("a delete");
    rewriter.commit();
    let deleted: ambre_core::Payload<ambre_core::DeltaBytes> = rewriter
        .export(ExportMode::updates(&base))
        .expect("an export")
        .into();
    let base = rewriter.oplog_vv();
    registry
        .insert(
            ambre_core::PeerKey::of(ALICE).as_str(),
            crate::test_entry(ALICE).to_bytes(),
        )
        .expect("a rewritten entry");
    rewriter.commit();
    let written: ambre_core::Payload<ambre_core::DeltaBytes> = rewriter
        .export(ExportMode::updates(&base))
        .expect("an export")
        .into();
    for rewrite in [deleted, written] {
        rig.state.handle_logic_event(LogicEvent::RemoteUpdate {
            document_id: rig.document_id,
            delta: signed(rewrite, MALLORY),
        });
    }
    let peers = rig.state.docs[&rig.document_id]
        .state
        .crdt()
        .get_map(ambre_core::crdt::FoundationRoot::Peers.as_str());
    assert_eq!(
        peers.get_last_editor(ambre_core::PeerKey::of(ALICE).as_str()),
        Some(MALLORY.get()),
        "the rewrite did not land, so the test proves nothing"
    );
    let before = held(&rig);
    rig.state.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: rig.document_id,
        delta: colliding(forged, ALICE),
    });
    assert_eq!(held(&rig), before, "a rewrite of the key lifted the claim");
}

/// `AUTHOR-040`: the first delta of Alice's session claims her PeerID once
/// accepted, while the replay still queues its import. A live delta of
/// another session under that PeerID is refused meanwhile (audit `W431`).
#[test]
fn a_claim_still_queued_in_a_replay_refuses_a_live_delta() {
    let mut rig = rig();
    let other = ambre_core::PeerId::new(ALICE.get() + 9);
    // A first delta past the slice, so Alice's waits for a later pass.
    let filler = written_by(
        other,
        &"x".repeat(usize::try_from(crate::replay::REPLAY_SLICE_BYTES.get()).expect("a size") + 1),
    );
    let [hers, forged] = two_by(ALICE);
    rig.state.handle_logic_event(LogicEvent::RemoteUpdateBatch {
        document_id: rig.document_id,
        deltas: vec![signed(filler, other), signed(hers, ALICE)],
    });
    assert!(
        held(&rig).get(&ALICE.get()).is_none(),
        "Alice's delta landed in the first slice, so the test proves nothing"
    );
    rig.state.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: rig.document_id,
        delta: colliding(forged, ALICE),
    });
    while rig.state.replaying(rig.document_id) {
        rig.state.resume_replay(rig.document_id);
    }
    let alone = {
        let doc = LoroDoc::new();
        doc.import(TrameState::new().export_snapshot().as_bytes())
            .expect("the scaffolding");
        doc.import(two_by(ALICE)[0].as_bytes()).expect("a delta");
        doc.oplog_vv().get(&ALICE.get()).copied()
    };
    assert_eq!(
        held(&rig).get(&ALICE.get()).copied(),
        alone,
        "the live delta of another session landed under Alice's PeerID"
    );
}

/// `AUTHOR-007`: the verdict reads the delta and its signer alone, so two
/// peers fed the same deltas keep the same ones.
#[test]
fn two_peers_given_the_same_deltas_keep_the_same_ones() {
    let deltas = [
        signed(written_by(ALICE, "hers"), ALICE),
        signed(written_by(ALICE, "forged"), MALLORY),
        signed(
            merged(&[
                written_by(MALLORY, "a"),
                written_by(ambre_core::PeerId::new(ALICE.get() + 1), "b"),
            ]),
            MALLORY,
        ),
    ];
    let kept: Vec<VersionVector> = (0..2)
        .map(|_| {
            let mut rig = rig();
            for delta in deltas.clone() {
                rig.state.handle_logic_event(LogicEvent::RemoteUpdate {
                    document_id: rig.document_id,
                    delta,
                });
            }
            let mut held = held(&rig);
            held.remove(&rig.peer.get());
            held
        })
        .collect();
    assert_eq!(kept.first(), kept.get(1));
}

/// `ARCH-013`: two tabs of one user are two sessions under two PeerIDs.
/// They edit one cell at once, each takes the other's delta as the relay
/// hands it on, and both end on the same document.
#[test]
fn two_tabs_of_one_user_converge_as_two_users_do() {
    let user = Some(Id::<User>::mint());
    let mut tabs = [rig(), rig()];
    assert_ne!(tabs[0].peer, tabs[1].peer, "two tabs share a PeerID");
    let sent = [edit(&mut tabs[0], "left"), edit(&mut tabs[1], "right")];
    for (tab, other) in [(0, 1), (1, 0)] {
        let document_id = tabs[tab].document_id;
        let mut delta = signed(sent[other].clone(), tabs[other].peer);
        delta.user = user;
        tabs[tab]
            .state
            .handle_logic_event(LogicEvent::RemoteUpdate { document_id, delta });
    }
    let read = |rig: &Rig| {
        let doc = LoroDoc::new();
        doc.import(
            rig.state.docs[&rig.document_id]
                .state
                .export_snapshot()
                .as_bytes(),
        )
        .expect("the document's own snapshot");
        (doc.oplog_vv(), doc.get_deep_value())
    };
    let [left, right] = tabs.each_ref().map(read);
    assert_eq!(left, right, "the two tabs diverged");
    assert!(left.0.get(&tabs[0].peer.get()).is_some() && left.0.get(&tabs[1].peer.get()).is_some());
}

/// `AUTHOR-008`, `AUTHOR-009`, `AUTHOR-011`: a session that never edits
/// sends nothing. Its first delta writes its own registry entry and
/// carries its own operations alone, though the document holds Alice's.
#[test]
fn the_first_delta_carries_the_registry_entry_and_this_sessions_operations_alone() {
    let mut rig = rig();
    let hers = written_by(ALICE, "hers");
    rig.state.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: rig.document_id,
        delta: signed(hers.clone(), ALICE),
    });
    assert!(rig.sync.try_recv().is_err(), "an unedited session sent");

    let first = edit(&mut rig, "mine");
    assert_eq!(authors(&first), vec![rig.peer]);
    let reader = LoroDoc::new();
    reader
        .import(TrameState::new().export_snapshot().as_bytes())
        .expect("the scaffolding");
    reader.import(hers.as_bytes()).expect("Alice's delta");
    let registry = |doc: &LoroDoc| match doc
        .get_map(ambre_core::crdt::FoundationRoot::Peers.as_str())
        .get_deep_value()
    {
        LoroValue::Map(map) => (*map).clone(),
        _ => Default::default(),
    };
    let hers_only = registry(&reader);
    reader.import(first.as_bytes()).expect("the first delta");
    let after = registry(&reader);
    assert_eq!(
        after.get(ambre_core::PeerKey::of(rig.peer).as_str()),
        Some(&LoroValue::Binary(
            crate::test_entry(rig.peer).to_bytes().into()
        ))
    );
    assert_eq!(
        after.len(),
        hers_only.len() + 1,
        "another entry was written"
    );
    assert_eq!(
        after.get(ambre_core::PeerKey::of(ALICE).as_str()),
        hers_only.get(ambre_core::PeerKey::of(ALICE).as_str())
    );

    let second = edit(&mut rig, "again");
    assert_eq!(authors(&second), vec![rig.peer]);
}

/// A workbook snapshot holding the scaffolding and `deltas`.
fn snapshot_of(deltas: &[ambre_core::Payload<ambre_core::DeltaBytes>]) -> Vec<u8> {
    let doc = LoroDoc::new();
    doc.import(TrameState::new().export_snapshot().as_bytes())
        .expect("the scaffolding");
    for delta in deltas {
        doc.import(delta.as_bytes()).expect("a delta");
    }
    doc.export(ExportMode::Snapshot).expect("a snapshot")
}

/// Alice's delta, numbered `seq` by the relay, reaches the rig.
fn receive(rig: &mut Rig, payload: ambre_core::Payload<ambre_core::DeltaBytes>, seq: u64) {
    let mut delta = signed(payload, ALICE);
    delta.seq = ambre_core::Seq::<ambre_core::Relay>::new(seq);
    rig.state.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: rig.document_id,
        delta,
    });
}

/// The verdict Logic answers a pending snapshot covering `covered` with.
fn verdict(rig: &mut Rig, payload: Vec<u8>, covered: u64) -> SnapshotVerdict {
    rig.state.handle_logic_event(LogicEvent::PendingSnapshot {
        document_id: rig.document_id,
        snapshot_id: Id::<Snapshot>::genesis(rig.document_id),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(covered),
        payload: payload.into(),
        purpose: SnapshotPurpose::Confirm,
    });
    rig.sync
        .try_iter()
        .find_map(|cmd| match cmd {
            SyncCommand::SnapshotVerdict { verdict, .. } => Some(verdict),
            _ => None,
        })
        .expect("a pending snapshot is answered")
}

/// A delta Alice writes on a scaffolding another build wrote under `peer`.
fn on_foreign_scaffold(peer: ambre_core::PeerId) -> ambre_core::Payload<ambre_core::DeltaBytes> {
    let doc = LoroDoc::new();
    doc.set_peer_id(peer.get())
        .expect("a fresh document takes a peer id");
    let meta = doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str());
    meta.insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 99)
        .expect("an insert");
    doc.commit();
    let base = doc.oplog_vv();
    doc.set_peer_id(ALICE.get()).expect("a peer id");
    // A key no schema declares: the delta only has to carry an op.
    meta.insert("note", "x").expect("an insert");
    doc.commit();
    doc.export(ExportMode::updates(&base))
        .expect("an export")
        .into()
}

/// Whether the UI was told the document cannot be read.
fn told_unreadable(rig: &Rig) -> bool {
    rig.ui.try_iter().any(|event| {
        matches!(
            event,
            UiEvent::SyncWarning {
                code: ambre_bus::sync_warning::SyncWarningCode::DocumentUnreadable,
                ..
            }
        )
    })
}

fn ready(rig: &mut Rig) {
    rig.state.handle_logic_event(LogicEvent::DocumentReady {
        document_id: rig.document_id,
        role: Role::Owner,
    });
}

/// `AUTHOR-025`: a delta built on a scaffolding this client never wrote
/// is reported once the replay is done, and only then. A delta on this
/// build's scaffolding is not.
#[test]
fn a_delta_waiting_on_a_foreign_scaffold_reports_the_document() {
    let mut rig = rig();
    receive(&mut rig, written_by(ALICE, "ours"), 1);
    receive(
        &mut rig,
        on_foreign_scaffold(ambre_core::PeerId::new(0x5CAF)),
        2,
    );
    assert!(
        !told_unreadable(&rig),
        "reported before the replay was done"
    );
    ready(&mut rig);
    assert!(told_unreadable(&rig), "the document was not reported");
    receive(
        &mut rig,
        on_foreign_scaffold(ambre_core::PeerId::new(0x5CAF)),
        3,
    );
    assert!(!told_unreadable(&rig), "the document was reported twice");

    let mut clean = rig_with_ready();
    receive(&mut clean, written_by(ALICE, "ours"), 1);
    assert!(!told_unreadable(&clean), "a readable delta was reported");
}

/// A delta waiting on one the client does not hold yet is not reported:
/// the gap may still fill.
#[test]
fn a_delta_past_a_gap_is_not_reported() {
    let mut rig = rig_with_ready();
    receive(
        &mut rig,
        on_foreign_scaffold(ambre_core::PeerId::new(0x5CAF)),
        3,
    );
    assert!(!told_unreadable(&rig));
}

fn rig_with_ready() -> Rig {
    let mut rig = rig();
    ready(&mut rig);
    rig.ui.try_iter().for_each(drop);
    rig
}

/// `AUTHOR-016`, `AUTHOR-017`, `AUTHOR-018`: a pending snapshot holding
/// the covered delta matches, a forged one does not, and neither reaches
/// the document.
#[test]
fn a_pending_snapshot_is_answered_and_never_imported() {
    let mut rig = rig();
    let hers = written_by(ALICE, "hers");
    receive(&mut rig, hers.clone(), 1);
    let before = held(&rig);
    let forged = snapshot_of(&[written_by(ALICE, "forged")]);
    assert_eq!(verdict(&mut rig, forged, 1), SnapshotVerdict::Mismatch);
    assert_eq!(
        verdict(&mut rig, snapshot_of(&[hers]), 1),
        SnapshotVerdict::Match { extras: vec![] }
    );
    assert_eq!(held(&rig), before, "a pending snapshot was imported");
}

/// `AUTHOR-015`: a snapshot adopted at a horizon answers for the deltas
/// below it, so a later one covering less is left unchecked.
#[test]
fn an_adopted_snapshot_moves_the_horizon() {
    let mut rig = rig();
    let hers = written_by(ALICE, "hers");
    rig.state.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: rig.document_id,
        payload: (snapshot_of(std::slice::from_ref(&hers))).into(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(5),
    });
    assert_eq!(
        verdict(&mut rig, snapshot_of(&[hers]), 3),
        SnapshotVerdict::Unchecked
    );
}

/// `SRV-083`: a snapshot this client builds names the last delta it holds
/// with no gap below it, so no trim drops a delta it lacks.
#[test]
fn a_built_snapshot_names_the_last_delta_held_without_a_gap() {
    let mut rig = rig();
    receive(&mut rig, written_by(ALICE, "one"), 1);
    receive(&mut rig, written_by(ALICE, "three"), 3);
    rig.state.handle_logic_event(LogicEvent::SnapshotNeeded {
        document_id: rig.document_id,
    });
    let covered = rig.sync.try_iter().find_map(|cmd| match cmd {
        SyncCommand::SendSnapshot { covered_seq, .. } => Some(covered_seq),
        _ => None,
    });
    assert_eq!(covered, Some(ambre_core::Seq::<ambre_core::Relay>::new(1)));
}

/// `AUTHOR-052`: the second delta waits on an operation nobody sent, so the
/// document lacks what it carries. A snapshot built here covers the first
/// delta alone, and a snapshot past it is left unchecked. The document closes
/// at the first one, so a reopen asks for the second again.
#[test]
fn nothing_covers_a_pending_delta() {
    let mut rig = rig_with_ready();
    let ours = written_by(ALICE, "ours");
    receive(&mut rig, ours.clone(), 1);
    let waits = on_foreign_scaffold(ambre_core::PeerId::new(0x5CAF));
    receive(&mut rig, waits, 2);
    let first = ambre_core::Seq::<ambre_core::Relay>::new(1);
    rig.state.handle_logic_event(LogicEvent::SnapshotNeeded {
        document_id: rig.document_id,
    });
    let covered = rig.sync.try_iter().find_map(|cmd| match cmd {
        SyncCommand::SendSnapshot { covered_seq, .. } => Some(covered_seq),
        _ => None,
    });
    assert_eq!(covered, Some(first));
    assert_eq!(
        verdict(&mut rig, snapshot_of(&[ours]), 2),
        SnapshotVerdict::Unchecked
    );
    rig.state.handle_logic_command(LogicCommand::CloseDocument {
        document_id: rig.document_id,
    });
    let released = rig.sync.try_iter().find_map(|cmd| match cmd {
        SyncCommand::ReleaseDocument { applied_seq, .. } => Some(applied_seq),
        _ => None,
    });
    assert_eq!(released, Some(first));
}

/// `AUTHOR-025`, `AUTHOR-052`: the relay hides the snapshot that folds
/// Alice's first cell, and renumbers what is left, so no number is missing.
/// Her second cell waits on the first, so the user is told, and no snapshot
/// covers it.
#[test]
fn a_relay_that_hides_a_snapshot_and_renumbers_is_caught() {
    let mut author = TrameState::new();
    assert!(author.adopt_session(ALICE, crate::test_entry(ALICE)));
    let mut cell = |row: u32| {
        author
            .handle_command(gestures::write(
                Pos::<Row>::new(row),
                Pos::<Col>::new(0),
                "word",
            ))
            .update
            .expect("an edit writes a delta")
    };
    let _hidden = cell(0);
    let mut rig = rig_with_ready();
    let mut delta = signed(cell(1), ALICE);
    delta.seq = ambre_core::Seq::<ambre_core::Relay>::new(1);
    rig.state.handle_logic_event(LogicEvent::RemoteUpdateBatch {
        document_id: rig.document_id,
        deltas: vec![delta],
    });
    assert!(told_unreadable(&rig));
    rig.state.handle_logic_event(LogicEvent::SnapshotNeeded {
        document_id: rig.document_id,
    });
    let covered = rig.sync.try_iter().find_map(|cmd| match cmd {
        SyncCommand::SendSnapshot { covered_seq, .. } => Some(covered_seq),
        _ => None,
    });
    assert_eq!(covered.unwrap_or_default().get(), 0);
}

/// `AUTHOR-025`: a number is missing below a delta that waits. Once a page of
/// the relay passes that number, the operation comes no more, and the
/// document is reported. A page nothing waits in reports nothing.
#[test]
fn a_page_past_a_hole_reports_a_delta_that_still_waits() {
    let page = |rig: &mut Rig, payload, seq| {
        let mut delta = signed(payload, ALICE);
        delta.seq = ambre_core::Seq::<ambre_core::Relay>::new(seq);
        rig.state.handle_logic_event(LogicEvent::RemoteUpdateBatch {
            document_id: rig.document_id,
            deltas: vec![delta],
        });
    };
    let mut clean = rig_with_ready();
    page(&mut clean, written_by(ALICE, "ours"), 3);
    assert!(!told_unreadable(&clean), "a hole nothing depends on");
    let mut rig = rig_with_ready();
    let waits = on_foreign_scaffold(ambre_core::PeerId::new(0x5CAF));
    page(&mut rig, waits, 3);
    assert!(told_unreadable(&rig));
}

/// One open document still waiting for its session identity, with the
/// receiver of its local persistence.
fn unidentified(doc_type: DocType) -> (Rig, Receiver<(Id<Document>, PersistWrite)>) {
    let (to_ui, ui) = test_link();
    let (to_sync, sync) = test_link();
    let (to_persist, persist) = test_link();
    let mut state = LogicState::new(to_ui, to_sync, to_persist);
    let document_id = Id::<Document>::mint();
    state.handle_logic_command(LogicCommand::OpenDocument {
        document_id,
        doc_type,
    });
    sync.try_iter().for_each(drop);
    ui.try_iter().for_each(drop);
    let rig = Rig {
        state,
        sync,
        ui,
        document_id,
        peer: ambre_core::PeerId::new(0),
    };
    (rig, persist)
}

/// `AUTHOR-026`, `AUTHOR-029`: an edit made before the identity reaches
/// neither the document nor Sync, and travels under the identity once it
/// lands.
#[test]
fn an_edit_before_the_identity_is_applied_under_it() {
    let (mut rig, _persist) = unidentified(DocType::Trame);
    let before = held(&rig);
    rig.state.handle_logic_command(LogicCommand::App {
        document_id: rig.document_id,
        command: AppCommand::Trame(gestures::write(
            Pos::<Row>::new(1),
            Pos::<Col>::new(1),
            "early",
        )),
    });
    assert_eq!(held(&rig), before, "a held edit reached the document");
    assert!(rig.sync.try_recv().is_err(), "a held edit was sent");

    let peer = rig.state.grant_identity(rig.document_id);
    rig.state.answer_pass();
    let sent: Vec<ambre_core::Payload<ambre_core::DeltaBytes>> = rig
        .sync
        .try_iter()
        .filter_map(|cmd| match cmd {
            SyncCommand::SendUpdate { payload, .. } => Some(payload),
            _ => None,
        })
        .collect();
    assert_eq!(sent.len(), 1, "the held edit did not travel once");
    assert_eq!(
        sent.iter().flat_map(authors).collect::<Vec<_>>(),
        vec![peer]
    );
}

/// A page Alice emptied of every block. Restoring it grows a paragraph, a
/// write under whatever PeerID the document holds then (`PROSE-027`).
fn emptied_page() -> Vec<u8> {
    let doc = LoroDoc::new();
    doc.set_peer_id(ALICE.get()).expect("a PeerID");
    let page = DocState::new(DocType::Prose).expect("a page");
    doc.import(page.export_snapshot().as_bytes())
        .expect("the scaffolding");
    let tree = doc.get_tree("blocks");
    for root in tree.roots() {
        tree.delete(root).expect("a block deleted");
    }
    doc.commit();
    doc.export(ExportMode::Snapshot).expect("a snapshot")
}

/// `AUTHOR-027`: a cached document shows before the identity and saves
/// nothing. Once the identity lands, the document holds the cache and
/// nothing written under a PeerID but the cache's and the session's.
#[test]
fn a_cached_document_shows_before_the_identity_and_is_rebuilt_under_it() {
    let logged = written_by(ambre_core::PeerId::new(ALICE.get() + 1), "logged");
    let cases = [
        (
            DocType::Trame,
            snapshot_of(&[written_by(ALICE, "hers")]),
            vec![logged],
        ),
        (DocType::Prose, emptied_page(), Vec::new()),
    ];
    for (doc_type, cached, deltas) in cases {
        let (mut rig, persist) = unidentified(doc_type);
        let restored = {
            let doc = LoroDoc::new();
            doc.import(&cached).expect("the cached snapshot");
            for delta in &deltas {
                doc.import(delta.as_bytes()).expect("a logged delta");
            }
            doc.oplog_vv()
        };
        rig.state
            .handle_logic_command(LogicCommand::RestoreLocalSnapshot {
                document_id: rig.document_id,
                doc_type,
                snapshot: Some(cached.into()),
                deltas,
                sessions: Vec::new(),
                read: ambre_bus::CopyRead::AtBoot,
            });
        assert!(
            rig.ui
                .try_iter()
                .any(|e| matches!(e, UiEvent::Viewport { .. })),
            "{doc_type:?}: the cache was not shown before the identity"
        );
        assert!(
            !persist.try_iter().any(|(_, w)| w.is_write()),
            "{doc_type:?}: a shown restore was saved"
        );

        let peer = rig.state.grant_identity(rig.document_id);
        let held = held(&rig);
        assert!(
            held.includes_vv(&restored),
            "{doc_type:?}: the cache was lost"
        );
        let strangers: Vec<u64> = held
            .keys()
            .copied()
            .filter(|p| *p != peer.get() && restored.get(p).is_none())
            .collect();
        assert!(
            strangers.is_empty(),
            "{doc_type:?}: written under {strangers:x?}"
        );
    }
}

/// The deltas one session writing under `peer` sends, one per text.
fn session_wrote(
    peer: ambre_core::PeerId,
    texts: &[&str],
) -> Vec<ambre_core::Payload<ambre_core::DeltaBytes>> {
    let mut author = TrameState::new();
    assert!(author.adopt_session(peer, crate::test_entry(peer)));
    texts
        .iter()
        .map(|text| {
            author
                .enter_text(Pos::<Row>::new(0), Pos::<Col>::new(0), (*text).to_owned())
                .update
                .expect("an edit writes a delta")
        })
        .collect()
}

/// A document cached with both of Alice's deltas and her session, then
/// identified. The relay replays the first `relayed` of her deltas before
/// the replay ends. Returns what Logic sent and saved.
fn reopened(
    relayed: usize,
) -> (
    Vec<SyncCommand>,
    Vec<PersistWrite>,
    Vec<ambre_core::Payload<ambre_core::DeltaBytes>>,
    ambre_core::PeerId,
) {
    reopened_as(relayed, Role::Owner)
}

/// [`reopened`], the ready signal naming `role`.
fn reopened_as(
    relayed: usize,
    role: Role,
) -> (
    Vec<SyncCommand>,
    Vec<PersistWrite>,
    Vec<ambre_core::Payload<ambre_core::DeltaBytes>>,
    ambre_core::PeerId,
) {
    let hers = session_wrote(ALICE, &["one", "two"]);
    let (mut rig, persist) = unidentified(DocType::Trame);
    rig.state
        .handle_logic_command(LogicCommand::RestoreLocalSnapshot {
            document_id: rig.document_id,
            doc_type: DocType::Trame,
            snapshot: Some(snapshot_of(&hers).into()),
            deltas: Vec::new(),
            sessions: vec![(ALICE, FixedBytes::from_array([7; 16]))],
            read: ambre_bus::CopyRead::AtBoot,
        });
    let peer = rig.state.grant_identity(rig.document_id);
    for (seq, delta) in hers.iter().take(relayed).enumerate() {
        receive(&mut rig, delta.clone(), seq as u64 + 1);
    }
    assert!(
        !rig.sync
            .try_iter()
            .any(|cmd| matches!(cmd, SyncCommand::SendUnsent { .. })),
        "sent before the replay was done"
    );
    rig.state.handle_logic_event(LogicEvent::DocumentReady {
        document_id: rig.document_id,
        role,
    });
    let sent = rig.sync.try_iter().collect();
    let saved = persist.try_iter().map(|(_, write)| write).collect();
    (sent, saved, hers, peer)
}

/// `AUTHOR-028`: what an earlier session wrote past what the relay holds
/// travels once the replay is done. It is sealed with that session's
/// nonce and carries its operations alone. The current session is saved
/// with its nonce at the identity.
#[test]
fn an_earlier_sessions_unsent_edits_travel_with_its_nonce() {
    let (sent, saved, hers, peer) = reopened(1);
    let unsent: Vec<(
        ambre_core::Payload<ambre_core::DeltaBytes>,
        FixedBytes<SessionNonce>,
    )> = sent
        .into_iter()
        .filter_map(|cmd| match cmd {
            SyncCommand::SendUnsent { payload, nonce, .. } => Some((payload, nonce)),
            _ => None,
        })
        .collect();
    let [(payload, nonce)] = unsent.as_slice() else {
        panic!("expected one unsent delta, got {}", unsent.len());
    };
    assert_eq!(*nonce, FixedBytes::from_array([7; 16]));
    assert_eq!(authors(payload), vec![ALICE]);
    let meta =
        LoroDoc::decode_import_blob_meta(payload.as_bytes(), false).expect("a readable delta");
    let first =
        LoroDoc::decode_import_blob_meta(hers[0].as_bytes(), false).expect("her first delta");
    assert_eq!(
        meta.partial_start_vv.get(&ALICE.get()),
        first.partial_end_vv.get(&ALICE.get()),
        "the unsent delta does not start where the relay's copy ends"
    );
    assert!(
        saved
            .iter()
            .any(|w| matches!(w, PersistWrite::Session { peer: p, .. } if *p == peer)),
        "the session was not saved at the identity"
    );
    assert!(
        !saved
            .iter()
            .any(|w| matches!(w, PersistWrite::ForgetSession { .. })),
        "a session with unsent edits was forgotten"
    );
}

/// `AUTHOR-042`: a role with no right to write sends nothing an earlier
/// session left unsent. Every peer would refuse it, and each open would
/// send it again.
#[test]
fn a_role_that_may_not_write_sends_no_unsent_edit() {
    let (sent, _, _, _) = reopened_as(1, Role::Viewer);
    assert!(
        !sent
            .iter()
            .any(|cmd| matches!(cmd, SyncCommand::SendUnsent { .. })),
        "a viewer sent an earlier session's edits"
    );
}

/// `RESID-046`, `RESID-047`, `RESID-048`: a document in the trash takes no edit and sends none of what
/// waits, while the store keeps it. A restore reads that copy back, and the
/// edit the relay never took travels under the session that wrote it.
#[test]
fn an_edit_the_trash_caught_travels_after_the_restore() {
    use ambre_bus::TrashState;
    let (mut rig, persist) = unidentified(DocType::Trame);
    let document_id = rig.document_id;
    let identify = |rig: &mut Rig, peer, nonce: u8| {
        rig.state.handle_logic_event(LogicEvent::SessionIdentity {
            document_id,
            peer,
            entry: crate::test_entry(peer),
            nonce: FixedBytes::from_array([nonce; 16]),
        });
    };
    let write = |rig: &mut Rig, text: &str| {
        rig.state.handle_logic_command(LogicCommand::App {
            document_id,
            command: AppCommand::Trame(gestures::write(
                Pos::<Row>::new(1),
                Pos::<Col>::new(1),
                text,
            )),
        });
    };
    let told = |rig: &mut Rig, state| {
        rig.state
            .handle_logic_event(LogicEvent::DocumentTrash { document_id, state });
    };
    identify(&mut rig, ALICE, 7);
    ready(&mut rig);
    write(&mut rig, "caught");
    told(&mut rig, TrashState::InTrash);
    let caught = held(&rig);
    write(&mut rig, "refused");
    assert_eq!(held(&rig), caught, "the trash took an edit");
    rig.state.answer_pass();
    assert!(
        !rig.sync
            .try_iter()
            .any(|cmd| matches!(cmd, SyncCommand::SendUpdate { .. })),
        "an edit left for a document in the trash"
    );

    told(&mut rig, TrashState::Restored);
    let saved: Vec<PersistWrite> = persist.try_iter().map(|(_, write)| write).collect();
    assert!(
        matches!(saved.last(), Some(PersistWrite::ReadBack { .. })),
        "the restore did not read the local copy: {saved:?}"
    );
    let (mut snapshot, mut deltas) = (None, Vec::new());
    for write in saved {
        match write {
            PersistWrite::Snapshot(bytes) => {
                snapshot = Some(bytes);
                deltas.clear();
            }
            PersistWrite::Delta(delta) => deltas.push(delta),
            _ => {}
        }
    }
    rig.state
        .handle_logic_command(LogicCommand::RestoreLocalSnapshot {
            document_id,
            doc_type: DocType::Trame,
            snapshot,
            deltas,
            sessions: vec![(ALICE, FixedBytes::from_array([7; 16]))],
            read: ambre_bus::CopyRead::ToReopen,
        });
    identify(&mut rig, ambre_core::PeerId::new(0xA2), 8);
    ready(&mut rig);
    let unsent: Vec<_> = rig
        .sync
        .try_iter()
        .filter_map(|cmd| match cmd {
            SyncCommand::SendUnsent { payload, nonce, .. } => Some((authors(&payload), nonce)),
            _ => None,
        })
        .collect();
    assert_eq!(unsent, [(vec![ALICE], FixedBytes::from_array([7; 16]))]);
    let states: Vec<TrashState> = rig
        .ui
        .try_iter()
        .filter_map(|event| match event {
            UiEvent::DocumentTrash { state, .. } => Some(state),
            _ => None,
        })
        .collect();
    assert_eq!(states, [TrashState::InTrash, TrashState::Restored]);
}

/// `RESID-050`: a member removed from an open document writes no more of it.
/// Nothing leaves, and what they wrote before stays. The removal of another
/// member changes nothing here.
#[test]
fn a_removed_member_writes_no_more_of_an_open_document() {
    let mut rig = rig();
    let document_id = rig.document_id;
    let (me, other) = (Id::<User>::mint(), Id::<User>::mint());
    rig.state.my_user_id = Some(me);
    let removed = |rig: &mut Rig, revoked_user_id| {
        rig.state.handle_logic_event(LogicEvent::MemberRevoked {
            document_id,
            revoked_user_id,
        });
    };
    let write = |rig: &mut Rig, text: &str| {
        rig.state.handle_logic_command(LogicCommand::App {
            document_id,
            command: AppCommand::Trame(gestures::write(
                Pos::<Row>::new(1),
                Pos::<Col>::new(1),
                text,
            )),
        });
    };
    let empty = held(&rig);
    removed(&mut rig, other);
    write(&mut rig, "kept");
    let kept = held(&rig);
    assert_ne!(kept, empty, "the removal of another member refused an edit");

    removed(&mut rig, me);
    write(&mut rig, "lost");
    assert_eq!(held(&rig), kept, "a removed member wrote into the document");
    rig.state.answer_pass();
    assert!(
        !rig.sync
            .try_iter()
            .any(|cmd| matches!(cmd, SyncCommand::SendUpdate { .. })),
        "an edit left for a document its writer cannot reach"
    );
}

/// `SYNC-387`, `SYNC-381`: an open the trash refuses says so as a push does,
/// and an erased document says it is erased. Another failure stays a failed
/// open.
#[test]
fn an_open_the_trash_refuses_says_so() {
    use ambre_bus::{OpenFailure, TrashState};
    use ambre_core::RefusalCode;
    for (code, expected) in [
        (RefusalCode::InTrash, Some(TrashState::InTrash)),
        (RefusalCode::NotFound, Some(TrashState::Erased)),
        (RefusalCode::Forbidden, None),
    ] {
        let (mut rig, _persist) = unidentified(DocType::Trame);
        rig.state
            .handle_logic_event(LogicEvent::DocumentOpenFailed {
                document_id: rig.document_id,
                cause: OpenFailure::Refused { code: Some(code) },
            });
        let said = rig.ui.try_iter().find_map(|event| match event {
            UiEvent::DocumentTrash { state, .. } => Some(Some(state)),
            UiEvent::DocumentOpenFailed { .. } => Some(None),
            _ => None,
        });
        assert_eq!(said, Some(expected), "{code:?}");
    }
}

/// `SYNC-377`: a role a walk names during the session reaches the gate. An
/// editor demoted to viewer sends no further edit, and promoted again sends
/// the next one.
#[test]
fn a_role_changed_during_the_session_gates_the_next_command() {
    let mut rig = rig();
    ready(&mut rig);
    let _ = edit(&mut rig, "as an owner");
    let role = |rig: &mut Rig, role| {
        rig.state.handle_logic_event(LogicEvent::DocumentRole {
            document_id: rig.document_id,
            role,
        });
    };
    role(&mut rig, Role::Viewer);
    rig.state.handle_logic_command(LogicCommand::App {
        document_id: rig.document_id,
        command: AppCommand::Trame(gestures::write(
            Pos::<Row>::new(1),
            Pos::<Col>::new(1),
            "as a viewer",
        )),
    });
    rig.state.answer_pass();
    assert!(
        !rig.sync
            .try_iter()
            .any(|cmd| matches!(cmd, SyncCommand::SendUpdate { .. })),
        "a viewer's edit was sent"
    );
    role(&mut rig, Role::Editor);
    let _ = edit(&mut rig, "as an editor");
}

/// `BUS-053`: the relay refused an edit, so Sync sends nothing more until
/// the document reopens. The right to write given back reopens
/// it from the local copy. The page hears of the right once the document is
/// ready, and the refused edit travels then.
#[test]
fn a_right_given_back_after_a_refusal_reopens_the_document_first() {
    let (mut rig, persist) = unidentified(DocType::Trame);
    let document_id = rig.document_id;
    let identify = |rig: &mut Rig, peer, nonce: u8| {
        rig.state.handle_logic_event(LogicEvent::SessionIdentity {
            document_id,
            peer,
            entry: crate::test_entry(peer),
            nonce: FixedBytes::from_array([nonce; 16]),
        });
    };
    let role = |rig: &mut Rig, role| {
        rig.state
            .handle_logic_event(LogicEvent::DocumentRole { document_id, role });
    };
    identify(&mut rig, ALICE, 7);
    ready(&mut rig);
    rig.state.handle_logic_command(LogicCommand::App {
        document_id,
        command: AppCommand::Trame(gestures::write(
            Pos::<Row>::new(1),
            Pos::<Col>::new(1),
            "refused",
        )),
    });
    rig.state.answer_pass();
    rig.state.handle_logic_event(LogicEvent::Sending {
        document_id,
        sending: ambre_bus::Sending::Stopped,
    });
    role(&mut rig, Role::Viewer);
    rig.sync.try_iter().for_each(drop);
    rig.ui.try_iter().for_each(drop);

    role(&mut rig, Role::Editor);
    assert!(
        !rig.ui
            .try_iter()
            .any(|event| matches!(event, UiEvent::DocumentRole { .. })),
        "the page offers to write a document that sends nothing"
    );
    assert!(
        rig.sync
            .try_iter()
            .any(|cmd| matches!(cmd, SyncCommand::CloseDocument { .. })),
        "the document did not reopen"
    );
    let (mut snapshot, mut deltas) = (None, Vec::new());
    for (_, write) in persist.try_iter() {
        match write {
            PersistWrite::Snapshot(bytes) => {
                snapshot = Some(bytes);
                deltas.clear();
            }
            PersistWrite::Delta(delta) => deltas.push(delta),
            _ => {}
        }
    }
    rig.state
        .handle_logic_command(LogicCommand::RestoreLocalSnapshot {
            document_id,
            doc_type: DocType::Trame,
            snapshot,
            deltas,
            sessions: vec![(ALICE, FixedBytes::from_array([7; 16]))],
            read: ambre_bus::CopyRead::ToReopen,
        });
    identify(&mut rig, ambre_core::PeerId::new(0xA2), 8);
    ready(&mut rig);
    assert!(
        rig.sync.try_iter().any(|cmd| matches!(
            cmd,
            SyncCommand::SendUnsent { payload, .. } if authors(&payload) == [ALICE]
        )),
        "the refused edit is lost"
    );
    let told: Vec<_> = rig
        .ui
        .try_iter()
        .filter_map(|event| match event {
            UiEvent::DocumentRole { role, .. } => Some(("role", role)),
            UiEvent::DocumentReady { role, .. } => Some(("ready", role)),
            _ => None,
        })
        .collect();
    assert!(
        matches!(
            told.as_slice(),
            [("role", Role::Owner | Role::Editor), ("ready", _)]
        ),
        "the page heard {told:?}"
    );
    let _ = edit(&mut rig, "as an editor again");
}

/// `BUS-070`, `BUS-071`: once the relay refuses an edit, the document takes no
/// more of them. The page hears why before the role that falls with it. A
/// page opened again from the store of the device sends what waited, once. To a
/// user who became a reader, it sends nothing and keeps the text.
#[test]
fn a_document_whose_edits_stopped_takes_no_more_and_a_reload_sends_them() {
    use ambre_bus::Sending;
    for (now, sends) in [(Role::Editor, 1), (Role::Viewer, 0)] {
        let (mut rig, persist) = unidentified(DocType::Trame);
        let document_id = rig.document_id;
        let identify = |state: &mut LogicState, peer, nonce: u8| {
            state.handle_logic_event(LogicEvent::SessionIdentity {
                document_id,
                peer,
                entry: crate::test_entry(peer),
                nonce: FixedBytes::from_array([nonce; 16]),
            });
        };
        let write = |state: &mut LogicState, row, text: &str| {
            state.handle_logic_command(LogicCommand::App {
                document_id,
                command: AppCommand::Trame(gestures::write(
                    Pos::<Row>::new(row),
                    Pos::<Col>::new(1),
                    text,
                )),
            });
            state.answer_pass();
        };
        let version = |state: &LogicState| state.docs[&document_id].state.crdt().oplog_vv();
        identify(&mut rig.state, ALICE, 7);
        ready(&mut rig);
        write(&mut rig.state, 1, "kept");
        let kept = version(&rig.state);
        rig.ui.try_iter().for_each(drop);
        rig.state.handle_logic_event(LogicEvent::Sending {
            document_id,
            sending: Sending::Stopped,
        });
        let told: Vec<_> = rig
            .ui
            .try_iter()
            .filter_map(|event| match event {
                UiEvent::Sending { sending, role, .. } => Some((Some(sending), role)),
                UiEvent::DocumentRole { role, .. } => Some((None, role)),
                _ => None,
            })
            .collect();
        assert!(
            matches!(
                told.as_slice(),
                [(Some(Sending::Stopped), mine), (None, Role::Viewer)]
                    if mine.can_write_document()
            ),
            "the page heard {told:?}"
        );
        rig.sync.try_iter().for_each(drop);
        write(&mut rig.state, 2, "refused");
        assert_eq!(version(&rig.state), kept, "an edit that never leaves");
        assert!(
            !rig.sync
                .try_iter()
                .any(|cmd| matches!(cmd, SyncCommand::SendUpdate { .. }))
        );

        let (mut snapshot, mut deltas) = (None, Vec::new());
        for (_, write) in persist.try_iter() {
            match write {
                PersistWrite::Snapshot(bytes) => {
                    snapshot = Some(bytes);
                    deltas.clear();
                }
                PersistWrite::Delta(delta) => deltas.push(delta),
                _ => {}
            }
        }
        let (mut page, _persist) = unidentified(DocType::Trame);
        // The same document, in the page the reload boots.
        page.state.handle_logic_command(LogicCommand::OpenDocument {
            document_id,
            doc_type: DocType::Trame,
        });
        page.state
            .handle_logic_command(LogicCommand::RestoreLocalSnapshot {
                document_id,
                doc_type: DocType::Trame,
                snapshot,
                deltas,
                sessions: vec![(ALICE, FixedBytes::from_array([7; 16]))],
                read: ambre_bus::CopyRead::AtBoot,
            });
        identify(&mut page.state, ambre_core::PeerId::new(0xA2), 8);
        page.state.handle_logic_event(LogicEvent::DocumentReady {
            document_id,
            role: now,
        });
        let sent = page
            .sync
            .try_iter()
            .filter(|cmd| {
                matches!(cmd, SyncCommand::SendUnsent { payload, .. } if authors(payload) == [ALICE])
            })
            .count();
        assert_eq!(sent, sends, "{now:?}");
        let held = version(&page.state);
        assert_eq!(held.get(&ALICE.get()), kept.get(&ALICE.get()), "{now:?}");
    }
}

/// `AUTHOR-028`: an earlier session the relay holds whole sends nothing
/// and is forgotten.
#[test]
fn an_earlier_session_the_relay_holds_whole_is_forgotten() {
    let (sent, saved, _, _) = reopened(2);
    assert!(
        !sent
            .iter()
            .any(|cmd| matches!(cmd, SyncCommand::SendUnsent { .. })),
        "a held session was sent again"
    );
    assert!(
        saved
            .iter()
            .any(|w| matches!(w, PersistWrite::ForgetSession { peer } if *peer == ALICE)),
        "a held session was not forgotten"
    );
}

/// `AUTHOR-043`, `AUTHOR-045`: an entry a snapshot folded resolves nobody until the Sync
/// worker vouches for it. Once ready, the document sends the entries no
/// signer answers for, and an answer admits them (audit `W700`).
#[test]
fn a_folded_registry_entry_resolves_once_the_sync_worker_vouches_for_it() {
    let mut rig = rig();
    rig.state.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: rig.document_id,
        payload: snapshot_of(&[written_by(MALLORY, "folded")]).into(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
    });
    let user_of = |rig: &Rig| {
        let state = &rig.state.docs[&rig.document_id].state;
        let writers = ambre_crdt::authored::ContainerWriters::default();
        ambre_crdt::authored::Binder::new(state.crdt(), None, state.signers(), &writers)
            .user_of(MALLORY)
    };
    assert_eq!(user_of(&rig), None, "an unchecked entry resolved");
    ready(&mut rig);
    let entries = rig
        .sync
        .try_iter()
        .find_map(|cmd| match cmd {
            SyncCommand::CheckPeers { entries, .. } => Some(entries),
            _ => None,
        })
        .expect("the folded entries go to the Sync worker");
    assert_eq!(entries, vec![(MALLORY, crate::test_entry(MALLORY))]);
    rig.state.handle_logic_event(LogicEvent::PeersVouched {
        document_id: rig.document_id,
        entries,
    });
    assert_eq!(user_of(&rig), Some(crate::test_entry(MALLORY).user));
    assert!(
        rig.state.docs[&rig.document_id]
            .state
            .unvouched()
            .is_empty(),
        "a vouched entry is checked again"
    );
}

/// Three deltas a peer wrote under the PeerID 7 by hand: each names a root map `""`,
/// `"a/b"` or `"a\0b"`, then a text `body`. Loro 1.13 writes such a root, Loro 1.16
/// panics while it imports one, and Loro 1.21 refuses to read the delta.
const HOSTILE_ROOTS: [&str; 3] = [
    "6c6f726f000000000000000000000000264a07d3000449000200020110010700000000000000010100000000000501000001000b020401000002040102000408016b0004626f6479001001040303000202040003030b05020401000403010178",
    "6c6f726f0000000000000000000000000c25db8f00044c000200020110010700000000000000010100000000000501000001000b02040100000204010200040b016b03612f6204626f6479001001040303000202040003030b05020401000403010178",
    "6c6f726f000000000000000000000000fdcb74cc00044c000200020110010700000000000000010100000000000501000001000b02040100000204010200040b016b0361006204626f6479001001040303000202040003030b05020401000403010178",
];

/// `AUTHOR-046`: a signed delta names an empty root, or one that holds `/` or `\0`. It
/// reaches Logic, which refuses it and ends nothing: the workbook still takes an edit and
/// sends it.
#[test]
fn a_delta_naming_a_root_loro_refuses_ends_no_thread() {
    let mut rig = rig();
    let hostile = ambre_core::PeerId::new(7);
    for hex in HOSTILE_ROOTS {
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(hex.get(at..at + 2).unwrap_or("00"), 16).unwrap_or(0))
            .collect();
        assert!(
            LoroDoc::decode_import_blob_meta(&bytes, false).is_err(),
            "Loro reads the root again: the delta reaches the import"
        );
        rig.state.handle_logic_event(LogicEvent::RemoteUpdate {
            document_id: rig.document_id,
            delta: signed(bytes.into(), hostile),
        });
    }
    assert!(
        held(&rig).get(&hostile.get()).is_none(),
        "a hostile delta reached the document"
    );
    assert_eq!(authors(&edit(&mut rig, "after")), vec![rig.peer]);
}

/// `AUTHOR-045`: the local copy lands after the document is ready. Its
/// registry entries go to the check then, since the one at the ready found
/// none of them.
#[test]
fn a_copy_restored_after_the_ready_has_its_entries_checked() {
    let mut rig = rig();
    ready(&mut rig);
    rig.sync.try_iter().for_each(drop);
    rig.state
        .handle_logic_command(LogicCommand::RestoreLocalSnapshot {
            document_id: rig.document_id,
            doc_type: DocType::Trame,
            snapshot: Some(snapshot_of(&[written_by(MALLORY, "folded")]).into()),
            deltas: Vec::new(),
            sessions: Vec::new(),
            read: ambre_bus::CopyRead::AtBoot,
        });
    let checked = rig.sync.try_iter().find_map(|cmd| match cmd {
        SyncCommand::CheckPeers { entries, .. } => Some(entries),
        _ => None,
    });
    assert_eq!(checked, Some(vec![(MALLORY, crate::test_entry(MALLORY))]));
}

/// What the view of a board does with the pictures Logic sends: it drops one
/// older than the last it took.
fn boards(rig: &Rig) -> Vec<ambre_toile::DisplayViewport> {
    rig.ui
        .try_iter()
        .filter_map(|event| match event {
            UiEvent::Viewport {
                event: AppEvent::Toile(ambre_toile::ToileEvent::ViewportData(shown)),
                ..
            } => Some(shown),
            _ => None,
        })
        .collect()
}

/// `AUTHOR-055`: a board rebuilt under the identity goes on from the
/// pictures its view took. The next pictures are newer than those, and the
/// first one shows the part of the board the view looks at.
#[test]
fn a_board_rebuilt_under_the_identity_goes_on_from_its_view() {
    let far = kurbo::Point::new(9000.0, 9000.0);
    let mut author = ambre_toile::logic::ToileState::new();
    assert!(author.adopt_session(ALICE, crate::test_entry(ALICE)));
    author.handle_command(ambre_toile::ToileCommand::CreateElement {
        kind: ambre_toile::message::ElementKind::Sticky,
        at: far,
        size: kurbo::Size::new(100.0, 80.0),
        content: ambre_toile::logic::InitContent::None,
        fill: None,
        correlate: None,
    });
    let (mut rig, _persist) = unidentified(DocType::Toile);
    rig.state
        .handle_logic_command(LogicCommand::RestoreLocalSnapshot {
            document_id: rig.document_id,
            doc_type: DocType::Toile,
            snapshot: Some(author.export_snapshot().as_bytes().to_vec().into()),
            deltas: Vec::new(),
            sessions: Vec::new(),
            read: ambre_bus::CopyRead::AtBoot,
        });
    let look = |rig: &mut Rig, center| {
        rig.state.handle_logic_command(LogicCommand::App {
            document_id: rig.document_id,
            command: AppCommand::Toile(ambre_toile::ToileCommand::SetViewport(
                ambre_toile::message::Viewport {
                    center,
                    ..Default::default()
                },
            )),
        });
    };
    for x in [0.0, 100.0, 200.0] {
        look(&mut rig, kurbo::Point::new(x, 0.0));
    }
    look(&mut rig, far);
    let last = boards(&rig).pop().expect("a picture");
    assert_eq!(last.nodes.len(), 1, "the view looks at the note");

    rig.state.grant_identity(rig.document_id);
    let rebuilt = boards(&rig);
    for shown in &rebuilt {
        assert!(shown.version >= last.version, "the view drops this one");
        assert_eq!(shown.nodes.len(), 1, "it looks at the same place");
    }
    look(&mut rig, kurbo::Point::new(9001.0, 9000.0));
    let next = boards(&rig).pop().expect("a picture");
    assert!(next.version > last.version, "the view drops the next one");
}

/// The answers of a workbook the view reads: the sheet it shows, the cells it
/// holds, and the range a change repaints.
#[derive(Default)]
struct Workbook {
    active: Option<Id<ambre_core::id::Sheet>>,
    cells: Vec<String>,
    changed: Vec<ambre_core::Seq<ambre_bus::ViewportVersion>>,
    moved: usize,
    refused: Vec<ambre_trame::message::TrameRefusal>,
    given_back: Vec<Option<String>>,
}

/// Every answer sent to the view since the last call.
fn workbook(rig: &Rig) -> Workbook {
    let mut seen = Workbook::default();
    for event in rig.ui.try_iter() {
        let UiEvent::Viewport {
            event: AppEvent::Trame(event),
            ..
        } = event
        else {
            continue;
        };
        match event {
            TrameEvent::SheetList { active, .. } => seen.active = Some(active),
            TrameEvent::ViewportData { cells, .. } => {
                let texts = cells.into_iter().map(|c| c.text);
                seen.cells = texts.filter(|t| !t.is_empty()).collect();
            }
            TrameEvent::CellsChanged { version, .. } => seen.changed.push(version),
            TrameEvent::LinesMoved { .. } => seen.moved += 1,
            TrameEvent::Error { refusal } => seen.refused.push(refusal),
            TrameEvent::EditTargetGone { text, .. } => seen.given_back.push(text),
            _ => {}
        }
    }
    seen
}

/// `AUTHOR-054`, `AUTHOR-055`: a workbook rebuilt under the identity takes
/// each held edit on the sheet and the cell the user made it on. It then
/// tells the view each line a peer moves, and names the last window the view
/// asked for.
#[test]
fn a_workbook_rebuilt_under_the_identity_goes_on_from_its_view() {
    let mut author = TrameState::new();
    assert!(author.adopt_session(ALICE, crate::test_entry(ALICE)));
    author.enter_text(Pos::<Row>::new(4), Pos::<Col>::new(0), "cached");
    let made = author.handle_command(TrameCommand::CreateSheet {
        name: ambre_trame::message::SheetName::new("Second").expect("a name"),
    });
    let sheets = made.display.into_iter().find_map(|event| match event {
        TrameEvent::SheetList { sheets, .. } => Some(sheets),
        _ => None,
    });
    let sheets = sheets.expect("the two sheets");
    let (first, second) = (sheets[0].id.clone(), sheets[1].id.clone());

    author.handle_command(TrameCommand::ActivateSheet {
        sheet_id: second.clone(),
    });
    author.enter_text(Pos::<Row>::new(1), Pos::<Col>::new(1), "before");

    let (mut rig, _persist) = unidentified(DocType::Trame);
    let say = |rig: &mut Rig, command| {
        rig.state.handle_logic_command(LogicCommand::App {
            document_id: rig.document_id,
            command: AppCommand::Trame(command),
        });
    };
    let mut asked = ambre_core::Seq::ZERO;
    let mut look = |rig: &mut Rig| {
        asked = asked.next();
        say(
            rig,
            TrameCommand::ScrollViewport {
                version: asked,
                row_start: Pos::ZERO,
                row_end: Pos::new(20),
                col_start: Pos::ZERO,
                col_end: Pos::new(10),
            },
        );
        asked
    };
    let show = |sheet: &Id<ambre_core::id::Sheet>| TrameCommand::ActivateSheet {
        sheet_id: sheet.clone(),
    };
    let write = |text: &str| TrameCommand::SetCellsBatch {
        cells: vec![(ambre_bus::CellPos::ORIGIN, text.to_owned())],
    };
    say(&mut rig, TrameCommand::Shows { layout: None });
    rig.state
        .handle_logic_command(LogicCommand::RestoreLocalSnapshot {
            document_id: rig.document_id,
            doc_type: DocType::Trame,
            snapshot: Some(author.export_snapshot().as_bytes().to_vec().into()),
            deltas: Vec::new(),
            sessions: Vec::new(),
            read: ambre_bus::CopyRead::AtBoot,
        });
    look(&mut rig);
    let last = look(&mut rig);
    say(&mut rig, write("on the first"));
    say(&mut rig, show(&second));
    say(&mut rig, write("on the second"));

    rig.state.grant_identity(rig.document_id);
    assert_eq!(workbook(&rig).active, Some(second.clone()));
    let mut peer = TrameState::new();
    peer.import_snapshot(&author.export_snapshot())
        .expect("the snapshot");
    assert!(peer.adopt_session(ALICE, crate::test_entry(ALICE)));
    peer.handle_command(show(&second));
    let written = peer.enter_text(Pos::<Row>::new(1), Pos::<Col>::new(1), "hers");
    receive(&mut rig, written.update.expect("a delta"), 1);
    assert_eq!(workbook(&rig).changed, [last], "the view reads it again");
    let moved = peer.insert_line(Pos::<Row>::ZERO);
    receive(&mut rig, moved.update.expect("a delta"), 2);
    assert_eq!(workbook(&rig).moved, 1, "the view follows its lines");

    look(&mut rig);
    let shown = workbook(&rig).cells;
    assert!(shown.contains(&"on the second".to_owned()), "{shown:?}");
    assert!(!shown.contains(&"on the first".to_owned()), "{shown:?}");
    say(&mut rig, show(&first));
    look(&mut rig);
    let shown = workbook(&rig).cells;
    assert_eq!(shown, ["on the first", "cached"]);
}

/// `AUTHOR-056`: an edit whose sheet is gone at the replay lands on no other
/// sheet. The user is told once, and the text of a cell edit goes back to the
/// editor.
#[test]
fn a_held_edit_whose_sheet_is_gone_writes_nothing_and_says_so() {
    let mut author = TrameState::new();
    assert!(author.adopt_session(ALICE, crate::test_entry(ALICE)));
    let made = author.handle_command(TrameCommand::CreateSheet {
        name: ambre_trame::message::SheetName::new("Second").expect("a name"),
    });
    let second = made.display.into_iter().find_map(|event| match event {
        TrameEvent::SheetList { sheets, .. } => sheets.last().map(|sheet| sheet.id.clone()),
        _ => None,
    });
    let second = second.expect("the second sheet");
    let whole = author.export_snapshot();
    author.handle_command(TrameCommand::DeleteSheet {
        sheet_id: second.clone(),
    });
    let without = author.export_snapshot();

    let (mut rig, _persist) = unidentified(DocType::Trame);
    let restore = |rig: &mut Rig, snapshot: &ambre_core::Payload<ambre_core::SnapshotBytes>| {
        rig.state
            .handle_logic_command(LogicCommand::RestoreLocalSnapshot {
                document_id: rig.document_id,
                doc_type: DocType::Trame,
                snapshot: Some(snapshot.clone()),
                deltas: Vec::new(),
                sessions: Vec::new(),
                read: ambre_bus::CopyRead::AtBoot,
            });
    };
    restore(&mut rig, &whole);
    let session = ambre_bus::Token::FIRST;
    let at = ambre_bus::CellPos::ORIGIN;
    let batch = |text: &str| TrameCommand::SetCellsBatch {
        cells: vec![(at, text.to_owned())],
    };
    for command in [
        TrameCommand::ActivateSheet { sheet_id: second },
        batch("lost"),
        batch("lost too"),
        TrameCommand::BeginCellEdit {
            session,
            row: at.row,
            col: at.col,
            seen: None,
        },
        TrameCommand::CommitCellEdit {
            session,
            text: "typed".to_owned(),
        },
    ] {
        rig.state.handle_logic_command(LogicCommand::App {
            document_id: rig.document_id,
            command: AppCommand::Trame(command),
        });
    }
    restore(&mut rig, &without);
    workbook(&rig);

    rig.state.grant_identity(rig.document_id);
    let told = workbook(&rig);
    assert_eq!(
        told.refused,
        [ambre_trame::message::TrameRefusal::SheetGone]
    );
    assert_eq!(told.given_back, [Some("typed".to_owned())]);
    rig.state.handle_logic_command(LogicCommand::App {
        document_id: rig.document_id,
        command: AppCommand::Trame(TrameCommand::ScrollViewport {
            version: ambre_core::Seq::ZERO.next(),
            row_start: Pos::ZERO,
            row_end: Pos::new(5),
            col_start: Pos::ZERO,
            col_end: Pos::new(5),
        }),
    });
    assert_eq!(workbook(&rig).cells, Vec::<String>::new());
}
