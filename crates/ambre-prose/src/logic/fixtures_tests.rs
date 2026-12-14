use crate::message::DocChar;
use ambre_core::FixtureGen;
use ambre_core::index::{Len, Pos};

use super::{ProseFixture, build_styled_document};
use crate::logic::ProseState;
use crate::message::ProseCommand;

#[test]
fn the_shape_counts_the_blocks_and_the_characters() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(7)).expect("a document is built");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "hello".to_owned(),
    });
    let shape = state.fixture_shape();
    assert_eq!(shape.peers, ambre_core::Count::<ambre_core::Peers>::new(1));
    assert_eq!(
        shape.body,
        ambre_core::ShapeBody::Prose {
            blocks: ambre_core::Count::<ambre_core::DocBlocks>::new(1),
            characters: Len::<ambre_core::Char>::new(5)
        }
    );
}

#[test]
fn two_documents_holding_the_same_content_dump_alike() {
    let mut first = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    let mut second =
        ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document is built");
    for state in [&mut first, &mut second] {
        let block = state.root_blocks()[0];
        state.handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: "one route".to_owned(),
        });
    }
    assert_eq!(first.canonical_dump(), second.canonical_dump());
    assert_ne!(first.export_snapshot(), second.export_snapshot());
}

/// Every command the generator sends lands: a refused one would leave a
/// plausible, thinner document behind.
#[test]
fn the_styled_document_builds_every_register() {
    let state =
        build_styled_document(ProseFixture::StyledDocument.seed()).expect("every command lands");
    let dump = state.canonical_dump();
    for needle in [
        "Quarterly report",
        "b=\"\"",
        "i=\"\"",
        "\"Region\"",
        "\"Confidential\"",
        "Against the same quarter last year.",
        "Is this net or gross?",
        "Net.",
    ] {
        assert!(dump.contains(needle), "the dump misses {needle}:\n{dump}");
    }
}

/// `FIXTURE-002`: the generator pins its ids with its peer, so a note and
/// a thread do not move the bytes between two builds.
#[test]
fn the_styled_document_is_byte_identical_twice() {
    let first = ProseFixture::StyledDocument.build();
    assert!(!first.is_empty());
    assert_eq!(first, ProseFixture::StyledDocument.build());
}

/// `FIXTURE-016`: the same content reached from two peers dumps alike,
/// though every block and annotation id differs.
#[test]
fn the_dump_is_blind_to_the_ids_a_route_mints() {
    let first =
        build_styled_document(ambre_core::FixtureSeed::new(11)).expect("every command lands");
    let second =
        build_styled_document(ambre_core::FixtureSeed::new(12)).expect("every command lands");
    assert_eq!(first.canonical_dump(), second.canonical_dump());
    assert_ne!(first.export_snapshot(), second.export_snapshot());
}
