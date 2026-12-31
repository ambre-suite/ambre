use super::*;
use crate::TrameState;
use ambre_core::schema::SCHEMA_VERSION_ABSENT;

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
        st.enter_text(Pos::<Row>::new(row), Pos::<Col>::new(0), row.to_string());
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

/// The cell A1 as the grid receives it.
fn first_cell(state: &mut TrameState) -> crate::DisplayCell {
    let out = state.handle_command(crate::message::TrameCommand::ScrollViewport {
        version: ambre_core::Seq::nth(1),
        row_start: Pos::<Row>::new(0),
        row_end: Pos::<Row>::new(0),
        col_start: Pos::<Col>::new(0),
        col_end: Pos::<Col>::new(0),
    });
    out.display
        .into_iter()
        .find_map(|e| match e {
            crate::TrameEvent::ViewportData { cells, .. } => cells.into_iter().next(),
            _ => None,
        })
        .expect("A1 is materialized")
}

/// `TRAME-325`: a build of version 7, its registry of six steps, cannot
/// decode a clipped style. It refuses the workbook whole, and the build of
/// version 8 reads the same bytes with the clip.
#[test]
fn a_version_7_build_refuses_a_workbook_that_clips() {
    use crate::message::{StylePatch, TrameCommand, Wrapping};
    let mut st = TrameState::new();
    st.enter_text(Pos::<Row>::new(0), Pos::<Col>::new(0), "a label".to_owned());
    st.handle_command(TrameCommand::SetCellStyle {
        patch: StylePatch {
            wrap: Some(Wrapping::Clip),
            ..StylePatch::default()
        },
    });
    let bytes = st.export_snapshot();
    let version_7 = Version::<Schema>::new(7);
    assert_eq!(
        gate_through(&MIGRATIONS[..6], version_7, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_7,
        }
    );
    let mut reader = TrameState::new();
    reader.import_snapshot(&bytes).expect("version 8 reads it");
    assert_eq!(first_cell(&mut reader).wrap, Wrapping::Clip);
}

/// `TRAME-335`: a build of version 9, its registry of eight steps, would
/// drop the grouping of a style. It refuses the workbook whole, and the
/// build of version 10 reads the same bytes with the grouping.
#[test]
fn a_version_9_build_refuses_a_workbook_that_groups() {
    use crate::message::{CellFormat, Grouping, StylePatch, TrameCommand};
    let mut st = TrameState::new();
    st.enter_text(Pos::<Row>::new(0), Pos::<Col>::new(0), "1234.5".to_owned());
    st.handle_command(TrameCommand::SetCellStyle {
        patch: StylePatch {
            format: Some(CellFormat::Number),
            grouping: Some(Grouping::Grouped),
            ..StylePatch::default()
        },
    });
    let bytes = st.export_snapshot();
    let version_9 = Version::<Schema>::new(9);
    assert_eq!(
        gate_through(&MIGRATIONS[..8], version_9, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_9,
        }
    );
    let mut reader = TrameState::new();
    reader.import_snapshot(&bytes).expect("version 10 reads it");
    let style = reader.styles.values().next().expect("one styled cell");
    assert_eq!(style.grouping, Some(Grouping::Grouped));
}

/// `TRAME-340`: a build of version 10 would show the currency of the locale
/// on a cell that keeps another. It refuses the workbook whole, and the
/// build of version 11 reads the same bytes with the code.
#[test]
fn a_version_10_build_refuses_a_workbook_that_keeps_a_currency() {
    use crate::message::{CellFormat, StylePatch, TrameCommand};
    let mut st = TrameState::new();
    st.enter_text(Pos::<Row>::new(0), Pos::<Col>::new(0), "1234.5".to_owned());
    st.handle_command(TrameCommand::SetCellStyle {
        patch: StylePatch {
            format: Some(CellFormat::Currency),
            ..StylePatch::default()
        },
    });
    let bytes = st.export_snapshot();
    let version_10 = Version::<Schema>::new(10);
    assert_eq!(
        gate_through(&MIGRATIONS[..9], version_10, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_10,
        }
    );
    let mut reader = TrameState::new();
    reader.import_snapshot(&bytes).expect("version 11 reads it");
    let style = reader.styles.values().next().expect("one styled cell");
    assert_eq!(style.currency.as_ref().map(|c| c.as_str()), Some("EUR"));
}

