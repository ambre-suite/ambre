use super::*;

fn seq_update(seq: u64) -> ambre_protocol::SeqUpdate {
    use ambre_protocol::messages::{
        Ciphertext, CommitmentTag, DeltaAuthor, Nonce, Relay, Seq, Signature,
    };
    ambre_protocol::SeqUpdate {
        seq: Seq::<Relay>::new(seq),
        update: ambre_protocol::Update {
            ciphertext: ambre_core::Payload::<Ciphertext>::new(vec![seq as u8]),
            nonce: FixedBytes::<Nonce>::from_array([0u8; 24]),
            public_data: ambre_protocol::public_data::UpdatePublicData {
                document_id: Id::<Document>::mint(),
                pub_key: ambre_core::FixedBytes::<PublicKey>::from_array([1u8; 32]),
                key_id: FixedBytes::<ambre_core::KeyId>::from_array([0u8; 16]),
                snapshot_id: Id::<ambre_core::id::Snapshot>::from_bytes([0u8; 16]),
                clock: Seq::<DeltaAuthor>::new(seq),
                log_head: ambre_protocol::LogHead::EMPTY,
                log_entry: None,
            },
            commitment_tag: FixedBytes::<CommitmentTag>::from_array([0u8; 32]),
            signature: FixedBytes::<Signature>::from_array([0u8; 64]),
        },
    }
}

#[test]
fn a_replay_page_stops_at_the_first_unreadable_delta() {
    use ambre_core::{Relay, Seq};
    let fetched = vec![
        (Seq::<Relay>::new(4), Some(seq_update(4))),
        (Seq::<Relay>::new(2), Some(seq_update(2))),
        (Seq::<Relay>::new(3), None),
        (Seq::<Relay>::new(1), Some(seq_update(1))),
    ];
    let (page, unreadable) = contiguous_prefix(fetched);
    let seqs: Vec<u64> = page.iter().map(|u| u.seq.get()).collect();
    assert_eq!(seqs, [1, 2], "seq 4 is held back behind the hole at 3");
    assert_eq!(unreadable, Some(Seq::<Relay>::new(3)));

    let (page, unreadable) = contiguous_prefix(vec![
        (
            ambre_core::Seq::<ambre_core::Relay>::new(2),
            Some(seq_update(2)),
        ),
        (
            ambre_core::Seq::<ambre_core::Relay>::new(1),
            Some(seq_update(1)),
        ),
    ]);
    assert_eq!(page.len(), 2);
    assert_eq!(unreadable, None);
}

#[test]
fn a_refused_clock_carries_the_expected_and_the_received_value() {
    let update = seq_update(9).update;
    let refusal = update_refusal(
        &update,
        &AppError::ClockMismatch {
            expected: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(
                5,
            ),
            got: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(9),
        },
    );
    let WsServerMsg::ClockRefused {
        document_id,
        clock,
        expected,
        signature,
    } = refusal
    else {
        panic!("expected a clock refusal, got {refusal:?}");
    };
    assert_eq!(document_id, update.public_data.document_id);
    assert_eq!((clock.get(), expected.get()), (9, 5));
    assert_eq!(signature, update.signature, "the refusal names the delta");
}

/// `SRV-169`: after a refused clock, the socket drops the document's later
/// deltas. Only the author's answer to the delta that raised the fence
/// lifts it, and leaving the document forgets it.
#[test]
fn a_refused_clock_fences_the_socket_until_its_answer() {
    use ambre_protocol::messages::Signature;
    let doc = Id::<Document>::mint();
    let other = Id::<Document>::mint();
    let mut fences = ClockFences::default();
    fences.raise(doc, FixedBytes::<Signature>::from_array([1; 64]));
    assert!(fences.holds(&doc) && !fences.holds(&other));
    fences.answer(doc, &FixedBytes::<Signature>::from_array([2; 64]));
    assert!(
        fences.holds(&doc),
        "an answer to another delta lifts nothing"
    );
    fences.answer(doc, &FixedBytes::<Signature>::from_array([1; 64]));
    assert!(!fences.holds(&doc));
    fences.raise(doc, FixedBytes::<Signature>::from_array([3; 64]));
    fences.forget(&doc);
    assert!(!fences.holds(&doc));
}

