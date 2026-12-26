use super::*;
use ambre_bus::{Col, Row};
use ambre_core::index::Pos;
use ambre_trame::message::TrameCommand;

/// A delta a session of `peer` wrote, carrying `bytes` of cell text.
fn written_by(peer: ambre_core::PeerId, bytes: usize) -> SignedDelta {
    let mut author = TrameState::new();
    assert!(author.adopt_session(peer, crate::test_entry(peer)));
    let payload = author
        .handle_command(TrameCommand::SetCellText {
            row: Pos::<Row>::new(0),
            col: Pos::<Col>::new(0),
            text: "x".repeat(bytes),
        })
        .update
        .expect("an edit writes a delta");
    SignedDelta {
        seq: ambre_core::Seq::<ambre_core::Relay>::new(peer.get()),
        payload,
        nonce: FixedBytes::from_array([0; 16]),
        peer,
        user: None,
        summary: None,
    }
}

/// `SYNC-131`: a replay larger than a slice lands over several passes,
/// each importing at most a slice. The loop comes back unasked, and what
/// reads the whole replay waits for its last slice. `CHROME-673`: so does
/// the word that the document is ready.
#[test]
fn a_long_replay_lands_in_slices_and_yields_between_them() {
    let (to_ui, ui) = test_link();
    let (to_persist, persist) = test_link();
    std::mem::forget(persist);
    let mut state = LogicState::new(to_ui, test_link().0, to_persist);
    let document_id = Id::<Document>::mint();
    state.open_with_identity(document_id, DocType::Trame);
    let deltas: Vec<SignedDelta> = (1..=8)
        .map(|peer| written_by(ambre_core::PeerId::new(peer), 20 << 10))
        .collect();
    let (from_ui_tx, from_ui) = ambre_bus::conduit::to_worker(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>(),
        &Doorbell::new(),
    );
    let (from_sync_tx, from_sync) = ambre_bus::conduit::to_worker(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>(),
        &Doorbell::new(),
    );
    drop(from_ui_tx);
    let queued = from_sync_tx.try_send(LogicEvent::RemoteUpdateBatch {
        document_id,
        deltas,
    });
    assert!(queued.is_ok());
    let queued = from_sync_tx.try_send(LogicEvent::DocumentReady {
        document_id,
        role: Role::Editor,
    });
    assert!(queued.is_ok());
    state.drain_pass(&from_ui, &from_sync);
    assert!(state.has_pending_work(), "the loop comes back unasked");
    assert_eq!(
        state.docs[&document_id].ready_held,
        HeldReady::Held,
        "the end waits"
    );
    let told = || {
        ui.try_iter()
            .any(|event| matches!(event, UiEvent::DocumentReady { .. }))
    };
    let mut passes = 1;
    while state.has_pending_work() {
        assert!(!told(), "a page half replayed never reads as ready");
        let left = state.docs[&document_id].replay.len();
        state.drain_pass(&from_ui, &from_sync);
        let took = left - state.docs[&document_id].replay.len();
        assert!(took as u64 * (20 << 10) <= REPLAY_SLICE_BYTES.get().max(20 << 10));
        passes += 1;
    }
    assert!(passes >= 3, "the replay took {passes} passes");
    assert_eq!(
        state.docs[&document_id].ready_held,
        HeldReady::Absent,
        "the end ran"
    );
    assert!(told(), "the view learns the end with the last slice");
}

/// A slice always takes one delta, even one past the slice size.
#[test]
fn a_slice_takes_one_delta_whatever_its_size() {
    let mut queue: VecDeque<(Seq<Relay>, ambre_core::Payload<ambre_core::DeltaBytes>)> = [
        (
            ambre_core::Seq::<ambre_core::Relay>::new(1),
            vec![0; usize::try_from(REPLAY_SLICE_BYTES.get()).unwrap() * 2].into(),
        ),
        (
            ambre_core::Seq::<ambre_core::Relay>::new(2),
            vec![0; 1].into(),
        ),
    ]
    .into_iter()
    .collect();
    assert_eq!(take_slice(&mut queue).len(), 1);
    assert_eq!(take_slice(&mut queue).len(), 1);
    assert!(take_slice(&mut queue).is_empty());
}