/// `TRAME-339`: a version-10 style record holds no currency byte. It opens
/// under version 11 with every field in place and no code, so a currency
/// cell shows the currency of the workbook's locale.
#[test]
fn a_version_10_record_reads_with_no_currency_code() {
    use crate::message::{CellFormat, CellStyle};
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a fixed peer");
    let meta = doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str());
    let _ = meta.insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 10_i64);
    let _ = meta.insert(ambre_core::schema::MetaKey::Locale.as_str(), "en-GB");
    let row = "0000000000000001_00000000";
    let cols = ["0000000000000001_00000001", "0000000000000001_00000002"];
    doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
        .push(row)
        .expect("a row");
    for (col, family) in cols.iter().zip([CellFormat::Currency, CellFormat::Number]) {
        doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
            .push(*col)
            .expect("a column");
        doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
            .insert(&format!("{row}:{col}"), "1234.5")
            .expect("a cell");
        // A version-10 record: the version-11 bytes of a style with no
        // currency, less the one byte of that absent currency.
        let mut bytes = postcard::to_allocvec(&crate::logic::styles::StyleRecord {
            style: CellStyle {
                format: family,
                ..CellStyle::default()
            },
            ..crate::logic::styles::StyleRecord::default()
        })
        .expect("encodes");
        assert_eq!(bytes.pop(), Some(0));
        doc.get_map(SheetContainer::of(SheetRoot::CellStyle, &default_sheet()).as_str())
            .insert(&format!("{row}:{col}"), bytes)
            .expect("a style");
    }
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 11 migrates a version-10 workbook");
    assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
    let kept: Vec<_> = reader
        .styles
        .values()
        .map(|s| {
            (
                s.format.clone(),
                s.currency.as_ref().map(|c| c.as_str().to_owned()),
            )
        })
        .collect();
    assert_eq!(kept.len(), 2, "both records decode");
    assert!(kept.contains(&(CellFormat::Currency, None)));
    assert!(kept.contains(&(CellFormat::Number, None)));
    assert_eq!(first_cell(&mut reader).text, "\u{a3}1,234.50");
}

/// `TRAME-334`: a version-9 style record holds no grouping byte. It opens
/// under version 10 with every field in place and no grouping. A
/// currency still groups and a number still does not, as version 9 drew
/// them.
#[test]
fn a_version_9_workbook_reads_its_styles_unchanged() {
    use crate::message::{CellFormat, CellStyle, Grouping, TrameCommand};
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a fixed peer");
    let _ = doc
        .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 9_i64);
    let row = "0000000000000001_00000000";
    let cols = ["0000000000000001_00000001", "0000000000000001_00000002"];
    doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
        .push(row)
        .expect("a row");
    for (col, family) in cols.iter().zip([CellFormat::Currency, CellFormat::Number]) {
        doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
            .push(*col)
            .expect("a column");
        doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
            .insert(&format!("{row}:{col}"), "1234.5")
            .expect("a cell");
        // A version-9 record: the version-11 bytes of a style with no
        // grouping and no currency, less the two bytes of those absent fields.
        let mut bytes = postcard::to_allocvec(&crate::logic::styles::StyleRecord {
            bold: ambre_core::Weight::Bold,
            italic: ambre_core::Slant::Upright,
            style: CellStyle {
                format: family,
                decimals: ambre_core::Bounded::new(1),
                ..CellStyle::default()
            },
        })
        .expect("encodes");
        assert_eq!(bytes.pop(), Some(0));
        assert_eq!(bytes.pop(), Some(0));
        doc.get_map(SheetContainer::of(SheetRoot::CellStyle, &default_sheet()).as_str())
            .insert(&format!("{row}:{col}"), bytes)
            .expect("a style");
    }
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 10 migrates a version-9 workbook");
    assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
    assert_eq!(reader.styles.len(), 2, "both records decode");
    assert!(reader.styles.values().all(|s| s.grouping.is_none()));
    let shown: Vec<_> = reader
        .styles
        .values()
        .map(|s| (s.format.clone(), s.shown_grouping()))
        .collect();
    assert!(shown.contains(&(CellFormat::Currency, Some(Grouping::Grouped))));
    assert!(shown.contains(&(CellFormat::Number, Some(Grouping::Ungrouped))));
    assert_eq!(reader.bold.len(), 2);
    reader.handle_command(TrameCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse("en").expect("a tag"),
    });
    assert_eq!(first_cell(&mut reader).text, "\u{20ac}1,234.5");
}

