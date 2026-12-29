use super::*;
use crate::logic::ProseState;
use crate::message::DocChar;
use crate::message::ProseCommand;
use ambre_core::index::Pos;
use ambre_core::schema::SCHEMA_VERSION_ABSENT;

/// A snapshot carrying `version` in its register. A `None` version writes no
/// register at all.
fn snapshot_at(version: Option<Version<Schema>>) -> Payload<SnapshotBytes> {
    let doc = LoroDoc::new();
    crate::logic::document::meta(&doc)
        .insert(crate::logic::document::MetaKey::Locale, "")
        .expect("seed");
    if let Some(v) = version {
        doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
            .insert(
                ambre_core::schema::MetaKey::SchemaVersion.as_str(),
                i64::from(v.get()),
            )
            .expect("stamp");
    }
    doc.commit();
    Payload::new(doc.export(ExportMode::Snapshot).expect("snapshot"))
}

#[test]
fn a_new_document_carries_the_current_version() {
    let state = ProseState::new().expect("a document is built");
    assert_eq!(state.schema_version(), SCHEMA_VERSION);
}

#[test]
fn a_document_at_the_current_version_is_handed_back_untouched() {
    let bytes = snapshot_at(Some(SCHEMA_VERSION));
    let gated = gate(&bytes).expect("current");
    assert!(matches!(gated, Cow::Borrowed(_)));
    assert_eq!(&*gated, &bytes);
}

/// The `0 -> 1` step a test registry holds: it stamps the number and
/// changes nothing else.
fn stamp_step(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

#[test]
fn a_document_written_before_the_register_migrates_to_the_current_version() {
    let steps = [SchemaMigration {
        from: SCHEMA_VERSION_ABSENT,
        to: SCHEMA_VERSION,
        apply: stamp_step,
    }];
    let bytes = snapshot_at(None);
    let gated = gate_through(&steps, &bytes).expect("version 0 migrates");
    let migrated = LoroDoc::new();
    migrated
        .import(gated.as_bytes())
        .expect("the migrated snapshot imports");
    assert_eq!(
        read_version(&migrated).expect("the migrated register reads"),
        SCHEMA_VERSION
    );
}

/// No build wrote a document before version 1, so the registry holds no
/// step and a document with no register finds no path.
#[test]
fn a_document_written_before_the_register_finds_no_step() {
    assert_eq!(
        gate(&snapshot_at(None)).expect_err("no step leaves version 0"),
        SchemaError::NoMigrationPath {
            from: SCHEMA_VERSION_ABSENT
        }
    );
}

#[test]
fn a_document_a_newer_client_wrote_is_refused_whole() {
    let bytes = snapshot_at(Some(SCHEMA_VERSION.next()));
    assert!(matches!(
        gate(&bytes),
        Err(SchemaError::DocumentTooNew { .. })
    ));
}

/// The refusal is free: the gate reads the payload in a scratch document,
/// so the live one is never written on the refusing path (`SCHEMA-012`).
/// The whole snapshot is compared, not a block count, because a write that
/// left the block set alone would still be a write.
#[test]
fn a_document_from_a_newer_client_is_refused_and_changes_nothing() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    let root = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: root,
        pos: Pos::<DocChar>::ZERO,
        text: "kept".to_owned(),
    });
    let before = state.export_snapshot();

    let err = state
        .import_snapshot(&snapshot_at(Some(SCHEMA_VERSION.next())))
        .expect_err("a newer document is refused");

    assert_eq!(
        err,
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION.next(),
            binary: SCHEMA_VERSION,
        }
    );
    assert_eq!(
        state.export_snapshot(),
        before,
        "a refused read must not write the document back"
    );
}

/// The styled document as the oldest build the corpus keeps wrote it. The
/// retention cap holds three frozen versions, so this one is version 6. It
/// holds no table look, and its styles say nothing of a deletion.
const OLDEST: &[u8] =
    include_bytes!("../../../../../fixtures/frozen/prose/styled_document@v1-s6.ambre");

