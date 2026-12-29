//! What a reopened document sends, and who can read it (`AUTHOR-057`).
//! Each test runs in Prose, Trame and Toile alike.

use super::*;
use crate::standing_tests::{APPS, Rig, author, edit_of};
use ambre_bus::{Col, Row, SignedDelta};
use ambre_core::crdt::{CrdtName as _, FoundationRoot};
use ambre_core::index::Pos;
use ambre_core::schema::MetaKey;
use ambre_core::{DeltaBytes, Payload, PeerId};

/// A delta under the PeerID of the session that signed it.
type Signed = (PeerId, Payload<DeltaBytes>);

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
fn left(rig: &Rig, earlier: &[PeerId]) -> Vec<Signed> {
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
fn log(deltas: &[Signed]) -> Vec<SignedDelta> {
    let mut kept = KeptDeltas::default();
    for (signer, payload) in deltas {
        kept.push(*signer, payload.clone());
    }
    kept.past(Seq::<Relay>::ZERO, None)
}

/// A member who holds nothing opens the document from `deltas`.
fn read_by_another(app: DocType, deltas: &[Signed]) -> Rig {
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
        let reads = |deltas: &[Signed], rig: &mut Rig| {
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

/// A page the relay answered before the device: every delta it kept waits on
/// one that every member refuses. Hands back the page, which shows the card,
/// the copy of the device, its two sessions and the log.
fn closed_before_its_copy(app: DocType) -> (Rig, DocState, [PeerId; 2], Vec<Signed>) {
    let (mut copy, first) = left_behind(app);
    let second = test_peer();
    assert!(copy.adopt_session(second, test_entry(second)));
    copy.crdt().commit();
    let all = loro::ExportMode::all_updates();
    let whole = copy.crdt().export(all).expect("an export");
    let mut kept = vec![(second, Payload::new(whole))];
    let base = copy.crdt().oplog_vv();
    copy.crdt()
        .get_map(FoundationRoot::Meta.as_str())
        .insert(MetaKey::Locale.as_str(), "fr")
        .expect("an edit");
    copy.crdt().commit();
    let past = loro::ExportMode::updates(&base);
    let next = copy.crdt().export(past).expect("an export");
    kept.push((second, Payload::new(next)));

    let rig = read_by_another(app, &kept);
    let (refusals, role) = rig.told();
    assert_eq!(refusals.len(), 1, "{app:?}: the page shows no card");
    assert_eq!(role, Some(Role::Viewer), "{app:?}");
    rig.forget();
    (rig, copy, [first, second], kept)
}

/// `RESID-054`, `BUS-072`: the copy lands after the page said that the
/// document cannot be opened. It opens again from that copy, takes edits, and
/// the page hears of it before the open.
#[test]
fn a_copy_that_lands_after_the_refusal_opens_the_document() {
    for app in APPS {
        let (mut rig, copy, sessions, kept) = closed_before_its_copy(app);
        restore(&mut rig, &copy, &sessions);
        let (document_id, doc_type) = (rig.document_id, rig.doc_type);
        assert!(
            rig.ui.try_iter().any(
                |event| matches!(event, UiEvent::DocumentReopens { document_id: id } if id == document_id)
            ),
            "{app:?}: the card stays"
        );
        let writes: Vec<_> = rig.persist.try_iter().map(|(_, write)| write).collect();
        assert!(
            writes
                .iter()
                .any(|write| matches!(write, PersistWrite::ReadBack { .. })),
            "{app:?}: the copy is not read again"
        );
        assert!(
            !writes
                .iter()
                .any(|write| matches!(write, PersistWrite::Snapshot(_) | PersistWrite::Delta(_))),
            "{app:?}: the page wrote over the copy"
        );
        rig.command(LogicCommand::RestoreLocalSnapshot {
            document_id,
            doc_type,
            snapshot: Some(copy.export_snapshot()),
            deltas: Vec::new(),
            sessions: sessions
                .iter()
                .map(|peer| (*peer, FixedBytes::from_array(EARLIER)))
                .collect(),
            read: ambre_bus::CopyRead::ToReopen,
        });
        rig.state.grant_identity(document_id);
        rig.event(LogicEvent::RemoteUpdateBatch {
            document_id,
            deltas: log(&kept),
        });
        rig.ready();
        assert_eq!(rig.told(), (Vec::new(), Some(Role::Owner)), "{app:?}");
        assert!(reads_it_all(&rig, &copy), "{app:?}: a part is lost");
        assert!(rig.edit_travels(), "{app:?}: it stays closed");
    }
}

/// `RESID-054`: a copy that holds nothing the relay sent changes nothing, nor
/// does one this build cannot read. The card stays, and the page asks for
/// nothing again.
#[test]
fn a_late_copy_that_shows_nothing_more_leaves_the_card() {
    for app in APPS {
        for damaged in [true, false] {
            let (mut rig, _, _, _) = closed_before_its_copy(app);
            if damaged {
                rig.restore(Payload::new(b"a damaged row".to_vec()));
            } else {
                rig.restore(author(app).export_snapshot());
            }
            assert!(
                !rig.ui
                    .try_iter()
                    .any(|event| matches!(event, UiEvent::DocumentReopens { .. })),
                "{app:?}"
            );
            assert!(!rig.edit_travels(), "{app:?}: the closed page took an edit");
        }
    }
}