/// `TRAME-328`: a cell of a version-8 workbook that stores no style
/// opens under version 9 in the middle, as version 8 drew it. A cell set
/// to the bottom there stores its bottom and keeps it across a reload. A
/// new workbook writes no defaults, so its cell sits at the bottom.
#[test]
fn a_version_8_workbook_keeps_its_unstyled_cells_in_the_middle() {
    use crate::message::{CellVAlign, StylePatch, TrameCommand};
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a fixed peer");
    let _ = doc
        .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 8_i64);
    let row = "0000000000000001_00000000";
    let col = "0000000000000001_00000001";
    doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
        .push(row)
        .expect("a row");
    doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
        .push(col)
        .expect("a column");
    doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
        .insert(&format!("{row}:{col}"), "a label")
        .expect("a cell");
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 9 migrates a version-8 workbook");
    assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
    assert_eq!(first_cell(&mut reader).v_align, CellVAlign::Middle);
    // The bottom is no default in this workbook, so it is stored.
    reader.handle_command(TrameCommand::SetCellStyle {
        patch: StylePatch {
            v_align: Some(CellVAlign::Bottom),
            ..StylePatch::default()
        },
    });
    let mut again = TrameState::new();
    again
        .import_snapshot(&reader.export_snapshot())
        .expect("the same version reads it");
    assert_eq!(first_cell(&mut again).v_align, CellVAlign::Bottom);
    assert_eq!(
        first_cell(&mut TrameState::new()).v_align,
        CellVAlign::Bottom
    );
}

/// `TRAME-324`: a workbook of version 7 stores a wrapped style in the byte
/// of the two-way word break. It opens under version 8 with the cell
/// still wrapped, and the migration writes nothing to the style map.
#[test]
fn a_version_7_workbook_reads_its_wraps_unchanged() {
    use crate::message::{CellStyle, Wrapping};
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a fixed peer");
    let _ = doc
        .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 7_i64);
    let row = "0000000000000001_00000000";
    let col = "0000000000000001_00000001";
    doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
        .push(row)
        .expect("a row");
    doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
        .push(col)
        .expect("a column");
    doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
        .insert(&format!("{row}:{col}"), "a label")
        .expect("a cell");
    // A wrapped style as a version-7 build stores it: the wrap keeps the
    // byte of the word break flag (`TRAME-317`).
    let bytes = postcard::to_allocvec(&crate::logic::styles::StyleRecord {
        bold: ambre_core::Weight::Regular,
        italic: ambre_core::Slant::Upright,
        style: CellStyle {
            wrap: Wrapping::Wrap,
            ..CellStyle::default()
        },
    })
    .expect("encodes");
    let styles = doc.get_map(SheetContainer::of(SheetRoot::CellStyle, &default_sheet()).as_str());
    styles
        .insert(&format!("{row}:{col}"), bytes.clone())
        .expect("a style");
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 8 migrates a version-7 workbook");
    assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
    assert_eq!(first_cell(&mut reader).wrap, Wrapping::Wrap);
    let stored = reader
        .doc
        .get_map(SheetContainer::of(SheetRoot::CellStyle, &default_sheet()).as_str())
        .get(&format!("{row}:{col}"))
        .and_then(|v| v.into_value().ok());
    assert_eq!(stored, Some(LoroValue::Binary(bytes.into())));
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
    st.enter_text(Pos::<Row>::new(0), Pos::<Col>::new(0), "kept".to_owned());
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

/// `TRAME-IO-110`: a text of a version-11 workbook that opens with an
/// apostrophe shows it under version 12 too. The step writes the quote prefix
/// before it.
#[test]
fn a_version_11_text_keeps_its_apostrophe() {
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a fixed peer");
    let _ = doc
        .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 11_i64);
    let _ = doc
        .get_map(Root::Sheets.as_str())
        .insert(default_sheet().as_str(), "Sheet1");
    let row = "0000000000000001_00000000";
    let col = "0000000000000001_00000001";
    doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
        .push(row)
        .expect("a row");
    doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
        .push(col)
        .expect("a column");
    doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
        .insert(&format!("{row}:{col}"), "'quoted")
        .expect("a cell");
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 12 migrates a version-11 workbook");
    assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
    assert_eq!(first_cell(&mut reader).text, "'quoted");
}

/// `TRAME-343`: a sheet id a peer wrote with `/`, `\0` or `%` names a root Loro takes:
/// non-empty, with no `/` and no `\0`. The stored name reads back as that sheet, and a minted
/// id keeps its name.
#[test]
fn a_sheet_id_a_peer_wrote_names_a_root_loro_takes() {
    for id in ["a/b", "a\0b", "/", "%2F", "50%", "%"] {
        let sheet = Id::<Sheet>::from_text(id.to_owned());
        let name = SheetContainer::of(SheetRoot::Cells, &sheet);
        assert!(
            !name.as_str().is_empty() && !name.as_str().contains(['/', '\0']),
            "{id:?} names the root {:?}",
            name.as_str()
        );
        assert_eq!(
            SheetContainer::parse(name.as_str()),
            Some((SheetRoot::Cells, sheet)),
            "{id:?} does not read back"
        );
        let doc = loro::LoroDoc::new();
        assert!(doc.get_map(name.as_str()).insert("A1", 1).is_ok());
    }
    let minted = Id::<Sheet>::from_text("0000000000000007_00000001".to_owned());
    assert_eq!(
        SheetContainer::of(SheetRoot::Cells, &minted).as_str(),
        "cells_0000000000000007_00000001"
    );
}

