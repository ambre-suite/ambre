//! What a reopened document sends, and who can read it (`AUTHOR-057`).
//! Each test runs in Prose, Trame and Toile alike.

use super::*;
use crate::standing_tests::{APPS, Rig, author, edit_of};
use ambre_bus::{Col, Row, SignedDelta};
use ambre_core::index::Pos;
use ambre_core::{DeltaBytes, Payload, PeerId};

/// The nonce of the session that wrote the copy of the device.
const EARLIER: [u8; 16] = [7; 16];

/// A document an earlier session wrote and edited, with the PeerID of it.
fn left_behind(app: DocType) -> (DocState, PeerId) {
    let mut state = author(app);
    let command = edit_of(&state);
    let written = match (&mut state, command) {
        (DocState::Prose(prose), AppCommand::Prose(edit)) => prose.handle_command(edit).update,
        // Another cell than the page writes, since the same text writes nothing.
        (DocState::Trame(trame), _) => {
            let (row, col) = (Pos::<Row>::new(1), Pos::<Col>::new(1));
            trame.enter_text(row, col, "left".to_owned()).update
        }
        (DocState::Toile(toile), AppCommand::Toile(edit)) => toile.handle_command(edit).update,
        _ => None,
    };
    assert!(written.is_some(), "{app:?}: the edit wrote nothing");
    let peer = PeerId::new(state.crdt().peer_id());
    (state, peer)
}

/// The page opens `copy`, the store naming the sessions that wrote it.
fn restore(rig: &mut Rig, copy: &DocState, sessions: &[PeerId]) {
    let (document_id, doc_type) = (rig.document_id, rig.doc_type);
    rig.command(LogicCommand::RestoreLocalSnapshot {
        document_id,
        doc_type,
        snapshot: Some(copy.export_snapshot()),
        deltas: Vec::new(),
        sessions: sessions
            .iter()
            .map(|peer| (*peer, FixedBytes::from_array(EARLIER)))
            .collect(),
        read: ambre_bus::CopyRead::AtBoot,
    });
}

/// The deltas that left, each under the PeerID the Sync worker signs it for.
/// That is the session of the page, or the earlier one whose nonce it carries.
fn left(rig: &Rig, earlier: &[PeerId]) -> Vec<(PeerId, Payload<DeltaBytes>)> {
    let page = PeerId::new(rig.doc().crdt().peer_id());
    let mut earlier = earlier.iter();
    rig.sync
        .try_iter()
        .filter_map(|command| match command {
            SyncCommand::SendUpdate { payload, .. } => Some((page, payload)),
            SyncCommand::SendUnsent { payload, .. } => {
                Some((*earlier.next().expect("a session"), payload))
            }
            _ => None,
        })
        .collect()
}

/// The log the relay keeps of `deltas`, in their order.
fn log(deltas: &[(PeerId, Payload<DeltaBytes>)]) -> Vec<SignedDelta> {
    let mut kept = KeptDeltas::default();
    for (signer, payload) in deltas {
        kept.push(*signer, payload.clone());
    }
    kept.past(Seq::<Relay>::ZERO, None)
}

/// A member who holds nothing opens the document from `deltas`.
fn read_by_another(app: DocType, deltas: &[(PeerId, Payload<DeltaBytes>)]) -> Rig {
    let mut rig = Rig::open(app);
    let document_id = rig.document_id;
    rig.event(LogicEvent::RemoteUpdateBatch {
        document_id,
        deltas: log(deltas),
    });
    rig.ready();
    rig
}

/// Whether the member of `reader` holds everything `written` holds.
fn reads_it_all(reader: &Rig, written: &DocState) -> bool {
    let held = reader.doc().crdt().state_vv();
    let page = reader.doc().crdt().peer_id();
    written
        .crdt()
        .oplog_vv()
        .iter()
        .filter(|(peer, _)| **peer != page)
        .all(|(peer, end)| held.get(peer).is_some_and(|held| held >= end))
}

/// `AUTHOR-057`: a page left before the relay took anything of
/// its new document. The next one restores the copy and edits it. What each
/// session wrote leaves under its own PeerID, so another member reads it all.
#[test]
fn a_restored_document_sends_each_session_under_its_own_peer_id() {
    for app in APPS {
        for edits_first in [true, false] {
            let (copy, earlier) = left_behind(app);
            let mut rig = Rig::open(app);
            restore(&mut rig, &copy, &[earlier]);
            rig.forget();
            if edits_first {
                rig.edit();
                rig.ready();
            } else {
                rig.ready();
                rig.edit();
            }
            let sent = left(&rig, &[earlier]);
            for (signer, payload) in &sent {
                assert!(
                    authored_by(payload, *signer),
                    "{app:?}: every member refuses what {signer:?} signed"
                );
            }
            let reader = read_by_another(app, &sent);
            assert_eq!(reader.told(), (Vec::new(), Some(Role::Owner)), "{app:?}");
            assert!(reads_it_all(&reader, rig.doc()), "{app:?}: a part is lost");
        }
    }
}

