//! The tests of the version register.

use super::*;
use loro::ExportMode;

fn register(doc: &LoroDoc, version: i64) {
    doc.get_map(FoundationRoot::Meta.as_str())
        .insert(MetaKey::SchemaVersion.as_str(), version)
        .expect("an insert");
    doc.commit();
}

/// A document a build of version 3 opened: its scaffolding, under an identity
/// no session has.
fn document() -> LoroDoc {
    let doc = LoroDoc::new();
    doc.set_peer_id(0x5CAF).expect("a PeerID");
    register(&doc, 3);
    doc
}

/// `doc` moved to `version`, as a migration moves it.
fn migrate(doc: &LoroDoc, version: i64) {
    doc.set_peer_id(migration_identity(doc).get())
        .expect("a PeerID");
    register(doc, version);
}

fn reads(doc: &LoroDoc) -> u32 {
    written(doc).expect("a version").get()
}

/// Whether a session with no registry entry, or one with its own, wrote the
/// register, the version stays the one of the last build.
#[test]
fn a_session_never_sets_the_version_a_document_reads() {
    for registered in [true, false] {
        for forged in [999, 1, -1] {
            let doc = document();
            migrate(&doc, 4);
            doc.set_peer_id(0xBAD).expect("a PeerID");
            if registered {
                doc.get_map(FoundationRoot::Peers.as_str())
                    .insert(PeerKey::of(PeerId::new(0xBAD)).as_str(), 0)
                    .expect("an entry");
            }
            register(&doc, forged);
            assert_eq!(reads(&doc), 4, "registered: {registered}, {forged}");
            // The next build migrates it, and its stamp is the last one.
            migrate(&doc, 5);
            assert_eq!(reads(&doc), 5);
        }
    }
}

/// An editor that names a migration in the registry hides no version.
#[test]
fn an_entry_written_for_another_hides_no_stamp() {
    let doc = document();
    migrate(&doc, 999);
    let stamped = doc.peer_id();
    doc.set_peer_id(0xBAD).expect("a PeerID");
    doc.get_map(FoundationRoot::Peers.as_str())
        .insert(PeerKey::of(PeerId::new(stamped)).as_str(), 0)
        .expect("an entry");
    doc.commit();
    assert_eq!(reads(&doc), 999);
}

/// The version reads the same after a trip through a snapshot.
#[test]
fn a_snapshot_keeps_who_wrote_the_version() {
    let doc = document();
    migrate(&doc, 4);
    doc.set_peer_id(0xBAD).expect("a PeerID");
    register(&doc, 999);
    let copy = LoroDoc::new();
    copy.import(&doc.export(ExportMode::Snapshot).expect("a snapshot"))
        .expect("an import");
    assert_eq!(reads(&copy), 4);
}