/// `TRAME-351`: a version-12 workbook holds no comment map. It opens under
/// version 13 with its cell in place and no thread.
#[test]
fn a_version_12_workbook_reads_with_no_comment() {
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a fixed peer");
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 12_i64)
        .expect("version 12");
    let row = "0000000000000001_00000000";
    let col = "0000000000000001_00000001";
    doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
        .push(row)
        .expect("a row");
    doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
        .push(col)
        .expect("a column");
    doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
        .insert(&format!("{row}:{col}"), "kept")
        .expect("a cell");
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 13 migrates a version-12 workbook");
    assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
    assert_eq!(first_cell(&mut reader).text, "kept");
    let sheet = reader.active_sheet.clone();
    assert!(reader.threads_of(&sheet, &reader.index).is_empty());
}

/// `TRAME-352`: a build of version 12 would drop each comment on its next
/// export. It refuses the workbook whole, and the build of version 13 reads
/// the same bytes with the thread.
#[test]
fn a_version_12_build_refuses_a_workbook_that_holds_a_comment() {
    use crate::message::TrameCommand;
    let mut st = TrameState::new();
    st.set_user_id(ambre_core::id::Id::<ambre_core::id::User>::mint());
    st.handle_command(TrameCommand::AddComment {
        text: "note".to_owned(),
        now: ambre_core::Instant::<ambre_core::Authored>::new(1),
    });
    let bytes = st.export_snapshot();
    let version_12 = Version::<Schema>::new(12);
    assert_eq!(
        gate_through(&MIGRATIONS[..11], version_12, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_12,
        }
    );
    let mut reader = TrameState::new();
    reader.import_snapshot(&bytes).expect("version 13 reads it");
    let sheet = reader.active_sheet.clone();
    assert_eq!(reader.threads_of(&sheet, &reader.index).len(), 1);
}

/// `TRAME-353`: a version-13 workbook holds no link map. It opens under
/// version 14 with its cell in place and no link.
#[test]
fn a_version_13_workbook_reads_with_no_link() {
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a fixed peer");
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 13_i64)
        .expect("version 13");
    let row = "0000000000000001_00000000";
    let col = "0000000000000001_00000001";
    doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
        .push(row)
        .expect("a row");
    doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
        .push(col)
        .expect("a column");
    doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
        .insert(&format!("{row}:{col}"), "https://example.com")
        .expect("a cell");
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 14 migrates a version-13 workbook");
    assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
    let cell = first_cell(&mut reader);
    assert_eq!(cell.text, "https://example.com");
    assert_eq!(cell.link, None);
}

/// `TRAME-354`: a build of version 13 would drop each link on its next
/// export. It refuses the workbook whole, and the build of version 14 reads
/// the same bytes with the link.
#[test]
fn a_version_13_build_refuses_a_workbook_that_holds_a_link() {
    use crate::message::TrameCommand;
    let mut st = TrameState::new();
    st.handle_command(TrameCommand::SetCellLink {
        link: Some(ambre_core::LinkUrl::from("https://example.com")),
    });
    let bytes = st.export_snapshot();
    let version_13 = Version::<Schema>::new(13);
    assert_eq!(
        gate_through(&MIGRATIONS[..12], version_13, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_13,
        }
    );
    let mut reader = TrameState::new();
    reader.import_snapshot(&bytes).expect("version 14 reads it");
    assert_eq!(
        first_cell(&mut reader).link,
        Some(ambre_core::LinkUrl::from("https://example.com"))
    );
}

/// `TRAME-355`, `TRAME-362`: a version-14 workbook holds no validation map
/// and no conditional format map. It opens under version 15 with its cell in
/// place and no rule.
#[test]
fn a_version_14_workbook_reads_with_no_validation() {
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a fixed peer");
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 14_i64)
        .expect("version 14");
    let row = "0000000000000001_00000000";
    let col = "0000000000000001_00000001";
    doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
        .push(row)
        .expect("a row");
    doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
        .push(col)
        .expect("a column");
    doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
        .insert(&format!("{row}:{col}"), "kept")
        .expect("a cell");
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 15 migrates a version-14 workbook");
    assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
    assert_eq!(first_cell(&mut reader).text, "kept");
    assert!(reader.validations().is_empty());
    assert!(reader.cond_formats().is_empty());
}

