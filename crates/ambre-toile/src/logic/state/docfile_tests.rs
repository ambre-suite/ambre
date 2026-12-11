use crate::NodeId;
use ambre_client_core::docfile::{
    AMBRE_VERSION, HEADER_LEN, read_ambre_plaintext_as, write_ambre_plaintext,
};
use ambre_core::DocType;

use kurbo::{Point, Size};

use crate::logic::command::{InitContent, ToileCommand};
use crate::logic::document::values::{ElementKind, ShapeKind};

use super::*;

fn doc_id() -> Id<Document> {
    Id::<Document>::from_bytes([
        0x01, 0x8f, 0x2a, 0x3b, 0x7c, 0x4d, 0x70, 0x00, 0x80, 0x00, 0x11, 0x22, 0x33, 0x44, 0x55,
        0x66,
    ])
}

/// A board carrying two elements, so the round trip is asserted on more than
/// an empty document.
fn populated() -> ToileState {
    let mut state = ToileState::new();
    for i in 0..2 {
        state.handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Shape(ShapeKind::Rect),
            at: Point::new(10.0 * f64::from(i), 20.0),
            size: Size::new(100.0, 50.0),
            content: InitContent::None,
            fill: None,
            correlate: None,
        });
    }
    state
}

#[test]
fn the_header_names_toile_and_the_document() {
    let bytes = populated()
        .export_ambre_plaintext(doc_id())
        .expect("the document reads");
    let header = import_ambre_plaintext(&bytes).expect("a Toile container");
    assert_eq!(header.version, AMBRE_VERSION);
    assert_eq!(header.doc_type, DocType::Toile);
    assert_eq!(header.document_id, doc_id());
    assert_eq!(header.payload, bytes.as_bytes()[HEADER_LEN..]);
    assert!(!header.payload.is_empty());
}

#[test]
fn a_round_trip_keeps_the_history_whole() {
    // I1 at its strictest: a board that opens the file holds the history it
    // was written from, and not one operation more. Its own scaffolding is
    // the one the file already carries (`TOILE-265`). The bytes are not
    // compared: two identities encode in an order the engine does not fix.
    let source = populated();
    let bytes = source
        .export_ambre_plaintext(doc_id())
        .expect("the document reads");
    let mut restored = ToileState::new();
    restored
        .import_ambre_plaintext(&bytes)
        .expect("a Toile container");
    assert_eq!(restored.doc.oplog_vv(), source.doc.oplog_vv());
    assert_eq!(restored.doc.oplog_frontiers(), source.doc.oplog_frontiers());
    assert_eq!(restored.doc.get_deep_value(), source.doc.get_deep_value());
}

#[test]
fn round_trip_preserves_the_document_state() {
    let source = populated();
    let expected: Vec<NodeId> = source.layer_order().to_vec();
    let bytes = source
        .export_ambre_plaintext(doc_id())
        .expect("the document reads");

    let mut restored = ToileState::new();
    let (id, events) = restored
        .import_ambre_plaintext(&bytes)
        .expect("a Toile container");
    assert_eq!(id, doc_id());
    assert_eq!(events.len(), 1, "one repaint, not one per element");
    // The derived caches are rebuilt, not left empty: paint order and the
    // element count come from `rebuild_caches`, not from the raw CRDT.
    assert_eq!(restored.layer_order(), expected.as_slice());
    assert_eq!(restored.element_count(), source.element_count());
}

#[test]
fn a_trame_file_is_re_dispatched_not_coerced() {
    let trame = write_ambre_plaintext(
        DocType::Trame,
        doc_id(),
        &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(b"whatever".to_vec()),
    );
    assert_eq!(
        import_ambre_plaintext(&trame),
        Err(DocFileError::WrongDocType {
            found: DocType::Trame
        })
    );
    let mut state = ToileState::new();
    // `.err()`: `ToileEvent` (the success half) is not `PartialEq`.
    assert_eq!(
        state.import_ambre_plaintext(&trame).err(),
        Some(DocFileError::WrongDocType {
            found: DocType::Trame
        })
    );
    // The same bytes are accepted, unchanged, by the importer they name.
    assert!(read_ambre_plaintext_as(DocType::Trame, &trame).is_ok());
}

#[test]
fn a_corrupt_payload_under_a_valid_header_is_typed_not_a_panic() {
    let bytes = write_ambre_plaintext(
        DocType::Toile,
        doc_id(),
        &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(b"not a loro snapshot".to_vec()),
    );
    let mut state = ToileState::new();
    assert_eq!(
        state.import_ambre_plaintext(&bytes).err(),
        Some(DocFileError::PayloadRejected)
    );
}

#[test]
fn a_rejected_file_leaves_both_the_input_and_the_state_alone() {
    // I3, on the two things a failed open must not damage: the file's bytes
    // and the board already open.
    let good = populated()
        .export_ambre_plaintext(doc_id())
        .expect("the document reads");
    let mut state = ToileState::new();
    state.import_ambre_plaintext(&good).expect("loads");
    let before_state = state.export_snapshot();
    let before_layers = state.layer_order().to_vec();

    let cases: Vec<Vec<u8>> = vec![
        good.as_bytes()[..8].to_vec(),
        {
            let mut b = good.clone().into_bytes();
            b[0] = b'X';
            b
        },
        {
            let mut b = good.clone().into_bytes();
            b[4] = AMBRE_VERSION.get() + 1;
            b
        },
        write_ambre_plaintext(
            DocType::Trame,
            doc_id(),
            &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(b"whatever".to_vec()),
        )
        .into_bytes(),
        write_ambre_plaintext(
            DocType::Toile,
            doc_id(),
            &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(b"not a loro snapshot".to_vec()),
        )
        .into_bytes(),
    ];
    for bytes in cases {
        let before_bytes = bytes.clone();
        let container = ambre_core::Payload::<ambre_core::PlaintextContainer>::new(bytes.clone());
        assert!(state.import_ambre_plaintext(&container).is_err());
        assert_eq!(bytes, before_bytes, "a failed import rewrote its input");
        assert_eq!(
            state.export_snapshot(),
            before_state,
            "a failed import mutated the open board"
        );
    }
    assert_eq!(state.layer_order(), before_layers.as_slice());
}
