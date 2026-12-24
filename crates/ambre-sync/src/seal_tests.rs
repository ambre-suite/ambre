use super::*;
use ambre_bus::SyncCommand;
use ambre_core::KeyId;
use ambre_protocol::messages::{
    Ciphertext, CommitmentTag, DeltaAuthor, Ephemerals, Nonce, Seq, Signature,
};
use ambre_protocol::public_data::{EphemeralPublicData, UpdatePublicData};
use ambre_protocol::ws::decode_client_msg;
use ambre_protocol::{Ephemeral, Update};

/// A worker with one open document and a socket that records what it is
/// handed.
fn with_socket() -> (
    SyncState,
    Id<Document>,
    ambre_bus::conduit::Receiver<Payload<ambre_protocol::WireFrame>>,
) {
    let (sink, _rx) = LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    state.signing_key = Some(MasterSeed::generate().derive_signing_key());
    let id = Id::<Document>::mint();
    let doc = SyncDocumentState::new(
        id,
        DocumentKey::generate(),
        DocType::Prose,
        crate::Existence::OnRelay,
    );
    state.documents.insert(id, doc);
    state
        .session_nonces
        .insert(id, FixedBytes::from_array([1; 16]));
    let (tx, wire) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(tx);
    (state, id, wire)
}

/// The frames the socket was handed, decoded.
fn sent(
    wire: &ambre_bus::conduit::Receiver<Payload<ambre_protocol::WireFrame>>,
) -> Vec<WsClientMsg> {
    wire.try_iter()
        .map(|bytes| decode_client_msg(&bytes).expect("decode"))
        .collect()
}

/// A summary the Logic thread hands with a delta leaves sealed beside it
/// (`SYNC-113`). One handed before the session holds survives the wait, and
/// the frame names the member the summary names (`PUSH-019`).
#[test]
fn a_summary_handed_with_a_delta_leaves_sealed_beside_it() {
    use ambre_bus::ActivityKind;
    let (mut state, id, wire) = with_socket();
    let summary = ActivitySummary {
        kind: ActivityKind::Content,
        mentions: vec![Id::<User>::from_bytes([5; 16])],
        mentions_all: ambre_bus::MentionScope::Named,
        anchor: None,
        call: None,
    };
    let signing_key = state.signing_key.take();
    state.handle_command(SyncCommand::SendUpdate {
        document_id: id,
        payload: b"a message".to_vec().into(),
        summary: Some(summary.clone()),
    });
    assert!(sent(&wire).is_empty(), "sent before the session held");
    state.signing_key = signing_key;
    state.flush_pre_session_updates(id);
    let frames = sent(&wire);
    // New content travels as a message, routed to the member it names
    // (`PUSH-019`).
    let [WsClientMsg::Routed { update, route }] = frames.as_slice() else {
        panic!("expected one routed update, got {frames:?}");
    };
    assert_eq!(
        route,
        &Some(ambre_core::PushRoute::Members(vec![
            Id::<User>::from_bytes([5; 16])
        ]))
    );
    let body = pipeline::open_update(update, &state.documents[&id].doc_key).expect("opens");
    let body = pipeline::split_update_body(body).expect("splits");
    assert_eq!(body.summary, Some(summary.to_sealed()));
    assert_eq!(body.delta, b"a message");
}

