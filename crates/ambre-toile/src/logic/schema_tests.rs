use super::*;
use crate::logic::model::ElementKind;
use crate::logic::state::{BoardKey, ElementKey, Fields, Root, ToileState, entry, root_map};
use ambre_core::id::{Element, Id};
use loro::LoroText;

/// A snapshot of a board carrying `version` in its register. A `None`
/// version writes no register at all, which is every board written before
/// `ARCH P8`.
fn snapshot_at(version: Option<Version<Schema>>) -> Vec<u8> {
    let doc = LoroDoc::new();
    crate::logic::state::board(&doc)
        .insert(BoardKey::BgColor, 0i64)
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
    doc.export(ExportMode::Snapshot).expect("snapshot")
}

#[test]
fn a_new_board_carries_the_current_version() {
    let state = ToileState::new();
    assert_eq!(state.schema_version(), SCHEMA_VERSION);
}

#[test]
fn a_board_at_the_current_version_is_handed_back_untouched() {
    let bytes = snapshot_at(Some(SCHEMA_VERSION));
    let snapshot = ambre_core::Payload::<ambre_core::SnapshotBytes>::new(bytes.clone());
    let gated = gate(&snapshot).expect("current");
    assert!(matches!(gated, Cow::Borrowed(_)));
    assert_eq!(&*gated, &bytes[..]);
}

/// The `0 -> 1` step a test registry holds: it stamps the number and
/// changes nothing else.
fn stamp_step(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

#[test]
fn a_board_written_before_the_register_migrates_to_the_current_version() {
    let steps = [SchemaMigration {
        from: SCHEMA_VERSION_ABSENT,
        to: SCHEMA_VERSION,
        apply: stamp_step,
    }];
    let bytes = snapshot_at(None);
    let snapshot = ambre_core::Payload::<ambre_core::SnapshotBytes>::new(bytes.clone());
    let gated = gate_through(&steps, &snapshot).expect("version 0 migrates");
    let migrated = LoroDoc::new();
    migrated
        .import(gated.as_bytes())
        .expect("the migrated snapshot imports");
    assert_eq!(
        read_version(&migrated).expect("the migrated register reads"),
        SCHEMA_VERSION
    );
    // The migration stamps and does nothing else: the board it carried is
    // still there.
    assert!(
        crate::logic::state::board(&migrated).contains(BoardKey::BgColor),
        "the migration must not drop what it migrates"
    );
}

/// No build wrote a board before version 1, so the registry holds no step
/// and a board with no register finds no path.
#[test]
fn a_board_written_before_the_register_finds_no_step() {
    let snapshot = ambre_core::Payload::<ambre_core::SnapshotBytes>::new(snapshot_at(None));
    assert_eq!(
        gate(&snapshot).expect_err("no step leaves version 0"),
        SchemaError::NoMigrationPath {
            from: SCHEMA_VERSION_ABSENT
        }
    );
}

/// The `0 -> 1` step of the `SCHEMA-020` test: each string body becomes a
/// text container, which every peer mints under one map key. Sorted, so
/// every peer mints each text at the same identifier.
fn body_text_step(doc: &LoroDoc) -> Result<(), String> {
    let root = root_map(doc, Root::Elements);
    let LoroValue::Map(entries) = root.get_value() else {
        return Ok(());
    };
    let mut ids: Vec<&String> = entries.keys().collect();
    ids.sort();
    for id in ids {
        let Some(map) = entry::<ElementKey>(doc, &Id::<Element>::from_text(id.clone())) else {
            continue;
        };
        let Some(LoroValue::String(body)) = map.value(ElementKey::Body) else {
            continue;
        };
        let text = map
            .insert_container(ElementKey::Body, LoroText::new())
            .map_err(|e| e.to_string())?;
        text.insert(0, &body).map_err(|e| e.to_string())?;
    }
    stamp(doc);
    doc.commit();
    Ok(())
}

/// `SCHEMA-020`: two peers open one version 0 board, and each migrates its
/// own copy through a step that mints a text per body. Each then types into
/// the same body before the two meet. Both edits survive, because both
/// peers minted the same text, not two rivals.
#[test]
fn two_peers_migrating_one_board_keep_both_edits() {
    let doc = LoroDoc::new();
    let elements = doc.get_map(Root::Elements.as_str());
    for i in 0..24 {
        let em = Fields::<ElementKey>::new(
            elements
                .insert_container(&format!("e{i}"), loro::LoroMap::new())
                .expect("seed"),
        );
        em.insert(ElementKey::Type, ElementKind::Sticky.type_tag())
            .expect("seed");
        em.insert(ElementKey::Body, "buy milk")
            .expect("the layout before the text");
    }
    doc.commit();
    let bytes = doc.export(ExportMode::Snapshot).expect("snapshot");

    let steps = [SchemaMigration {
        from: SCHEMA_VERSION_ABSENT,
        to: SCHEMA_VERSION,
        apply: body_text_step,
    }];
    let open = |peer: ambre_core::PeerId| {
        let live = LoroDoc::new();
        live.set_peer_id(peer.get()).expect("a peer of its own");
        live.import(
            gate_through(&steps, &bytes.clone().into())
                .expect("version 0 migrates")
                .as_bytes(),
        )
        .expect("imports");
        live
    };
    let body = |live: &LoroDoc| {
        live.get_map(Root::Elements.as_str())
            .get("e7")
            .and_then(|v| v.into_container().ok())
            .and_then(|c| c.into_map().ok())
            .and_then(|em| em.get(ElementKey::Body.as_str()))
            .and_then(|v| v.into_container().ok())
            .and_then(|c| c.into_text().ok())
            .expect("the body is a text")
    };
    let (a, b) = (
        open(ambre_core::PeerId::new(1)),
        open(ambre_core::PeerId::new(2)),
    );
    body(&a).insert(0, "now ").expect("a types");
    a.commit();
    body(&b).insert(8, " and eggs").expect("b types");
    b.commit();
    a.import(&b.export(ExportMode::all_updates()).expect("b's history"))
        .expect("a merges");
    b.import(&a.export(ExportMode::all_updates()).expect("a's history"))
        .expect("b merges");

    for (peer, live) in [("a", &a), ("b", &b)] {
        assert_eq!(
            body(live).to_string(),
            "now buy milk and eggs",
            "{peer} kept both edits"
        );
    }
    assert_eq!(a.oplog_vv(), b.oplog_vv());
}

#[test]
fn a_board_from_a_newer_client_is_refused_whole() {
    let bytes = snapshot_at(Some(SCHEMA_VERSION.next()));
    let err = gate(&bytes.clone().into()).expect_err("refused");
    assert_eq!(
        err,
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION.next(),
            binary: SCHEMA_VERSION,
        }
    );
}

/// `SCHEMA-013`: the gate must not treat a register holding something other
/// than a version as no register at all, which would read as version 0.
#[test]
fn a_register_holding_something_other_than_a_version_is_refused() {
    let doc = LoroDoc::new();
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), "two")
        .expect("a register a newer client might have written");
    doc.commit();
    let bytes = doc.export(ExportMode::Snapshot).expect("snapshot");
    assert!(matches!(
        gate(&bytes.clone().into()).expect_err("refused"),
        SchemaError::VersionUnreadable { .. }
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
        gate(&vec![0xFF, 0x00, 0xFF].into()).expect_err("refused"),
        SchemaError::PayloadRejected
    ));
}