/// The same generator, run by this build.
const CURRENT: &[u8] =
    include_bytes!("../../../../../fixtures/current/prose/styled_document.ambre");

/// A document opened from a container file, under a pinned peer.
fn opened(file: &[u8], peer: u64) -> ProseState {
    let mut state =
        ProseState::with_peer(ambre_core::PeerId::new(peer)).expect("a document is built");
    state
        .import_ambre_plaintext(&Payload::new(file.to_vec()))
        .expect("the file opens");
    state
}

/// The runs of every root block, in document order.
fn every_run(
    state: &ProseState,
) -> Vec<Vec<(String, crate::logic::document::style::ResolvedStyle)>> {
    state
        .root_blocks()
        .iter()
        .map(|id| state.resolved_runs(id))
        .collect()
}

/// An older document opens under this version. Every block resolves as
/// this build resolves the same commands, so no heading moves to another
/// font (`PROSE-146`).
#[test]
fn an_older_document_opens_with_every_block_resolved_as_before() {
    let old = opened(OLDEST, 1);
    assert_eq!(old.schema_version(), SCHEMA_VERSION);
    assert_eq!(old.defaults().heading_font_family, None);
    let runs = every_run(&old);
    assert_eq!(runs, every_run(&opened(CURRENT, 1)));
    let headings: Vec<_> = old
        .root_blocks()
        .into_iter()
        .filter(|id| old.block_type_of(id) == Some(crate::message::BlockType::Heading))
        .collect();
    assert!(!headings.is_empty(), "the fixture holds a heading");
    for id in headings {
        for (_, style) in old.resolved_runs(&id) {
            assert_eq!(style.font_family, Some(old.defaults().font_family));
        }
    }
}

/// Two peers open one older document, and each migrates it and types.
/// Both edits survive with equal version vectors, so the step wrote one set
/// of operations, not two rivals (`SCHEMA-020`).
#[test]
fn two_peers_migrating_an_older_document_keep_both_edits() {
    let (mut alice, mut bob) = (opened(OLDEST, 1), opened(OLDEST, 2));
    let first = alice.root_blocks()[0];
    assert_eq!(bob.root_blocks()[0], first);
    let write = |state: &mut ProseState, text: &str| {
        state
            .handle_command(ProseCommand::InsertText {
                block_id: first,
                pos: Pos::<DocChar>::ZERO,
                text: text.to_owned(),
            })
            .update
            .expect("a delta")
    };
    let from_alice = write(&mut alice, "A");
    let from_bob = write(&mut bob, "B");
    bob.apply_remote(&from_alice);
    alice.apply_remote(&from_bob);
    assert_eq!(alice.document().oplog_vv(), bob.document().oplog_vv());
    let text = alice.text_of(&first).expect("a text");
    assert_eq!(bob.text_of(&first).as_ref(), Some(&text));
    assert!(text.contains('A') && text.contains('B'), "{text}");
    assert_eq!(alice.schema_version(), SCHEMA_VERSION);
}

#[test]
fn a_register_this_build_cannot_read_is_refused() {
    let doc = LoroDoc::new();
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), "one")
        .expect("a string register");
    doc.commit();
    let bytes = Payload::new(doc.export(ExportMode::Snapshot).expect("snapshot"));
    assert!(matches!(
        gate(&bytes),
        Err(SchemaError::VersionUnreadable { .. })
    ));
}

/// The engine's refusal comes first, before the register is read. The order
/// is the rule (`SCHEMA-014`). A payload read after a failed import shows an
/// absent register, which reads as version 0, which the verdict calls
/// `Older`. The migration path opens, and bytes the engine just refused are
/// carried forward and opened. A register that is present and unreadable
/// opens the same back door, and its own test closes it.
#[test]
fn bytes_the_crdt_engine_refuses_never_reach_the_version_check() {
    assert!(matches!(
        gate(&Payload::new(vec![0xFF, 0x00, 0xFF])),
        Err(SchemaError::PayloadRejected)
    ));
}

