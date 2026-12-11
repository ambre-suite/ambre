use super::refusal;
use ambre_core::id::{Document, Id, Snapshot};
use ambre_core::{FixedBytes, PublicKey, RefusalCode};
use ambre_protocol::messages::{
    Ciphertext, CommitmentTag, DeltaAuthor, Ephemeral, Ephemerals, Nonce, Relay, Seq, SeqUpdate,
    Signature, Update,
};
use ambre_protocol::public_data::{EphemeralPublicData, UpdatePublicData};
use ambre_protocol::ws::{
    WireFrame, WsClientMsg, WsServerMsg, decode_client_msg, decode_server_msg, encode_client_msg,
    encode_server_msg,
};

fn make_update() -> Update {
    Update {
        ciphertext: ambre_core::Payload::<Ciphertext>::new(vec![1, 2, 3]),
        nonce: FixedBytes::<Nonce>::from_array([4u8; 24]),
        public_data: UpdatePublicData {
            document_id: Id::<Document>::from_bytes([5u8; 16]),
            pub_key: FixedBytes::<PublicKey>::from_array([6u8; 32]),
            key_id: FixedBytes::<ambre_core::KeyId>::from_array([0u8; 16]),
            snapshot_id: Id::<Snapshot>::from_bytes([7u8; 16]),
            clock: Seq::<DeltaAuthor>::new(42),
            log_head: ambre_protocol::LogHead::EMPTY,
            log_entry: None,
        },
        commitment_tag: FixedBytes::<CommitmentTag>::from_array([8u8; 32]),
        signature: FixedBytes::<Signature>::from_array([9u8; 64]),
    }
}

fn make_ephemeral() -> Ephemeral {
    Ephemeral {
        ciphertext: ambre_core::Payload::<Ciphertext>::new(vec![10, 11]),
        nonce: FixedBytes::<Nonce>::from_array([12u8; 24]),
        public_data: EphemeralPublicData {
            document_id: Id::<Document>::from_bytes([13u8; 16]),
            pub_key: FixedBytes::<PublicKey>::from_array([14u8; 32]),
            key_id: FixedBytes::<ambre_core::KeyId>::from_array([0u8; 16]),
            counter: Seq::<Ephemerals>::new(15),
            log_head: ambre_protocol::LogHead::EMPTY,
            log_entry: None,
        },
        commitment_tag: FixedBytes::<CommitmentTag>::from_array([16u8; 32]),
        signature: FixedBytes::<Signature>::from_array([17u8; 64]),
    }
}

#[test]
fn roundtrip_client_subscribe() {
    let msg = WsClientMsg::Subscribe {
        document_id: Id::<Document>::from_bytes([0u8; 16]),
    };
    let bytes = encode_client_msg(&msg);
    assert_eq!(bytes.as_bytes()[0], ambre_protocol::CURRENT_VERSION.get());
    let decoded = decode_client_msg(&bytes).unwrap();
    assert!(matches!(decoded, WsClientMsg::Subscribe { .. }));
}

#[test]
fn roundtrip_client_unsubscribe() {
    let msg = WsClientMsg::Unsubscribe {
        document_id: Id::<Document>::from_bytes([1u8; 16]),
    };
    let decoded = decode_client_msg(&encode_client_msg(&msg)).unwrap();
    assert!(matches!(decoded, WsClientMsg::Unsubscribe { .. }));
}

#[test]
fn roundtrip_client_update() {
    let update = make_update();
    let msg = WsClientMsg::Update(update);
    let decoded = decode_client_msg(&encode_client_msg(&msg)).unwrap();
    assert!(matches!(decoded, WsClientMsg::Update(_)));
}

#[test]
fn roundtrip_client_ephemeral() {
    let eph = make_ephemeral();
    let msg = WsClientMsg::Ephemeral(eph);
    let decoded = decode_client_msg(&encode_client_msg(&msg)).unwrap();
    assert!(matches!(decoded, WsClientMsg::Ephemeral(_)));
}

#[test]
fn roundtrip_client_request_missing() {
    let msg = WsClientMsg::RequestMissing {
        document_id: Id::<Document>::from_bytes([1u8; 16]),
        after_seq: Seq::<Relay>::new(5),
    };
    let decoded = decode_client_msg(&encode_client_msg(&msg)).unwrap();
    assert!(matches!(decoded, WsClientMsg::RequestMissing { .. }));
}

