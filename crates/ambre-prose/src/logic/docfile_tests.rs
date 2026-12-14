use crate::message::DocChar;
use ambre_client_core::docfile::{AMBRE_VERSION, HEADER_LEN};
use ambre_core::index::{Pos, Span};

use super::*;
use crate::message::ProseCommand;

fn doc_id() -> Id<Document> {
    Id::<Document>::from_bytes([
        0x01, 0x8f, 0x2a, 0x3b, 0x7c, 0x4d, 0x70, 0x00, 0x80, 0x00, 0x11, 0x22, 0x33, 0x44, 0x55,
        0x66,
    ])
}

/// A document with text and a mark, so the round trip is asserted on more
/// than an empty paragraph.
fn populated() -> ProseState {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(3)).expect("a document is built");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "hello world".to_owned(),
    });
    state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..5),
        key: "b".into(),
        value: None,
    });
    state
}

/// `PROSE-IO-058`, `PROSE-IO-059`: the header names Prose and the
/// document, and the payload is the snapshot the engine exports.
#[test]
fn the_header_names_prose_and_the_payload_is_the_snapshot() {
    let state = populated();
    let bytes = state
        .export_ambre_plaintext(doc_id())
        .expect("the document reads");
    let header = import_ambre_plaintext(&bytes).expect("a Prose container");
    assert_eq!(header.version, AMBRE_VERSION);
    assert_eq!(header.doc_type, DocType::Prose);
    assert_eq!(header.document_id, doc_id());
    assert_eq!(header.payload, bytes.as_bytes()[HEADER_LEN..]);
    assert_eq!(header.payload, state.export_snapshot());
}

/// `PROSE-IO-012`, `PROSE-IO-066`: the file carries the whole document.
/// A bare document fed the payload re-exports the same file. A live state
/// reading it holds the same content, marks included.
#[test]
fn the_round_trip_loses_nothing() {
    let state = populated();
    let bytes = state
        .export_ambre_plaintext(doc_id())
        .expect("the document reads");
    let header = import_ambre_plaintext(&bytes).expect("a Prose container");
    let bare = LoroDoc::new();
    bare.import(header.payload.as_bytes())
        .expect("the payload imports");
    assert_eq!(export_ambre_plaintext(&bare, doc_id()), Some(bytes.clone()));

    let mut restored =
        ProseState::with_peer(ambre_core::PeerId::new(4)).expect("a document is built");
    let (id, _events) = restored
        .import_ambre_plaintext(&bytes)
        .expect("a Prose container");
    assert_eq!(id, doc_id());
    let block = state.root_blocks()[0];
    assert_eq!(restored.root_blocks(), vec![block]);
    assert_eq!(restored.text_of(&block), state.text_of(&block));
    let id = crate::logic::outcome::tree_id(block);
    assert_eq!(
        crate::logic::document::get_block_text(&restored.doc, &id).to_delta(),
        crate::logic::document::get_block_text(&state.doc, &id).to_delta(),
    );
}

/// `PROSE-IO-017`: an export moves no version, so it has nothing to send.
#[test]
fn an_export_changes_nothing() {
    let state = populated();
    let before = state.doc.oplog_vv();
    let _ = state.export_ambre_plaintext(doc_id());
    assert_eq!(state.doc.oplog_vv(), before);
}

/// `PROSE-IO-013`: a Trame file is handed back for re-dispatch, carrying
/// its type, and the document is untouched.
#[test]
fn a_file_of_another_application_is_handed_back() {
    let bytes = write_ambre_plaintext(
        DocType::Trame,
        doc_id(),
        &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(b"not prose".to_vec()),
    );
    let mut state = populated();
    let before = state.doc.oplog_vv();
    let refused = state.import_ambre_plaintext(&bytes);
    assert!(matches!(
        refused,
        Err(DocFileError::WrongDocType {
            found: DocType::Trame
        })
    ));
    assert_eq!(state.doc.oplog_vv(), before);
}

/// A Prose header over bytes the engine refuses is a typed refusal, and
/// the document is untouched.
#[test]
fn a_payload_the_engine_refuses_is_typed() {
    let bytes = write_ambre_plaintext(
        DocType::Prose,
        doc_id(),
        &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(b"not a snapshot".to_vec()),
    );
    let mut state = populated();
    let before = state.doc.oplog_vv();
    assert!(state.import_ambre_plaintext(&bytes).is_err());
    assert_eq!(state.doc.oplog_vv(), before);
}