/// `TRAME-356`: a build of version 14 would take in a write against a rule
/// without a word. It refuses the workbook whole, and the build of version 15
/// reads the same bytes with the rule.
#[test]
fn a_version_14_build_refuses_a_workbook_that_holds_a_validation() {
    use crate::message::{ValidationKind, ValidationOnInvalid};
    let mut st = TrameState::new();
    st.validate(
        crate::CellRect::spanning(
            crate::CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
            crate::CellPos::new(Pos::<Row>::new(9), Pos::<Col>::new(0)),
        ),
        ValidationKind::List(vec!["a".to_owned()]),
        ValidationOnInvalid::Reject,
        String::new(),
    );
    let bytes = st.export_snapshot();
    let version_14 = Version::<Schema>::new(14);
    assert_eq!(
        gate_through(&MIGRATIONS[..13], version_14, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_14,
        }
    );
    let mut reader = TrameState::new();
    reader.import_snapshot(&bytes).expect("version 15 reads it");
    assert_eq!(reader.validations().len(), 1);
}

/// `TRAME-363`: a build of version 14 would draw each cell without its rule.
/// It refuses the workbook whole, and the build of version 15 reads the same
/// bytes with the rule.
#[test]
fn a_version_14_build_refuses_a_workbook_that_holds_a_conditional_format() {
    use crate::message::{CondFormatKind, CondStyle, TrameCommand};
    let mut st = TrameState::new();
    let sheet_id = st.active_sheet.clone();
    st.handle_command(TrameCommand::AddCondFormat {
        sheet_id,
        range: crate::CellRect::spanning(
            crate::CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
            crate::CellPos::new(Pos::<Row>::new(9), Pos::<Col>::new(0)),
        ),
        rule: CondFormatKind::IsEmpty,
        style: CondStyle {
            fg: None,
            bg: Some(ambre_core::Rgb::from_bits(0xff_00_00)),
            bold: ambre_core::Weight::Regular,
        },
    });
    let bytes = st.export_snapshot();
    let version_14 = Version::<Schema>::new(14);
    assert_eq!(
        gate_through(&MIGRATIONS[..13], version_14, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_14,
        }
    );
    let mut reader = TrameState::new();
    reader.import_snapshot(&bytes).expect("version 15 reads it");
    assert_eq!(reader.cond_formats().len(), 1);
}

/// `TRAME-364`: a version-15 workbook kept no saved view, which lived in a
/// session. It reads under version 16 with its cell, and lists no view.
#[test]
fn a_version_15_workbook_reads_with_no_saved_view() {
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a fixed peer");
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 15_i64)
        .expect("version 15");
    let row = "0000000000000001_00000000";
    let col = "0000000000000001_00000001";
    doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
        .push(row)
        .expect("a row");
    doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
        .push(col)
        .expect("a column");
    doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
        .insert(&format!("{row}:{col}"), "kept")
        .expect("a cell");
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 16 migrates a version-15 workbook");
    assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
    assert_eq!(first_cell(&mut reader).text, "kept");
    let sheet_id = reader.active_sheet.clone();
    let listed =
        reader.handle_command(crate::message::TrameCommand::RequestFilterViews { sheet_id });
    assert!(listed.display.iter().any(|e| matches!(
        e,
        crate::message::TrameEvent::FilterViews { views, .. } if views.is_empty()
    )));
}

/// `TRAME-365`: a build of version 15 would drop each saved view on its
/// next export. It refuses the workbook whole, and the build of version 16
/// reads the same bytes with the view.
#[test]
fn a_version_15_build_refuses_a_workbook_that_holds_a_saved_view() {
    use crate::message::{FilterKind, FilterOp, TrameCommand, TrameEvent, ViewCriterion};
    let mut st = TrameState::new();
    let sheet_id = st.active_sheet.clone();
    st.enter_text(Pos::<Row>::new(0), Pos::<Col>::new(0), "2".to_owned());
    st.handle_command(TrameCommand::SaveFilterView {
        name: "big".to_owned(),
        sheet_id: sheet_id.clone(),
        criterion: Some(ViewCriterion {
            col: Pos::<Col>::new(0),
            kind: FilterKind::Condition {
                op: FilterOp::Gt,
                value: "1".to_owned(),
            },
        }),
    });
    let bytes = st.export_snapshot();
    let version_15 = Version::<Schema>::new(15);
    assert_eq!(
        gate_through(&MIGRATIONS[..14], version_15, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_15,
        }
    );
    let mut reader = TrameState::new();
    reader.import_snapshot(&bytes).expect("version 16 reads it");
    let listed = reader.handle_command(TrameCommand::RequestFilterViews { sheet_id });
    assert!(listed.display.iter().any(|e| matches!(
        e,
        TrameEvent::FilterViews { views, .. } if views.len() == 1
    )));
}

