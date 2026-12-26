use super::*;
use crate::logic::document::values::ElementKind;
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

/// A board of an older `version`: a rectangle and a line, neither holding text, and a
/// note with its body. Each element is keyed by its name.
fn board_of(version: i64) -> Vec<u8> {
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a fixed peer");
    let elements = doc.get_map(Root::Elements.as_str());
    for (key, kind, shape) in [
        (
            "rect",
            ElementKind::Shape(crate::logic::document::values::ShapeKind::Rect),
            Some("rect"),
        ),
        (
            "line",
            ElementKind::Shape(crate::logic::document::values::ShapeKind::Line),
            Some("line"),
        ),
        ("note", ElementKind::Sticky, None),
    ] {
        let em = Fields::<ElementKey>::new(
            elements
                .insert_container(key, loro::LoroMap::new())
                .expect("seed"),
        );
        em.insert(ElementKey::Type, kind.type_tag()).expect("seed");
        if let Some(tag) = shape {
            em.insert(ElementKey::Shape, tag).expect("seed");
        } else {
            em.insert_container(ElementKey::Body, LoroText::new())
                .expect("seed")
                .insert(0, "buy milk")
                .expect("seed");
        }
    }
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), version)
        .expect("stamp");
    doc.commit();
    doc.export(ExportMode::Snapshot).expect("snapshot")
}

/// The body text of the element keyed `name`, when it holds one.
fn text_of(live: &LoroDoc, name: &str) -> Option<LoroText> {
    live.get_map(Root::Elements.as_str())
        .get(name)
        .and_then(|v| v.into_container().ok())
        .and_then(|c| c.into_map().ok())
        .and_then(|em| em.get(ElementKey::Body.as_str()))
        .and_then(|v| v.into_container().ok())
        .and_then(|c| c.into_text().ok())
}

/// `TOILE-309`, `SCHEMA-020`: two peers open one version 2 board through
/// the shipping registry. The step seeds the rectangle's label, and each
/// peer types into it before the two meet. Both words survive, so both
/// peers seeded one text. The line gains no label, and the note keeps
/// its body.
#[test]
fn two_peers_migrating_a_version_2_board_keep_both_label_edits() {
    let bytes = board_of(2);
    let open = |peer: ambre_core::PeerId| {
        let live = LoroDoc::new();
        live.set_peer_id(peer.get()).expect("a peer of its own");
        live.import(
            gate(&bytes.clone().into())
                .expect("version 2 migrates")
                .as_bytes(),
        )
        .expect("imports");
        live
    };
    let (a, b) = (
        open(ambre_core::PeerId::new(1)),
        open(ambre_core::PeerId::new(2)),
    );
    assert_eq!(read_version(&a).expect("a version"), SCHEMA_VERSION);
    let label = |live: &LoroDoc| text_of(live, "rect").expect("the label is a text");
    assert_eq!(label(&a).to_string(), "", "the step writes no words");
    label(&a).insert(0, "Disc").expect("a types");
    a.commit();
    label(&b).insert(0, "overy").expect("b types");
    b.commit();
    a.import(&b.export(ExportMode::all_updates()).expect("b's history"))
        .expect("a merges");
    b.import(&a.export(ExportMode::all_updates()).expect("a's history"))
        .expect("b merges");
    for (peer, live) in [("a", &a), ("b", &b)] {
        let words = label(live).to_string();
        assert!(
            words.contains("Disc") && words.contains("overy") && words.len() == 9,
            "{peer} kept both edits, read {words:?}"
        );
        assert!(text_of(live, "line").is_none(), "a line carries no label");
        assert_eq!(
            text_of(live, "note").map(|t| t.to_string()).as_deref(),
            Some("buy milk"),
            "the note keeps its body"
        );
    }
    assert_eq!(label(&a).to_string(), label(&b).to_string());
    assert_eq!(a.oplog_vv(), b.oplog_vv());
}

/// `TOILE-329`: a version 3 board opens with each body as it was, in one look,
/// and takes a mark from then on.
#[test]
fn a_version_3_board_opens_with_plain_bodies() {
    use crate::logic::document::body_marks;
    let live = LoroDoc::new();
    body_marks::configure(&live);
    live.import(
        gate(&board_of(3).into())
            .expect("version 3 migrates")
            .as_bytes(),
    )
    .expect("imports");
    assert_eq!(read_version(&live).expect("a version"), SCHEMA_VERSION);
    let note = text_of(&live, "note").expect("the note holds its text");
    let mut body = body_marks::read(&note);
    assert_eq!(body, "buy milk".into());
    let milk = ambre_core::index::Span::new(
        ambre_core::index::Pos::from_usize(4),
        ambre_core::index::Pos::from_usize(8),
    );
    body.restyle(milk, |look| look.weight = Some(ambre_core::Weight::Bold));
    body_marks::write(&note, &body).expect("the mark lands");
    assert_eq!(body_marks::read(&note), body);
}