/// `AUTHOR-057`: the document of several members reopens from the copy of the
/// device, and the relay has nothing new. The next edit carries nothing the
/// others wrote.
#[test]
fn an_edit_after_a_reopen_carries_no_operation_of_another_member() {
    for app in APPS {
        let (theirs, _) = left_behind(app);
        let mut rig = Rig::open(app);
        restore(&mut rig, &theirs, &[]);
        rig.ready();
        rig.forget();
        rig.edit();
        let sent = left(&rig, &[]);
        assert!(!sent.is_empty(), "{app:?}: nothing left");
        for (page, payload) in &sent {
            assert!(authored_by(payload, *page), "{app:?}");
        }
    }
}

/// `AUTHOR-057`: the relay folded its log into a snapshot, and serves that
/// alone to a member who joins. Their first edit is theirs alone.
#[test]
fn an_edit_after_a_snapshot_of_the_relay_carries_this_session_alone() {
    for app in APPS {
        let (theirs, _) = left_behind(app);
        let mut rig = Rig::open(app);
        rig.serve(theirs.export_snapshot(), 40);
        rig.ready();
        rig.forget();
        rig.edit();
        let sent = left(&rig, &[]);
        assert!(!sent.is_empty(), "{app:?}: nothing left");
        for (page, payload) in &sent {
            assert!(authored_by(payload, *page), "{app:?}");
        }
    }
}

/// `AUTHOR-057`: a log that holds a delta every member refuses, as an earlier
/// build wrote it. The device that holds the copy opens the document. It
/// sends each session again under its own PeerID, and every member reads it.
#[test]
fn a_log_with_a_refused_delta_heals_from_the_copy_of_the_device() {
    for app in APPS {
        let (mut copy, first) = left_behind(app);
        let second = test_peer();
        assert!(copy.adopt_session(second, test_entry(second)));
        copy.crdt().commit();
        let whole = copy
            .crdt()
            .export(loro::ExportMode::all_updates())
            .expect("an export");
        let mut kept = vec![(second, Payload::new(whole))];
        let stuck = read_by_another(app, &kept);
        assert!(!reads_it_all(&stuck, &copy), "{app:?}: the delta was read");

        let mut rig = Rig::open(app);
        restore(&mut rig, &copy, &[first, second]);
        let document_id = rig.document_id;
        rig.event(LogicEvent::RemoteUpdateBatch {
            document_id,
            deltas: log(&kept),
        });
        rig.forget();
        rig.ready();
        assert!(rig.told().0.is_empty(), "{app:?}: the copy was closed");
        kept.extend(left(&rig, &[first, second]));
        let reader = read_by_another(app, &kept);
        assert_eq!(reader.told(), (Vec::new(), Some(Role::Owner)), "{app:?}");
        assert!(reads_it_all(&reader, &copy), "{app:?}: a part is lost");
    }
}

/// `AUTHOR-057`: the same log, where the operations of the others stand in a
/// snapshot of the relay alone. The member who joined from it cannot sign them
/// again, and does not need to: the snapshot carries them.
#[test]
fn a_log_a_late_member_broke_heals_beside_the_snapshot() {
    for app in APPS {
        let (theirs, _) = left_behind(app);
        let folded = theirs.export_snapshot();
        let mut copy = DocState::new(app).expect("an engine");
        assert!(copy.import_snapshot(&folded).is_ok());
        let late = test_peer();
        assert!(copy.adopt_session(late, test_entry(late)));
        copy.crdt().commit();
        let whole = copy
            .crdt()
            .export(loro::ExportMode::all_updates())
            .expect("an export");
        let mut kept = vec![(late, Payload::new(whole))];
        let reads = |deltas: &[(PeerId, Payload<DeltaBytes>)], rig: &mut Rig| {
            rig.serve(folded.clone(), 0);
            let document_id = rig.document_id;
            rig.event(LogicEvent::RemoteUpdateBatch {
                document_id,
                deltas: log(deltas),
            });
        };

        let mut rig = Rig::open(app);
        restore(&mut rig, &copy, &[late]);
        reads(&kept, &mut rig);
        rig.forget();
        rig.ready();
        kept.extend(left(&rig, &[late]));
        assert!(kept.len() > 1, "{app:?}: nothing was sent again");

        let mut reader = Rig::open(app);
        reads(&kept, &mut reader);
        reader.ready();
        assert_eq!(reader.told(), (Vec::new(), Some(Role::Owner)), "{app:?}");
        assert!(reads_it_all(&reader, &copy), "{app:?}: a part is lost");
    }
}