/// `TRAME-371`: a formula a version-16 build stored reads under version 17
/// with the text and the value it had. A `$` typed under version 16, which
/// that build kept as an unread text, starts to compute.
#[test]
fn a_version_16_workbook_reads_its_formulas_as_they_were() {
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a fixed peer");
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 16_i64)
        .expect("version 16");
    let (row, col) = ("0000000000000001_00000000", "0000000000000001_00000001");
    let (next, last) = ("0000000000000001_00000002", "0000000000000001_00000003");
    doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
        .push(row)
        .expect("a row");
    let cols = doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str());
    for uid in [col, next, last] {
        cols.push(uid).expect("a column");
    }
    let cells = doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str());
    for (uid, text) in [
        (col, "7".to_owned()),
        (next, format!("={{{row}|{col}}}*2")),
        (last, "=$A$1".to_owned()),
    ] {
        cells.insert(&format!("{row}:{uid}"), text).expect("a cell");
    }
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 17 migrates a version-16 workbook");
    assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
    let shown: Vec<(String, String)> = reader
        .pack_cells(crate::CellRect::spanning(
            crate::CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(1)),
            crate::CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(2)),
        ))
        .into_iter()
        .map(|cell| (cell.raw, cell.text))
        .collect();
    let read = |raw: &str, text: &str| (raw.to_owned(), text.to_owned());
    assert_eq!(shown, [read("=A1*2", "14"), read("=$A$1", "7")]);
}

/// `TRAME-372`: a build of version 16 would show an anchored formula as an
/// error, and leave its range behind at the next delete. It refuses the
/// workbook whole.
#[test]
fn a_version_16_build_refuses_a_workbook_of_anchored_formulas() {
    let mut st = TrameState::new();
    for (col, text) in [(0, "2"), (1, "=$A$1*3")] {
        st.enter_text(Pos::<Row>::new(0), Pos::<Col>::new(col), text.to_owned());
    }
    let bytes = st.export_snapshot();
    let version_16 = Version::<Schema>::new(16);
    assert_eq!(
        gate_through(&MIGRATIONS[..15], version_16, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_16,
        }
    );
    let mut reader = TrameState::new();
    reader.import_snapshot(&bytes).expect("version 17 reads it");
}

/// Every text of the quote prefix step goes in the order of the keys, so two
/// peers write the same operations.
#[test]
fn the_quote_prefix_step_writes_in_the_order_of_the_keys() {
    let doc = LoroDoc::new();
    doc.set_peer_id(1).expect("a fixed peer");
    doc.get_map(crate::logic::document::schema::Root::Sheets.as_str())
        .insert(default_sheet().as_str(), "Sheet1")
        .expect("a sheet");
    let cells = doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str());
    let keys: Vec<String> = (0..40_u64)
        .map(|n| format!("{:016x}_00000000:0", n.wrapping_mul(0x9E37_79B9_7F4A_7C15)))
        .collect();
    for key in &keys {
        cells.insert(key, "'text").expect("a cell");
    }
    doc.commit();
    let before = doc.oplog_vv();
    quote_prefix_v12(&doc).expect("the step runs");
    let written = serde_json::to_value(
        doc.export_json_updates_without_peer_compression(&before, &doc.oplog_vv())
            .expect("export"),
    )
    .expect("the operations read");
    let order: Vec<&str> = written["changes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|change| change["ops"].as_array())
        .flatten()
        .filter_map(|op| op["content"]["key"].as_str())
        .filter(|key| key.contains(':'))
        .collect();
    let mut sorted: Vec<&str> = keys.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    assert_eq!(order, sorted);
}

/// `TRAME-404`: a name of version 17 reads the cells it read, and follows
/// them from there. A text that names no cells stays as it is.
#[test]
fn a_version_17_name_reads_its_cells_and_follows_them() {
    let mut old = TrameState::new();
    for row in 0..2 {
        old.enter_text(Pos::<Row>::new(row), Pos::<Col>::new(0), "4".to_owned());
    }
    old.enter_text(
        Pos::<Row>::new(0),
        Pos::<Col>::new(2),
        "=SUM(TOTAL)".to_owned(),
    );
    let doc = LoroDoc::new();
    doc.import(old.export_snapshot().as_bytes()).expect("reads");
    doc.set_peer_id(ambre_crdt::version::migration_identity(&doc).get())
        .expect("the identity of a build");
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 17_i64)
        .expect("version 17");
    let names = doc.get_map(crate::logic::document::schema::Root::NamedRanges.as_str());
    names.insert("TOTAL", "A1:A2").expect("a name");
    names.insert("LOST", "nothing here").expect("a name");
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 18 migrates it");
    let total = |state: &TrameState, row| {
        state
            .pack_cells(crate::CellRect::cell(crate::CellPos::new(
                Pos::new(row),
                Pos::new(2),
            )))
            .remove(0)
            .text
    };
    assert_eq!(total(&reader, 0), "8");
    reader.act(crate::logic::gestures::insert(Pos::<Row>::new(0)));
    assert_eq!(total(&reader, 1), "8");
    let kept = reader
        .doc
        .get_map(crate::logic::document::schema::Root::NamedRanges.as_str())
        .get("LOST")
        .and_then(|v| v.into_value().ok());
    assert_eq!(kept, Some("nothing here".into()));
}

