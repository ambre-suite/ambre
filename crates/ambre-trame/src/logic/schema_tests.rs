use super::*;
use crate::TrameState;

/// A filter record holds its column as a [`Uid`], and keeps the bytes it
/// had when the column was the key part string. A column that is no key
/// part refuses the whole record, which the reader reports undecodable.
#[test]
fn a_filter_column_is_a_uid_stored_as_its_key_part() {
    let uid = Uid {
        peer: ambre_core::PeerId::new(1),
        counter: ambre_core::IdCounter::new(1),
    };
    let kind = FilterKind::Values(vec!["v".to_owned()]);
    let typed = postcard::to_allocvec(&FilterRecord {
        col: uid,
        kind: kind.clone(),
    })
    .expect("encodes");
    // The record as it was stored when the column was text.
    #[derive(serde::Serialize)]
    struct TextRecord<'a> {
        col: &'a str,
        kind: FilterKind,
    }
    let key_part = uid.to_key_part();
    let text = postcard::to_allocvec(&TextRecord {
        col: &key_part,
        kind: kind.clone(),
    })
    .expect("encodes");
    assert_eq!(typed, text, "the bytes are the key part's");
    let back: FilterRecord = postcard::from_bytes(&typed).expect("decodes");
    assert_eq!(back.col, uid);
    let stray = postcard::to_allocvec(&TextRecord { col: "c", kind }).expect("encodes");
    assert!(postcard::from_bytes::<FilterRecord>(&stray).is_err());
}