/// `TOILE-367`: a version 4 board opens with each shape and each body as it
/// was, and with no message marked as edited.
#[test]
fn a_version_4_board_opens_as_it_was_drawn() {
    let older = LoroDoc::new();
    older.import(&board_of(4)).expect("the older board");
    let messages = older
        .get_map(Root::Comments.as_str())
        .insert_container("t", loro::LoroMap::new())
        .and_then(|thread| thread.insert_container("messages", loro::LoroMovableList::new()))
        .expect("a message list");
    messages
        .push_container(loro::LoroMap::new())
        .and_then(|message| message.insert("ts", 1_i64))
        .expect("a message");
    older.commit();
    let bytes = older.export(ExportMode::Snapshot).expect("a snapshot");
    let live = LoroDoc::new();
    live.import(gate(&bytes.into()).expect("version 4 migrates").as_bytes())
        .expect("imports");
    assert_eq!(read_version(&live).expect("a version"), SCHEMA_VERSION);
    for root in [Root::Elements, Root::Comments] {
        assert_eq!(
            live.get_map(root.as_str()).get_deep_value(),
            older.get_map(root.as_str()).get_deep_value(),
            "the step rewrites nothing under {}",
            root.as_str()
        );
    }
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

/// The update an editor sends that rewrites the version register of the
/// board `of` to `version`.
fn rewrite_of(of: &ToileState, version: i64) -> ambre_core::Payload<ambre_core::DeltaBytes> {
    let mallory = LoroDoc::new();
    mallory
        .import(of.export_snapshot().as_bytes())
        .expect("the board");
    mallory.set_peer_id(0xBAD).expect("a PeerID");
    let base = mallory.oplog_vv();
    mallory
        .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), version)
        .expect("a rewrite");
    mallory.commit();
    mallory
        .export(ExportMode::updates(&base))
        .expect("an export")
        .into()
}

/// `TOILE-326`, audit `W444`: an editor rewrites the version register to
/// 999. Each peer that imports the delta, or a snapshot of the relay that
/// holds it, keeps the version of its build. Its stored copy then opens,
/// and two peers that hold one history write one repair.
#[test]
fn a_rewritten_version_register_is_held_at_the_version_of_the_build() {
    let alice = ToileState::new();
    let rewrite = rewrite_of(&alice, 999);
    let mut bob = ToileState::new();
    bob.import_snapshot(&alice.export_snapshot())
        .expect("the board");
    let mut carol = ToileState::new();
    carol
        .import_snapshot(&alice.export_snapshot())
        .expect("the board");
    bob.apply_remote(&rewrite);
    carol.apply_remote(&rewrite);
    for peer in [&bob, &carol] {
        assert_eq!(peer.schema_version(), SCHEMA_VERSION);
        assert!(
            gate(&peer.export_snapshot()).is_ok(),
            "the stored copy opens"
        );
    }
    let (held_by_bob, held_by_carol) = (bob.crdt().oplog_vv(), carol.crdt().oplog_vv());
    let repairs = |vv: &loro::VersionVector, own: u64| {
        vv.iter()
            .filter(|(peer, _)| **peer != own && **peer != 0xBAD)
            .count()
    };
    assert_eq!(
        repairs(&held_by_bob, bob.crdt().peer_id()),
        repairs(&held_by_carol, carol.crdt().peer_id())
    );

    // A snapshot of the relay that holds the rewrite takes the same path.
    let relay = LoroDoc::new();
    relay
        .import(alice.export_snapshot().as_bytes())
        .expect("the board");
    relay.import(rewrite.as_bytes()).expect("the rewrite");
    let snapshot: ambre_core::Payload<ambre_core::SnapshotBytes> = relay
        .export(ExportMode::Snapshot)
        .expect("a snapshot")
        .into();
    let mut dave = ToileState::new();
    dave.import_snapshot(&alice.export_snapshot())
        .expect("the board");
    dave.apply_remote_snapshot(&snapshot);
    assert_eq!(dave.schema_version(), SCHEMA_VERSION);
}
