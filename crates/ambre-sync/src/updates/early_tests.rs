//! An edit, or a reopen, that reaches the worker while an open or a creation
//! of its document is still in flight.

use super::tests::{TEST_NONCE, drain, sent_bodies, setup};
use super::*;
use crate::DeltaAuthor;
use ambre_crypto::DocumentKey;

/// Asks the relay for `document_id`. The task that asks never runs: the test
/// gives its answer. The identity the open issues is the one of the rig.
fn asked(state: &mut SyncState, document_id: Id<Document>) -> tokio::task::LocalSet {
    let tasks = tokio::task::LocalSet::new();
    let _entered = tasks.enter();
    let (event_tx, _events) = ambre_bus::conduit::unbounded();
    state.event_tx = Some(event_tx);
    state.handle_open_document(document_id, DocType::Toile);
    state.event_tx = None;
    tasks
}

/// What the relay answered an open of `document_id`.
fn opened(document_id: Id<Document>, key: &DocumentKey, existence: crate::Existence) -> SyncEvent {
    SyncEvent::OpenDocumentReady {
        document_id,
        doc_key: crate::vouched::Vouched::assumed(key.clone()),
        snapshot_payload: None,
        snapshot_id: Id::<Snapshot>::genesis(document_id),
        covered_seq: Seq::<Relay>::ZERO,
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: None,
        fallback: None,
        doc_type: DocType::Toile,
        existence,
        signing_keys: Vec::new(),
        role: ambre_bus::Role::Owner,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links: Vec::new(),
        writers: crate::membership_log::Writers::Unchecked,
        departed: None,
    }
}

/// An empty replay of `document_id`.
fn replayed(document_id: Id<Document>) -> WsServerMsg {
    WsServerMsg::MissingUpdates {
        document_id,
        updates: Vec::new(),
    }
}

fn release(state: &mut SyncState, document_id: Id<Document>) {
    state.handle_command(SyncCommand::ReleaseDocument {
        document_id,
        applied_seq: Seq::<Relay>::ZERO,
    });
}

/// `SYNC-379`: the launcher writes the first state of a new board, then
/// releases it, before the relay answered its open. Both wait. The first
/// state is then sent ahead of a later edit, and nothing is refused.
#[test]
fn an_edit_made_while_the_open_is_in_flight_is_held_then_sent() {
    for existence in [crate::Existence::LocalOnly, crate::Existence::OnRelay] {
        let (mut state, rx, doc, key, sk, _snap) = setup();
        let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
        state.set_mock_ws(ws_tx);
        state.signing_key = Some(sk);
        state.documents.remove(&doc);
        let _open = asked(&mut state, doc);

        state.handle_send_update(doc, b"first".to_vec());
        release(&mut state, doc);
        assert!(drain(&rx).is_empty(), "{existence:?}: nothing is refused");

        state.handle_sync_event(opened(doc, &key, existence));
        state.handle_send_update(doc, b"second".to_vec());
        assert_eq!(
            state.light_doc_type(doc),
            None,
            "{existence:?}: the release waits on the edits"
        );
        if existence == crate::Existence::LocalOnly {
            state.handle_sync_event(SyncEvent::DocumentMaterialized { document_id: doc });
        } else {
            state.handle_ws_message(replayed(doc));
        }
        let deltas: Vec<_> = sent_bodies(&ws_rx, &key)
            .into_iter()
            .map(|(_, d)| d)
            .collect();
        assert_eq!(
            deltas,
            [b"first".to_vec(), b"second".to_vec()],
            "{existence:?}"
        );
    }
}

/// `SYNC-379`: a copy writes its whole content and leaves at once. With an
/// open the relay answers late, each delta still reaches it, in order, and
/// the copy stays in memory until then.
#[test]
fn a_copy_released_at_once_reaches_the_relay_whole() {
    let (mut state, rx, doc, key, sk, _snap) = setup();
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.signing_key = Some(sk);
    state.documents.remove(&doc);
    let _open = asked(&mut state, doc);
    let content = [b"one".to_vec(), b"two".to_vec(), b"three".to_vec()];
    for delta in &content {
        state.handle_send_update(doc, delta.clone());
    }
    release(&mut state, doc);
    assert!(drain(&rx).is_empty(), "nothing is refused");
    assert!(sent_bodies(&ws_rx, &key).is_empty(), "the open is slow");

    state.handle_sync_event(opened(doc, &key, crate::Existence::OnRelay));
    state.handle_ws_message(replayed(doc));
    let sent: Vec<_> = sent_bodies(&ws_rx, &key)
        .into_iter()
        .map(|(_, delta)| delta)
        .collect();
    assert_eq!(sent, content);
    assert_eq!(state.light_doc_type(doc), None, "no echo came yet");
}

/// `SYNC-379`: an open that fails drops no edit held for it. The next open
/// of the document sends it.
#[test]
fn an_open_that_fails_keeps_the_edits_held_for_it() {
    let (mut state, _rx, doc, key, sk, _snap) = setup();
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.signing_key = Some(sk);
    state.documents.remove(&doc);
    let _open = asked(&mut state, doc);
    state.handle_send_update(doc, b"first".to_vec());
    state.handle_sync_event(SyncEvent::OpenDocumentFailed {
        document_id: doc,
        cause: OpenFailure::Transient,
    });
    assert!(state.opening.is_empty());

    state.handle_sync_event(opened(doc, &key, crate::Existence::OnRelay));
    state.handle_ws_message(replayed(doc));
    assert_eq!(sent_bodies(&ws_rx, &key), [(TEST_NONCE, b"first".to_vec())]);
}