/// `PROSE-153`: a document of an older version opens with no tab stop on
/// any block. Each tab so lays out at the default stops, as it did.
#[test]
fn an_older_document_opens_with_no_tab_stop_on_any_block() {
    let old = opened(OLDEST, 1);
    assert_eq!(old.schema_version(), SCHEMA_VERSION);
    let blocks = old.root_blocks();
    assert!(!blocks.is_empty());
    for id in blocks {
        assert!(old.tab_stops_of(&id).is_empty());
    }
}

/// `PROSE-161`: a document of an older version opens with no character
/// style on any run. Each run so takes the marks of its paragraph style
/// alone, as it did.
#[test]
fn an_older_document_opens_with_no_character_style_on_any_run() {
    let old = opened(OLDEST, 1);
    assert_eq!(old.schema_version(), SCHEMA_VERSION);
    let blocks = old.root_blocks();
    assert!(!blocks.is_empty());
    let style = crate::message::mark::MarkRoot::CharStyle.as_str();
    for id in blocks {
        let text =
            crate::logic::document::get_block_text(&old.doc, &crate::logic::outcome::tree_id(id));
        for delta in text.to_delta() {
            if let loro::TextDelta::Insert { attributes, .. } = delta {
                assert!(attributes.is_none_or(|marks| !marks.contains_key(style)));
            }
        }
    }
}

/// `PROSE-173`: a document of an older version opens with no drop cap on
/// any block. Each first letter so draws as the text around it, as it did.
#[test]
fn an_older_document_opens_with_no_drop_cap_on_any_block() {
    let old = opened(OLDEST, 1);
    assert_eq!(old.schema_version(), SCHEMA_VERSION);
    let blocks = old.root_blocks();
    assert!(!blocks.is_empty());
    for id in blocks {
        assert_eq!(old.drop_cap_of(&id), None);
    }
}

/// `PROSE-STYLE-080`: a style a version 7 build wrote opens under this
/// version live, with no next style and no numbering. A split so keeps the
/// version 7 rule, and its paragraphs take no list.
#[test]
fn a_version_7_style_opens_live_with_no_next_style_and_no_numbering() {
    let doc = LoroDoc::new();
    let style = doc
        .get_map(crate::logic::document::Root::Styles.as_str())
        .insert_container("u:lead", loro::LoroMap::new())
        .expect("a style");
    style.insert("n", "Lead").expect("a name");
    style.insert("p", "body").expect("a parent");
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 7_i64)
        .expect("stamp");
    doc.commit();
    let bytes = Payload::new(doc.export(ExportMode::Snapshot).expect("snapshot"));
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document");
    state
        .import_snapshot(&bytes)
        .expect("a version 7 document opens");
    assert_eq!(state.schema_version(), SCHEMA_VERSION);
    let sheet = crate::logic::document::sheet::read_sheet(&state.doc, &state.roots);
    let lead = sheet
        .get(&crate::message::StyleId::new("u:lead".to_owned()))
        .expect("the style reads");
    assert!(!lead.is_deleted());
    assert_eq!(lead.next, None);
    assert_eq!(lead.numbering, None);
}

/// `SCHEMA-007` on the path of the relay: an older document, merged into the
/// page this build opened, shows its own paragraphs alone.
#[test]
fn an_older_document_the_relay_serves_brings_its_paragraphs_alone() {
    let file = crate::logic::docfile::import_ambre_plaintext(&Payload::new(OLDEST.to_vec()));
    let served = file.expect("the file reads").payload;
    let mut from_store = ProseState::new().expect("a document is built");
    from_store
        .import_snapshot(&served)
        .expect("the local copy migrates");
    let mut from_relay = ProseState::new().expect("a document is built");
    from_relay
        .apply_served_snapshot(&served)
        .expect("the relay's snapshot migrates");
    assert_eq!(from_relay.schema_version(), SCHEMA_VERSION);
    assert_eq!(from_relay.root_blocks(), from_store.root_blocks());
}