#[test]
fn roundtrip_server_subscribed() {
    let msg = WsServerMsg::Subscribed {
        document_id: Id::<Document>::from_bytes([2u8; 16]),
    };
    let decoded = decode_server_msg(&encode_server_msg(&msg)).unwrap();
    assert!(matches!(decoded, WsServerMsg::Subscribed { .. }));
}

#[test]
fn roundtrip_server_update() {
    let msg = WsServerMsg::Update {
        seq: Seq::<Relay>::new(100),
        update: make_update(),
    };
    let decoded = decode_server_msg(&encode_server_msg(&msg)).unwrap();
    assert!(matches!(decoded, WsServerMsg::Update { seq: _, update: _ }));
}

#[test]
fn roundtrip_server_ephemeral() {
    let msg = WsServerMsg::Ephemeral(make_ephemeral());
    let decoded = decode_server_msg(&encode_server_msg(&msg)).unwrap();
    assert!(matches!(decoded, WsServerMsg::Ephemeral(_)));
}

#[test]
fn roundtrip_server_missing_updates() {
    let msg = WsServerMsg::MissingUpdates {
        document_id: Id::<Document>::from_bytes([3u8; 16]),
        updates: vec![SeqUpdate {
            seq: Seq::<Relay>::new(1),
            update: make_update(),
        }],
    };
    let decoded = decode_server_msg(&encode_server_msg(&msg)).unwrap();
    assert!(matches!(decoded, WsServerMsg::MissingUpdates { .. }));
}

#[test]
fn roundtrip_server_snapshot_required() {
    let msg = WsServerMsg::SnapshotRequired {
        document_id: Id::<Document>::from_bytes([4u8; 16]),
    };
    let decoded = decode_server_msg(&encode_server_msg(&msg)).unwrap();
    assert!(matches!(decoded, WsServerMsg::SnapshotRequired { .. }));
}

#[test]
fn roundtrip_server_snapshot_available() {
    let msg = WsServerMsg::SnapshotAvailable {
        document_id: Id::<Document>::from_bytes([5u8; 16]),
        snapshot_id: Id::<Snapshot>::from_bytes([6u8; 16]),
        covered_seq: Seq::<Relay>::new(9),
    };
    let decoded = decode_server_msg(&encode_server_msg(&msg)).unwrap();
    assert!(matches!(decoded, WsServerMsg::SnapshotAvailable { .. }));
}

#[test]
fn roundtrip_server_key_rotation_required() {
    let msg = WsServerMsg::KeyRotationRequired {
        document_id: Id::<Document>::from_bytes([7u8; 16]),
    };
    let decoded = decode_server_msg(&encode_server_msg(&msg)).unwrap();
    assert!(matches!(decoded, WsServerMsg::KeyRotationRequired { .. }));
}

#[test]
fn roundtrip_server_document_revoked() {
    let msg = WsServerMsg::DocumentRevoked {
        document_id: Id::<Document>::from_bytes([9u8; 16]),
    };
    let decoded = decode_server_msg(&encode_server_msg(&msg)).unwrap();
    assert!(matches!(decoded, WsServerMsg::DocumentRevoked { .. }));
}

#[test]
fn roundtrip_server_error() {
    let doc = Id::<Document>::from_bytes([3u8; 16]);
    let msg = refusal(Some(doc), RefusalCode::Conflict);
    let decoded = decode_server_msg(&encode_server_msg(&msg)).unwrap();
    match decoded {
        WsServerMsg::Error { document_id, code } => {
            assert_eq!(document_id, Some(doc));
            assert_eq!(code, RefusalCode::Conflict);
        }
        _ => panic!("expected Error variant"),
    }
}

#[test]
fn version_byte_is_the_current_version() {
    let msg = WsClientMsg::Subscribe {
        document_id: Id::<Document>::from_bytes([0u8; 16]),
    };
    let bytes = encode_client_msg(&msg);
    assert_eq!(bytes.as_bytes()[0], ambre_protocol::CURRENT_VERSION.get());
}

#[test]
fn empty_frame_is_error() {
    assert!(decode_client_msg(&ambre_core::Payload::new(Vec::new())).is_err());
}

#[test]
fn wrong_version_byte_is_error() {
    let msg = ambre_core::Payload::<WireFrame>::new(vec![0x01, 0x00]);
    assert!(decode_client_msg(&msg).is_err());
}

#[test]
fn garbage_data_returns_error_not_panics() {
    let result = decode_client_msg(&ambre_core::Payload::new(vec![0x02, 0xFF, 0xFE, 0xFD]));
    assert!(result.is_err());
}