/// A payload frame built by hand, its plaintext in the ciphertext field,
/// never reaches the socket. The same edit through the seal does, and the
/// socket never sees its plaintext (`SYNC-001`, `ZK-001`).
#[test]
fn a_payload_frame_built_outside_the_seal_never_reaches_the_socket() {
    let (state, id, wire) = with_socket();
    let typed = b"a sentence typed in the clear".to_vec();
    let pub_key = FixedBytes::<PublicKey>::from_array([2u8; 32]);
    let key_id = FixedBytes::<KeyId>::from_array([4u8; 16]);
    state.ws_send(&WsClientMsg::Update(Update {
        ciphertext: Payload::<Ciphertext>::new(typed.clone()),
        nonce: FixedBytes::<Nonce>::from_array([0u8; 24]),
        public_data: UpdatePublicData {
            document_id: id,
            pub_key,
            key_id,
            snapshot_id: Id::<Snapshot>::from_bytes([3u8; 16]),
            clock: Seq::<DeltaAuthor>::new(1),
            log_head: ambre_protocol::LogHead::EMPTY,
            log_entry: None,
        },
        commitment_tag: FixedBytes::<CommitmentTag>::from_array([0u8; 32]),
        signature: FixedBytes::<Signature>::from_array([0u8; 64]),
    }));
    state.ws_send(&WsClientMsg::Ephemeral(Ephemeral {
        ciphertext: Payload::<Ciphertext>::new(typed.clone()),
        nonce: FixedBytes::<Nonce>::from_array([0u8; 24]),
        public_data: EphemeralPublicData {
            document_id: id,
            pub_key,
            key_id,
            counter: Seq::<Ephemerals>::new(1),
            log_head: ambre_protocol::LogHead::EMPTY,
            log_entry: None,
        },
        commitment_tag: FixedBytes::<CommitmentTag>::from_array([0u8; 32]),
        signature: FixedBytes::<Signature>::from_array([0u8; 64]),
    }));
    assert!(
        sent(&wire).is_empty(),
        "a hand-built payload reached the socket"
    );

    let mut state = state;
    state.handle_command(SyncCommand::SendUpdate {
        document_id: id,
        payload: typed.clone().into(),
        summary: None,
    });
    state.handle_command(SyncCommand::SendEphemeral {
        document_id: id,
        payload: typed.clone().into(),
    });
    let frames = sent(&wire);
    assert_eq!(frames.len(), 2);
    let key = &state.documents[&id].doc_key;
    let WsClientMsg::Update(update) = &frames[0] else {
        panic!("the first frame is not the update: {:?}", frames[0]);
    };
    assert_ne!(update.ciphertext.as_bytes(), typed);
    let body = pipeline::open_update(update, key).expect("opens");
    assert_eq!(
        pipeline::split_update_body(body).expect("splits").delta,
        typed
    );
    let WsClientMsg::Ephemeral(ephemeral) = &frames[1] else {
        panic!("the second frame is not the ephemeral: {:?}", frames[1]);
    };
    let opened = pipeline::open_ephemeral(ephemeral, key).expect("opens");
    let body = pipeline::split_presence_body(&opened).expect("splits");
    assert_eq!(body.session, FixedBytes::from_array([1; 16]));
    assert_eq!(body.sample, typed);
}

/// `ZK-067`, on the wire: a short reply and a paragraph of a Murmure document
/// leave at one size. The same two edits of a Prose document keep their own.
#[test]
fn an_update_leaves_at_the_size_of_its_bucket_for_murmure_alone() {
    let (mut state, id, wire) = with_socket();
    let mut sizes = |doc_type: DocType| {
        if let Some(doc) = state.documents.get_mut(&id) {
            doc.doc_type = doc_type;
        }
        for payload in [b"ok".to_vec(), (0..=99_u8).collect()] {
            state.handle_command(SyncCommand::SendUpdate {
                document_id: id,
                payload: payload.into(),
                summary: None,
            });
        }
        let frames = sent(&wire);
        let [WsClientMsg::Update(reply), WsClientMsg::Update(paragraph)] = frames.as_slice() else {
            panic!("expected two updates, got {frames:?}");
        };
        [reply, paragraph].map(|update| update.ciphertext.as_bytes().len())
    };
    let [reply, paragraph] = sizes(DocType::Murmure);
    assert_eq!(reply, paragraph, "the relay reads one length");
    let [reply, paragraph] = sizes(DocType::Prose);
    assert!(reply < paragraph);
}