/// `SYNC-379`: a release asked during an open with no edit held lands once
/// the relay answered.
#[test]
fn a_release_asked_during_an_open_lands_with_its_answer() {
    let (mut state, _rx, doc, key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    state.documents.remove(&doc);
    let _open = asked(&mut state, doc);
    release(&mut state, doc);
    assert_eq!(state.light_doc_type(doc), None);
    state.handle_sync_event(opened(doc, &key, crate::Existence::OnRelay));
    assert_eq!(state.light_doc_type(doc), Some(DocType::Toile));
}

/// `SYNC-380`: the user opens a new board while its creation is in flight.
/// The relay still reads it as absent, or already holds it. Either way its
/// first edit leaves once, under the key the creation sent.
#[test]
fn a_reopen_during_a_creation_keeps_its_key_and_its_edits() {
    for existence in [crate::Existence::LocalOnly, crate::Existence::OnRelay] {
        let (mut state, rx, doc, key, sk, _snap) = setup();
        let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
        state.set_mock_ws(ws_tx);
        state.signing_key = Some(sk);
        let held = state.documents.get_mut(&doc).expect("an open document");
        held.existence = crate::Existence::LocalOnly;
        held.creating = LazyCreate::InFlight;
        state.handle_send_update(doc, b"first".to_vec());
        release(&mut state, doc);

        let _open = asked(&mut state, doc);
        // An absent answer draws a key of its own, which nothing may use.
        let answered = match existence {
            crate::Existence::LocalOnly => DocumentKey::generate(),
            crate::Existence::OnRelay => key.clone(),
        };
        state.handle_sync_event(opened(doc, &answered, existence));
        if existence == crate::Existence::OnRelay {
            state.handle_ws_message(replayed(doc));
        }
        assert!(
            drain(&rx)
                .iter()
                .any(|e| matches!(e, LogicEvent::DocumentReady { .. })),
            "{existence:?}: the document is ready"
        );
        state.handle_sync_event(SyncEvent::DocumentMaterialized { document_id: doc });
        state.handle_send_update(doc, b"second".to_vec());
        let deltas: Vec<_> = sent_bodies(&ws_rx, &key)
            .into_iter()
            .map(|(_, d)| d)
            .collect();
        assert_eq!(
            deltas,
            [b"first".to_vec(), b"second".to_vec()],
            "{existence:?}"
        );
        assert!(state.documents.contains_key(&doc), "the reopen stands");
    }
}

/// `SYNC-380`: a frame with no echo yet outlives a reopen, so a refusal of
/// it still finds its body.
#[test]
fn a_reopen_keeps_the_frames_with_no_echo() {
    let (mut state, _rx, doc, key, sk, _snap) = setup();
    let (ws_tx, _ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.signing_key = Some(sk);
    state.handle_send_update(doc, b"first".to_vec());
    state.handle_sync_event(opened(doc, &key, crate::Existence::OnRelay));
    let held = &state.documents[&doc];
    assert_eq!(held.rekey.sent_len(), 1);
    assert_eq!(held.local_clock, Seq::<DeltaAuthor>::new(1));
}

/// `SYNC-380`: what waits for a creation stays held until the relay holds the
/// row, and leaves then, ahead of what the open queued.
#[test]
fn a_held_edit_leaves_once_the_relay_holds_the_row() {
    let (mut state, _rx, doc, key, sk, _snap) = setup();
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.signing_key = Some(sk);
    let held = state.documents.get_mut(&doc).expect("an open document");
    held.existence = crate::Existence::LocalOnly;
    held.creating = LazyCreate::InFlight;
    state.handle_send_update(doc, b"first".to_vec());
    assert_eq!(state.documents[&doc].pending_updates.len(), 1);

    state.flush_pre_session_updates(doc);
    assert!(sent_bodies(&ws_rx, &key).is_empty(), "no row to write to");
    assert_eq!(state.documents[&doc].pending_updates.len(), 1);

    let held = state.documents.get_mut(&doc).expect("an open document");
    held.existence = crate::Existence::OnRelay;
    held.creating = LazyCreate::Idle;
    state.flush_pre_session_updates(doc);
    let sent = sent_bodies(&ws_rx, &key);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].1, b"first".to_vec());
}

/// `SYNC-381`: a log kept by an earlier session counts as walked, with no
/// walk in this one.
#[test]
fn a_kept_log_reads_as_walked() {
    let (mut state, _rx, doc, key, _sk, _snap) = setup();
    assert_eq!(state.log_walk(doc), crate::LogWalk::Never);
    state.kept_logs.insert(
        doc,
        ambre_bus::KeptLog {
            anchor: ambre_core::FixedBytes::from_array([1; 32]),
            head: crate::membership_log::LogHead::EMPTY,
            key: key.id(),
            links: Vec::new(),
            writers: Vec::new(),
        },
    );
    assert_eq!(state.log_walk(doc), crate::LogWalk::Walked);
}
