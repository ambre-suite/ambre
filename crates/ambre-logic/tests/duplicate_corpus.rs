//! A copy of every fixture reads as its source (`ambre-spec-duplicate.md`).
#![cfg(feature = "fixtures")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test"
)]

use ambre_core::PeerId;
use ambre_core::id::{Id, User};
use ambre_crdt::replant::Pictures;
use ambre_logic::DocState;
use ambre_logic::copy_task::{Copied, CopyTarget, CopyTask};
use ambre_logic::fixtures::{REGISTRY, canonical_dump, load_fixture};

const COPIER: Id<User> = Id::from_bytes([7; 16]);

/// `dump` with each user id masked, since the copy names its copier.
fn masked(dump: &str) -> String {
    let mut out = String::new();
    let mut rest = dump;
    while let Some(at) = rest.find("user_id") {
        let (head, tail) = rest.split_at(at);
        out.push_str(head);
        out.push_str("user");
        rest = tail.split_once(['}', ',']).map_or("", |(_, rest)| rest);
    }
    out + rest
}

/// `DUP-002`: every construct of every application is in the copy. The dump
/// names each block by its place and holds every value a reader can see.
#[test]
fn a_copy_of_every_fixture_reads_as_its_source() {
    let mut wrong = Vec::new();
    for fixture in REGISTRY {
        let name = fixture.name().expect("a fixture name");
        let (_, source) = load_fixture(&name).expect("a committed fixture");
        let doc_type = source.doc_type();
        // What a reader of the source sees, without what no reader does.
        let signers = source.signers().clone();
        let mut from = DocState::new(doc_type).expect("a document");
        from.import_snapshot(&source.export_snapshot())
            .expect("this build reads the fixture");
        from.clean_for_copy(signers.clone());
        let blank = DocState::new(doc_type).expect("a document");
        let task = CopyTask {
            doc_type,
            source: source.export_snapshot(),
            signers,
            reader: COPIER,
            pictures: Pictures::default(),
            target: Some(CopyTarget {
                peer: PeerId::new(77),
                blank: blank.export_snapshot(),
            }),
        };
        let Some(Copied::Written { snapshot, .. }) = task.run() else {
            panic!("{name:?} is not copied");
        };
        // The client reads a copy as it opens it, from its snapshot.
        let mut opened = DocState::new(doc_type).expect("a document");
        opened.import_snapshot(&snapshot).expect("the copy opens");
        let (read, wrote) = (
            masked(&canonical_dump(&from)),
            masked(&canonical_dump(&opened)),
        );
        if read != wrote {
            let first = read
                .lines()
                .zip(wrote.lines())
                .find(|(a, b)| a != b)
                .map(|(a, b)| format!("\n  source {a:.700}\n  copy   {b:.700}"));
            wrong.push(format!(
                "{:?} {}/{} lines {first:?}",
                name,
                read.lines().count(),
                wrote.lines().count()
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