#[test]
fn a_store_failure_reaches_the_client_without_its_name_or_text() {
    let cause = AppError::Redis(crate::error::FaultText::bare(
        "clock validation failed: ERR connection refused",
    ));
    let update = seq_update(1).update;
    let doc = update.public_data.document_id;
    assert!(matches!(
        update_refusal(&update, &cause),
        WsServerMsg::DeltaRefused {
            document_id,
            signature,
            code: RefusalCode::InternalError,
        } if document_id == doc && signature == update.signature
    ));
}

/// `SRV-115`: a delta for a locked segment is refused with the lock's
/// code, and the refusal names the delta.
#[test]
fn a_delta_for_a_locked_segment_is_refused_with_the_lock() {
    let update = seq_update(2).update;
    let doc = update.public_data.document_id;
    assert!(matches!(
        update_refusal(&update, &AppError::SegmentLocked),
        WsServerMsg::DeltaRefused {
            document_id,
            signature,
            code: RefusalCode::SegmentLocked,
        } if document_id == doc && signature == update.signature
    ));
}

/// `SRV-186`: a delta the relay failed to sequence is named, and fences
/// the socket like a refused clock. A refusal that took a clock's place
/// for another cause raises nothing.
#[test]
fn a_delta_the_relay_failed_to_sequence_is_named_and_fences_the_socket() {
    let update = seq_update(3).update;
    let doc = update.public_data.document_id;
    let failed = update_refusal(
        &update,
        &AppError::Redis(crate::error::FaultText::bare("down")),
    );
    let mut fences = ClockFences::default();
    fences.raise_for(&failed);
    assert!(fences.holds(&doc), "the failed delta fences its document");
    fences.answer(doc, &update.signature);
    assert!(!fences.holds(&doc), "the author's answer lifts it");

    let deleted = AppError::NotFound {
        resource: crate::error::Resource::Document,
    };
    fences.raise_for(&update_refusal(&update, &deleted));
    fences.raise_for(&update_refusal(&update, &AppError::RotationOwed));
    assert!(
        !fences.holds(&doc),
        "a deleted document or an owed key fences nothing"
    );
}

/// `SRV-096`: a subscription refused on a store failure answers without the
/// store's text. A plain refusal still reads as forbidden.
#[test]
fn a_refused_subscription_carries_no_store_text() {
    let doc = Id::<Document>::mint();
    let cause = AppError::Database(sqlx::Error::Protocol(
        "relation \"document_members\" does not exist".into(),
    ));
    let code_of = |answer: WsServerMsg| match answer {
        WsServerMsg::Error {
            document_id: Some(d),
            code,
        } if d == doc => Some(code),
        _ => None,
    };
    assert_eq!(
        code_of(subscribe_refusal(doc, &cause)),
        Some(RefusalCode::InternalError)
    );
    assert_eq!(
        code_of(subscribe_refusal(doc, &AppError::Forbidden)),
        Some(RefusalCode::Forbidden)
    );
    let unseen = AppError::NotFound {
        resource: crate::error::Resource::Document,
    };
    assert_eq!(
        code_of(subscribe_refusal(doc, &unseen)),
        Some(RefusalCode::Forbidden),
        "a document the caller cannot see answers as one it may not join"
    );
}

/// `SRV-123`: a frame refused while a rotation is owed is answered by name.
/// The author learns which key and which clock to seal again.
#[test]
fn a_frame_refused_for_its_key_names_the_key_and_the_clock() {
    let update = seq_update(4).update;
    let refusal = update_refusal(&update, &AppError::RotationOwed);
    let WsServerMsg::KeyRefused {
        document_id,
        key_id,
        clock,
    } = refusal
    else {
        panic!("expected a key refusal");
    };
    assert_eq!(document_id, update.public_data.document_id);
    assert_eq!(key_id, update.public_data.key_id);
    assert_eq!(clock.get(), 4);
}