/// `TRAME-409`: a rule of version 17 covers the cells it covered, a whole
/// column among them, and follows them from there. The source of a list keeps
/// its cells. A rule whose first cell went goes, and bytes no build of version
/// 17 writes stay.
#[test]
fn a_version_17_rule_covers_its_cells_and_follows_them() {
    use crate::logic::cond_formats::StoredCondRule;
    use crate::logic::following::FollowingRange;
    use crate::logic::validations::{StoredOnInvalid, StoredRule};
    use ambre_core::index::Len;
    let mut old = TrameState::new();
    for row in 0..4 {
        old.enter_text(Pos::<Row>::new(row), Pos::<Col>::new(0), "4".to_owned());
        old.enter_text(Pos::<Row>::new(row), Pos::<Col>::new(1), "5".to_owned());
    }
    let key = |state: &TrameState, row, col| {
        let at = crate::CellPos::new(Pos::new(row), Pos::new(col));
        state
            .index
            .key_at(at)
            .expect("a stored cell")
            .as_str()
            .to_owned()
    };
    let (first, second, gone) = (key(&old, 1, 0), key(&old, 0, 1), key(&old, 3, 0));
    let rect = crate::logic::test_support::rect;
    let source = FollowingRange::on(&default_sheet(), rect(0, 0, 1, 0), &old.index);
    old.act(crate::logic::gestures::delete(Pos::<Row>::new(3)));
    let doc = LoroDoc::new();
    doc.import(old.export_snapshot().as_bytes()).expect("reads");
    doc.set_peer_id(ambre_crdt::version::migration_identity(&doc).get())
        .expect("the identity of a build");
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 17_i64)
        .expect("version 17");
    let map = |root| doc.get_map(SheetContainer::of(root, &default_sheet()).as_str());
    let held = |rows, cols, rule| {
        let record = (
            Len::<Row>::new(rows),
            Len::<Col>::new(cols),
            rule,
            StoredOnInvalid::Reject,
            "why".to_owned(),
        );
        LoroValue::Binary(postcard::to_allocvec(&record).expect("bytes").into())
    };
    let words = || StoredRule::List(vec!["x".to_owned()]);
    // Version 17 wrote the source of a list as a formula, its `=` included.
    let source = StoredRule::ListRange {
        source: FollowingRange::read(&format!("={}", source.as_str())),
    };
    let whole = crate::LAST_ROW.get() + 1;
    let rules = map(SheetRoot::Validations);
    for (key, value) in [
        (&first, held(2, 1, words())),
        (&second, held(whole, 1, source)),
        (&gone, held(1, 1, words())),
    ] {
        rules.insert(key, value).expect("a rule");
    }
    rules
        .insert("odd", LoroValue::Binary(vec![255].into()))
        .expect("bytes");
    let format = (
        first.clone(),
        Len::<Row>::new(2),
        Len::<Col>::new(2),
        3_i64,
        StoredCondRule::IsEmpty,
        crate::message::CondStyle {
            fg: None,
            bg: None,
            bold: crate::message::Weight::Bold,
        },
    );
    map(SheetRoot::CondFormats)
        .insert(
            "f",
            LoroValue::Binary(postcard::to_allocvec(&format).expect("bytes").into()),
        )
        .expect("a format");
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 18 migrates it");
    let covers = |state: &TrameState| {
        let mut rules: Vec<_> = state.validations().iter().map(|v| v.rect).collect();
        rules.sort_by_key(|r| r.top_left.col);
        let formats: Vec<_> = state.cond_formats().iter().map(|f| f.rect).collect();
        (rules, formats)
    };
    let column = rect(0, 1, crate::LAST_ROW.get(), 1);
    assert_eq!(
        covers(&reader),
        (vec![rect(1, 0, 2, 0), column], vec![rect(1, 0, 2, 1)])
    );
    let left = reader.sheet_map(SheetRoot::Validations, &default_sheet());
    assert!(left.get(&gone).is_none() && left.get("odd").is_some());
    reader.act(crate::logic::gestures::insert(Pos::<Row>::new(2)));
    assert_eq!(
        covers(&reader),
        (vec![rect(1, 0, 3, 0), column], vec![rect(1, 0, 3, 1)])
    );
    assert!(reader.validations().iter().any(|rule| matches!(
        &rule.kind,
        crate::message::ValidationKind::ListRange { range, .. } if *range == rect(0, 0, 1, 0)
    )));
}

