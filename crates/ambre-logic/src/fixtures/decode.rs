//! The decode of a state: the summary the manifest records, and the canonical
//! form two states compare by.

use super::{DocState, FixtureShape};

/// Decode a state into the coarse summary the manifest records.
///
/// On the loader side rather than on [`FixtureGen`]. The manifest-integrity
/// check then has something independent to compare against. A generator
/// declaring its own shape would assert only that it agrees with itself.
pub fn shape_of(state: &DocState) -> FixtureShape {
    match state {
        DocState::Trame(s) => s.fixture_shape(),
        DocState::Toile(s) => s.fixture_shape(),
        DocState::Prose(s) => s.fixture_shape(),
    }
}

/// The canonical semantic form of a document: every user-visible value, in a
/// deterministic order, as text.
///
/// **Not** the CRDT. Two documents agreeing on content still differ in op
/// history, peer ids and commit timestamps. No byte or state comparison can
/// express "same document by a different route". The frozen belt of
/// `FIXTURE-019` compares this text, so a failure prints a readable diff rather
/// than a length mismatch.
///
/// **Read-only in meaning, not in bytes.** Reaching a Loro container by name
/// materializes it. Dumping a document can therefore register containers a
/// sparse one never created, and change what its next `export_snapshot` emits.
/// Every engine reseed performs the same lazy materialization, which is why
/// `FIXTURE-013` states the round trip as a fixed point, not byte equality. It harms no consumer here: the drift gate diffs bytes read off
/// disk, never bytes re-exported from a dumped state. It stays a reason not to
/// dump a document and then persist it.
pub fn canonical_dump(state: &DocState) -> String {
    match state {
        DocState::Trame(s) => s.canonical_dump(),
        DocState::Toile(s) => s.canonical_dump(),
        DocState::Prose(s) => s.canonical_dump(),
    }
}