/// A snapshot of a workbook carrying `version` in its register. A `None`
/// version writes no register at all, which is every workbook written
/// before `ARCH P8`.
fn snapshot_at(version: Option<Version<Schema>>) -> Payload<SnapshotBytes> {
    let doc = LoroDoc::new();
    doc.get_map(Root::Sheets.as_str())
        .insert(default_sheet().as_str(), "Sheet1")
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
fn a_new_workbook_carries_the_current_version() {
    assert_eq!(TrameState::new().schema_version(), SCHEMA_VERSION);
}

#[test]
fn a_workbook_at_the_current_version_is_handed_back_untouched() {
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
fn a_workbook_written_before_the_register_migrates_to_the_current_version() {
    let steps = [SchemaMigration {
        from: SCHEMA_VERSION_ABSENT,
        to: SCHEMA_VERSION,
        apply: stamp_step,
    }];
    let bytes = snapshot_at(None);
    let gated = gate_through(&steps, SCHEMA_VERSION, &bytes).expect("version 0 migrates");
    let migrated = LoroDoc::new();
    migrated
        .import(gated.as_bytes())
        .expect("the migrated snapshot imports");
    assert_eq!(
        read_version(&migrated).expect("the migrated register reads"),
        SCHEMA_VERSION
    );
    // The migration stamps and does nothing else: the workbook it carried is
    // still there.
    assert!(
        migrated
            .get_map(Root::Sheets.as_str())
            .get(default_sheet().as_str())
            .is_some(),
        "the migration must not drop what it migrates"
    );
}

/// No build wrote a workbook before version 1, so the registry holds no
/// step and a workbook with no register finds no path.
#[test]
fn a_workbook_written_before_the_register_finds_no_step() {
    assert_eq!(
        gate(&snapshot_at(None)).expect_err("no step leaves version 0"),
        SchemaError::NoMigrationPath {
            from: SCHEMA_VERSION_ABSENT
        }
    );
}

#[test]
fn a_workbook_from_a_newer_client_is_refused_whole() {
    let bytes = snapshot_at(Some(SCHEMA_VERSION.next()));
    assert_eq!(
        gate(&bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION.next(),
            binary: SCHEMA_VERSION,
        }
    );
}

/// `TRAME-306`: a build of version 4 reads no hiding register, so it
/// would show each line a block delete hid. It refuses the workbook whole,
/// and the build of version 5 reads the same bytes with the lines hidden.
#[test]
fn a_version_4_build_refuses_a_workbook_that_hides_lines() {
    let mut st = TrameState::new();
    for row in 0..4u32 {
        st.handle_command(crate::message::TrameCommand::SetCellText {
            row: Pos::<Row>::new(row),
            col: Pos::<Col>::new(0),
            text: row.to_string(),
        });
    }
    st.handle_command(crate::message::TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(2),
        col: Pos::<Col>::new(0),
        corner_row: Pos::<Row>::new(1),
        corner_col: Pos::<Col>::new(0),
        extra: Vec::new(),
        kind: crate::SelectionKind::Cells,
    });
    st.handle_command(crate::message::TrameCommand::DeleteSelectedRows);
    let bytes = st.export_snapshot();
    let hidden = st
        .doc
        .get_map(SheetContainer::of(SheetRoot::LineHidden, &default_sheet()).as_str());
    assert_eq!(hidden.len(), 1, "the delete wrote one register");
    let version_4 = Version::<Schema>::new(4);
    assert_eq!(
        gate_through(&MIGRATIONS[..3], version_4, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_4,
        }
    );
    let mut reader = TrameState::new();
    reader.import_snapshot(&bytes).expect("version 5 reads it");
    assert_eq!(reader.index.row_len(), Len::<Row>::new(2));
}

/// `TRAME-312`: a build of version 6, its registry of five steps, would
/// scroll the frozen rows of a sheet away. It refuses the workbook whole,
/// and the build of version 7 reads the same bytes with the pane.
#[test]
fn a_version_6_build_refuses_a_workbook_that_freezes_a_pane() {
    use crate::message::{FreezeIntent, FrozenPane, TrameCommand};
    let mut st = TrameState::new();
    st.handle_command(TrameCommand::Freeze(FreezeIntent::RowsThroughActive));
    let bytes = st.export_snapshot();
    let version_6 = Version::<Schema>::new(6);
    assert_eq!(
        gate_through(&MIGRATIONS[..5], version_6, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_6,
        }
    );
    let mut reader = TrameState::new();
    reader.import_snapshot(&bytes).expect("version 7 reads it");
    assert_eq!(
        reader.frozen_pane(&default_sheet()),
        FrozenPane {
            rows: Len::<Row>::new(1),
            cols: Len::<Col>::ZERO,
        }
    );
}

/// `TRAME-311`: a workbook of version 6 stores no frozen pane. It opens
/// under version 7 with its cell in place and nothing frozen. The
/// migration writes nothing to the frozen pane map.
#[test]
fn a_version_6_workbook_reads_with_nothing_frozen() {
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a fixed peer");
    let _ = doc
        .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 6_i64);
    doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
        .push("0000000000000001_00000000")
        .expect("a row");
    doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
        .push("0000000000000001_00000001")
        .expect("a column");
    doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
        .insert("0000000000000001_00000000:0000000000000001_00000001", "3.5")
        .expect("a cell");
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 7 migrates a version-6 workbook");
    assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
    assert_eq!(
        reader.frozen_pane(&default_sheet()),
        crate::message::FrozenPane::NONE
    );
    assert!(
        reader
            .doc
            .get_map(SheetContainer::of(SheetRoot::Frozen, &default_sheet()).as_str())
            .is_empty()
    );
    assert_eq!(reader.index.row_len(), Len::<Row>::new(1));
}

/// `TRAME-310`: a build of version 5, its registry of four steps, would
/// print a sheet on A4 whatever setup it stores. It refuses the workbook
/// whole, and the build of version 6 reads the same bytes with the setup.
#[test]
fn a_version_5_build_refuses_a_workbook_that_stores_a_page_setup() {
    use crate::message::{PageOrientation, PageSetupPatch, PaperSize, TrameCommand};
    let mut st = TrameState::new();
    st.handle_command(TrameCommand::SetPageSetup {
        sheet_id: None,
        patch: PageSetupPatch {
            paper: Some(PaperSize::A3),
            orientation: Some(PageOrientation::Landscape),
            margins: None,
        },
    });
    let bytes = st.export_snapshot();
    let version_5 = Version::<Schema>::new(5);
    assert_eq!(
        gate_through(&MIGRATIONS[..4], version_5, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_5,
        }
    );
    let mut reader = TrameState::new();
    reader.import_snapshot(&bytes).expect("version 6 reads it");
    let setup = reader.page_setup(&default_sheet());
    assert_eq!(setup.paper, PaperSize::A3);
    assert_eq!(setup.orientation, PageOrientation::Landscape);
}