/// `TRAME-405`: a build of version 17 would write into a protected range
/// without a word. It refuses the workbook whole.
#[test]
fn a_version_17_build_refuses_a_version_18_workbook() {
    let bytes = TrameState::new().export_snapshot();
    let version_17 = Version::<Schema>::new(17);
    assert_eq!(
        gate_through(&MIGRATIONS[..16], version_17, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_17,
        }
    );
}

/// `TRAME-415`: no build of version 18 stores an object over the cells, so
/// its workbook reads as it was, with nothing over it.
#[test]
fn a_version_18_workbook_reads_with_no_object() {
    let mut old = TrameState::new();
    old.enter_text(Pos::<Row>::new(0), Pos::<Col>::new(0), "4".to_owned());
    let doc = LoroDoc::new();
    doc.import(old.export_snapshot().as_bytes()).expect("reads");
    doc.set_peer_id(ambre_crdt::version::migration_identity(&doc).get())
        .expect("the identity of a build");
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 18_i64)
        .expect("version 18");
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 19 migrates it");
    let cell = crate::CellPos::new(Pos::new(0), Pos::new(0));
    assert_eq!(
        reader
            .pack_cells(crate::CellRect::cell(cell))
            .remove(0)
            .text,
        "4"
    );
    assert!(reader.floating_records(&reader.active_sheet).is_empty());
}

/// `TRAME-416`: a build of version 18 would leave every chart out of its next
/// export without a word. It refuses the workbook whole.
#[test]
fn a_version_18_build_refuses_a_version_19_workbook() {
    let bytes = TrameState::new().export_snapshot();
    let version_18 = Version::<Schema>::new(18);
    assert_eq!(
        gate_through(&MIGRATIONS[..17], version_18, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_18,
        }
    );
}

/// `TRAME-428`: no build of version 19 stores a correction, so its workbook
/// reads as it was, and no reply says it was corrected.
#[test]
fn a_version_19_workbook_reads_with_no_correction() {
    let user = ambre_core::Id::<ambre_core::id::User>::mint();
    let mut old = TrameState::new();
    old.set_user_id(user);
    old.handle_command(crate::TrameCommand::AddComment {
        text: "why?".to_owned(),
        now: ambre_core::Instant::<ambre_core::Authored>::new(1_000),
    });
    let doc = LoroDoc::new();
    doc.import(old.export_snapshot().as_bytes()).expect("reads");
    doc.set_peer_id(ambre_crdt::version::migration_identity(&doc).get())
        .expect("the identity of a build");
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 19_i64)
        .expect("version 19");
    doc.commit();
    let mut reader = TrameState::new();
    reader.admit_signer(
        ambre_core::PeerId::new(old.doc.peer_id()),
        Some(user),
        ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]),
    );
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 20 migrates it");
    let threads = reader.threads_of(&reader.active_sheet, &reader.index);
    let reply = &threads[0].replies[0];
    assert_eq!((reply.text.as_str(), reply.edited_at), ("why?", None));
}

/// `TRAME-429`: a build of version 19 would show a corrected reply with no
/// word that it changed. It refuses the workbook whole.
#[test]
fn a_version_19_build_refuses_a_version_20_workbook() {
    let bytes = TrameState::new().export_snapshot();
    let version_19 = Version::<Schema>::new(19);
    assert_eq!(
        gate_through(&MIGRATIONS[..18], version_19, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_19,
        }
    );
}

/// `TRAME-438`: no build of version 20 stores a pivot table, so its workbook
/// reads as it was, with none.
#[test]
fn a_version_20_workbook_reads_with_no_pivot_table() {
    let mut old = TrameState::new();
    old.enter_text(Pos::<Row>::new(0), Pos::<Col>::new(0), "4".to_owned());
    let doc = LoroDoc::new();
    doc.import(old.export_snapshot().as_bytes()).expect("reads");
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 20_i64)
        .expect("version 20");
    doc.commit();
    let mut reader = TrameState::new();
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            doc.export(ExportMode::Snapshot).expect("a snapshot"),
        ))
        .expect("version 21 migrates it");
    let cell = crate::CellPos::new(Pos::new(0), Pos::new(0));
    assert_eq!(reader.cell_text(cell), "4");
    assert!(reader.pivot_records(&reader.active_sheet).is_empty());
}

/// `TRAME-439`: a build of version 20 would show a blank where a pivot table
/// stands, and a formula over it would read zero. It refuses the workbook
/// whole.
#[test]
fn a_version_20_build_refuses_a_version_21_workbook() {
    let bytes = TrameState::new().export_snapshot();
    let version_20 = Version::<Schema>::new(20);
    assert_eq!(
        gate_through(&MIGRATIONS[..19], version_20, &bytes).expect_err("refused"),
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION,
            binary: version_20,
        }
    );
}
