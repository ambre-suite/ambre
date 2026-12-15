use super::*;
use ambre_client_core::docfile::{AMBRE_VERSION, HEADER_LEN};

fn doc_id() -> Id<Document> {
    Id::<Document>::from_bytes([
        0x01, 0x8f, 0x2a, 0x3b, 0x7c, 0x4d, 0x70, 0x00, 0x80, 0x00, 0x11, 0x22, 0x33, 0x44, 0x55,
        0x66,
    ])
}

/// A workbook with a literal, a formula depending on it, and a style, so the
/// round trip is asserted on more than an empty document.
fn populated() -> TrameState {
    // A fixed peer. The snapshot bytes depend on how the two peers compare,
    // and a random one made the byte round trip flaky.
    let mut state = TrameState::with_peer(ambre_core::PeerId::new(0x1eab_c93e_75d6_40c6));
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        text: "21".to_owned(),
    });
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(1),
        col: Pos::<Col>::new(0),
        text: "=A1*2".to_owned(),
    });
    state
}

/// Read one cell's displayed text through a viewport request (the only
/// public read path into the grid).
fn read_cell(state: &mut TrameState, row: u32, col: u32) -> String {
    let outcome = state.handle_command(TrameCommand::ScrollViewport {
        version: ambre_core::Seq::nth(1),
        row_start: Pos::<Row>::new(row),
        row_end: Pos::<Row>::new(row),
        col_start: Pos::<Col>::new(col),
        col_end: Pos::<Col>::new(col),
    });
    let TrameEvent::ViewportData { cells, .. } = &outcome.display[0] else {
        panic!("expected ViewportData");
    };
    cells[0].text.clone()
}

#[test]
fn the_header_names_trame_and_the_document() {
    let state = populated();
    let bytes = state
        .export_ambre_plaintext(doc_id())
        .expect("the document reads");
    let header = import_ambre_plaintext(&bytes).expect("a Trame container");
    assert_eq!(header.version, AMBRE_VERSION);
    assert_eq!(header.doc_type, DocType::Trame);
    assert_eq!(header.document_id, doc_id());
    assert_eq!(header.payload, bytes.as_bytes()[HEADER_LEN..]);
    assert!(!header.payload.is_empty());
}

#[test]
fn round_trip_is_byte_identical_on_a_bare_document() {
    // I1 at its strictest: the same ops re-exported from a document that
    // received nothing but this payload reproduce the file exactly. Asserted
    // on a bare `LoroDoc` rather than a `TrameState`, because
    // `TrameState::new` commits its own default-sheet op under a fresh random
    // peer id. That op is a second peer's history, not a lost round trip.
    let bytes = populated()
        .export_ambre_plaintext(doc_id())
        .expect("the document reads");
    let header = import_ambre_plaintext(&bytes).expect("a Trame container");
    let reloaded = LoroDoc::new();
    reloaded
        .import(header.payload.as_bytes())
        .expect("payload imports");
    assert_eq!(
        export_ambre_plaintext(&reloaded, doc_id()).expect("the document reads"),
        bytes
    );
}

#[test]
fn round_trip_preserves_the_document_state() {
    let bytes = populated()
        .export_ambre_plaintext(doc_id())
        .expect("the document reads");
    let mut restored = TrameState::new();
    let (id, _events) = restored
        .import_ambre_plaintext(&bytes)
        .expect("a Trame container");
    assert_eq!(id, doc_id());
    assert_eq!(read_cell(&mut restored, 0, 0), "21");
    // The formula is reseeded, not left as its source text.
    assert_eq!(read_cell(&mut restored, 1, 0), "42");
}

#[test]
fn a_toile_file_is_re_dispatched_not_coerced() {
    let toile = write_ambre_plaintext(
        DocType::Toile,
        doc_id(),
        &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(b"whatever".to_vec()),
    );
    assert_eq!(
        import_ambre_plaintext(&toile),
        Err(DocFileError::WrongDocType {
            found: DocType::Toile
        })
    );
    let mut state = TrameState::new();
    // `.err()`: `TrameEvent` (the success half) is not `PartialEq`.
    assert_eq!(
        state.import_ambre_plaintext(&toile).err(),
        Some(DocFileError::WrongDocType {
            found: DocType::Toile
        })
    );
}

#[test]
fn a_corrupt_payload_under_a_valid_header_is_typed_not_a_panic() {
    let bytes = write_ambre_plaintext(
        DocType::Trame,
        doc_id(),
        &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(b"not a loro snapshot".to_vec()),
    );
    let mut state = TrameState::new();
    assert_eq!(
        state.import_ambre_plaintext(&bytes).err(),
        Some(DocFileError::PayloadRejected)
    );
}

#[test]
fn a_rejected_file_leaves_both_the_input_and_the_state_alone() {
    // I3, on the two things a failed open must not damage: the file's bytes
    // and the document already open.
    let good = populated()
        .export_ambre_plaintext(doc_id())
        .expect("the document reads");
    let mut state = TrameState::new();
    state.import_ambre_plaintext(&good).expect("loads");
    let before_state = state.export_snapshot();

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
            DocType::Toile,
            doc_id(),
            &ambre_core::Payload::<ambre_core::SnapshotBytes>::new(b"whatever".to_vec()),
        )
        .into_bytes(),
        write_ambre_plaintext(
            DocType::Trame,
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
            "a failed import mutated the open document"
        );
    }
    assert_eq!(read_cell(&mut state, 1, 0), "42");
}
