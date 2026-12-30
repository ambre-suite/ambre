//! An earlier state, read out of a snapshot.

use super::*;

/// A document of two edits, and the frontier between them.
fn two_edits() -> (Payload<SnapshotBytes>, Payload<FrontierBytes>) {
    let doc = LoroDoc::new();
    let text = doc.get_text("text");
    text.insert(0, "first").expect("the first edit");
    doc.commit();
    let frontier = doc.state_frontiers().encode();
    text.insert(5, " then second").expect("the second edit");
    doc.commit();
    let snapshot = doc.export(ExportMode::Snapshot).expect("a snapshot");
    (Payload::new(snapshot), Payload::new(frontier))
}

/// The document `snapshot` holds, opened anew.
fn opened(snapshot: &Payload<SnapshotBytes>) -> LoroDoc {
    let doc = LoroDoc::new();
    doc.import(snapshot.as_bytes()).expect("the answer opens");
    doc
}

#[test]
fn the_answer_shows_the_document_as_it_was() {
    let (snapshot, frontier) = two_edits();
    let then = read(&snapshot, &frontier).expect("the version reads");
    assert_eq!(opened(&then).get_text("text").to_string(), "first");
}

#[test]
fn a_word_written_since_is_in_no_byte_of_the_answer() {
    let (snapshot, frontier) = two_edits();
    let then = read(&snapshot, &frontier).expect("the version reads");
    let bytes = then.as_bytes();
    assert!(!bytes.windows(6).any(|at| at == b"second"));
}

#[test]
fn a_version_of_operations_this_device_never_received_is_refused() {
    let (snapshot, _) = two_edits();
    let (_, foreign) = two_edits();
    assert_eq!(read(&snapshot, &foreign), Err(FileRefusal::PartMissing));
}

#[test]
fn bytes_that_name_no_frontier_are_refused() {
    let (snapshot, _) = two_edits();
    let broken = Payload::new(vec![0xff; 9]);
    assert_eq!(read(&snapshot, &broken), Err(FileRefusal::Request));
    let (_, frontier) = two_edits();
    assert_eq!(
        read(&Payload::new(vec![1, 2, 3]), &frontier),
        Err(FileRefusal::Malformed)
    );
}

/// The document the test of the built module reads (`loader.rs`), at the
/// frontier between its two edits. This engine reads it the same way.
#[test]
fn the_fixture_of_the_built_module_is_two_edits() {
    let snapshot = Payload::new(include_bytes!("fixtures/two_edits.loro").to_vec());
    let frontier = Payload::new(include_bytes!("fixtures/two_edits_first.frontier").to_vec());
    assert_eq!(
        opened(&snapshot).get_text("text").to_string(),
        "first then second"
    );
    let answer = read(&snapshot, &frontier).expect("the state of the first edit");
    assert_eq!(opened(&answer).get_text("text").to_string(), "first");
}