/// `TRAME-309`: a workbook of version 5 stores no page setup. It opens
/// under version 6 with its cell in place, on the default format. The
/// migration writes nothing to the page setup map.
#[test]
fn a_version_5_workbook_reads_on_the_default_page_setup() {
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a fixed peer");
    let _ = doc
        .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 5_i64);
    doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
        .push("0000000000000001_00000000")
        .expect("a row");
    doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
        .push("0000000000000001_00000001")
        .expect("a column");
    doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
        .insert("0000000000000001_00000000:0000000000000001_00000001", "3.5")
        .expect("a cell");
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 6 migrates a version-5 workbook");
    assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
    assert_eq!(
        reader.page_setup(&default_sheet()),
        crate::message::PageSetup::default()
    );
    assert!(
        reader
            .doc
            .get_map(SheetContainer::of(SheetRoot::PageSetup, &default_sheet()).as_str())
            .is_empty()
    );
    assert_eq!(reader.index.row_len(), Len::<Row>::new(1));
}

/// `SCHEMA-008` + `SCHEMA-012`: the refusal is the whole document, and the
/// workbook the user was already looking at survives it intact.
#[test]
fn a_workbook_from_a_newer_client_is_refused_and_changes_nothing() {
    let mut st = TrameState::new();
    st.handle_command(crate::message::TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        text: "kept".to_owned(),
    });
    let before = st.export_snapshot();

    let err = st
        .import_snapshot(&snapshot_at(Some(SCHEMA_VERSION.next())))
        .expect_err("refused");

    assert_eq!(
        err,
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION.next(),
            binary: SCHEMA_VERSION,
        }
    );
    assert_eq!(
        st.export_snapshot(),
        before,
        "a refused read must not write the document back"
    );
}

/// `SCHEMA-003`: a style register this build cannot decode unavoidably
/// loses its formatting. The notice reaches the user, who would otherwise
/// read a workbook that looks intact and is not.
#[test]
fn a_register_that_cannot_be_decoded_reaches_the_user() {
    use crate::message::{TrameCommand, TrameEvent};

    // A real styled cell first, so the register sits under the cell key the
    // reseed resolves through its own index. The reseed skips an invented
    // key before it attempts any decode, which would prove nothing.
    let mut source = TrameState::new();
    source.handle_command(TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        corner_row: Pos::<Row>::new(0),
        corner_col: Pos::<Col>::new(0),
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
    source.handle_command(TrameCommand::SetCellStyle {
        patch: crate::StylePatch {
            bold: Some(ambre_core::Weight::Bold),
            ..Default::default()
        },
    });

    // Now overwrite that register with a blob no `StyleRecord` layout can
    // produce: a record written by a client this build does not know.
    let styles = source
        .doc
        .get_map(SheetContainer::of(SheetRoot::CellStyle, &default_sheet()).as_str());
    let LoroValue::Map(entries) = styles.get_value() else {
        panic!("the styled cell wrote a register");
    };
    let key = entries
        .keys()
        .next()
        .expect("one styled cell, one register")
        .clone();
    styles
        .insert(&key, LoroValue::Binary(vec![0xFFu8; 8].into()))
        .expect("overwrite the register");
    source.doc.commit();
    let payload = source.export_snapshot();

    let mut st = TrameState::new();
    let events = st
        .import_snapshot(&payload)
        .expect("the workbook still opens");

    assert!(
        events
            .iter()
            .any(|e| matches!(e, TrameEvent::UndecodableRecords)),
        "an unreadable register must be reported, not skipped in silence"
    );
}

/// The same workbook, written by this build, says nothing -- otherwise the
/// notice is noise and the user learns to ignore it.
#[test]
fn a_workbook_this_build_wrote_raises_no_notice() {
    let payload = TrameState::new().export_snapshot();
    let mut st = TrameState::new();
    let events = st.import_snapshot(&payload).expect("opens");
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, crate::message::TrameEvent::UndecodableRecords))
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
    let bytes = Payload::new(doc.export(ExportMode::Snapshot).expect("snapshot"));
    assert!(matches!(
        gate(&bytes).expect_err("refused"),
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
        gate(&Payload::new(vec![0xFF, 0x00, 0xFF])).expect_err("refused"),
        SchemaError::PayloadRejected
    ));
}

#[test]
fn bytes_the_engine_will_not_read_are_told_apart_from_a_version_refusal() {
    assert_eq!(
        gate(&Payload::new(b"not a loro snapshot".to_vec())).expect_err("rejected"),
        SchemaError::PayloadRejected
    );
}
