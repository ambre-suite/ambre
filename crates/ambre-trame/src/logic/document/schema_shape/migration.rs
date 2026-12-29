//! The migration steps of the schema: the canonical document of each version,
//! and the check that each step writes what its version froze.

use super::*;

/// The canonical workbook of the version a step leaves: that version's layout,
/// holding what the step rewrites. Each step reads its own, so a step added
/// later never moves what an earlier one writes.
fn canonical(from: ambre_core::Version<ambre_core::schema::Schema>) -> LoroDoc {
    match from.get() {
        // Version 1: one minted row, one minted column and a formula that
        // names both by their bare uids. The step to 2 rewrites none of it.
        1 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            let row = "0000000000000001_00000000";
            let col = "0000000000000001_00000001";
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 1_i64);
            for (root, uid) in [(SheetRoot::Rows, row), (SheetRoot::Cols, col)] {
                doc.get_movable_list(SheetContainer::of(root, &sheet).as_str())
                    .push(uid)
                    .expect("a line");
            }
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert(&format!("{row}:{col}"), "={1_0|1_1}+1")
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 2: a workbook with one cell and no locale. The step to 3
        // rewrites none of it.
        2 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 2_i64);
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert("0000000000000001_00000000:0000000000000001_00000001", "3.5")
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 3: a workbook with one cell and its locale. The step to 4
        // rewrites none of it.
        3 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            let meta = doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str());
            let _ = meta.insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 3_i64);
            let _ = meta.insert(ambre_core::schema::MetaKey::Locale.as_str(), "fr");
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert("0000000000000001_00000000:0000000000000001_00000001", "3.5")
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 4: a workbook with one cell and one hidden sheet. The step
        // to 5 rewrites none of it.
        4 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 4_i64);
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert("0000000000000001_00000000:0000000000000001_00000001", "3.5")
                .expect("a cell");
            doc.get_map(super::super::schema::Root::HiddenSheets.as_str())
                .insert(sheet.as_str(), true)
                .expect("a hidden sheet");
            doc.commit();
            doc
        }
        // Version 5: a workbook with one cell and no page setup. The step to
        // 6 rewrites none of it.
        5 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 5_i64);
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert("0000000000000001_00000000:0000000000000001_00000001", "3.5")
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 6: a workbook with one cell and no frozen pane. The step to
        // 7 rewrites none of it.
        6 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 6_i64);
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert("0000000000000001_00000000:0000000000000001_00000001", "3.5")
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 7: a workbook with one cell and no clip. The step to 8
        // rewrites none of it.
        7 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 7_i64);
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert("0000000000000001_00000000:0000000000000001_00000001", "3.5")
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 8: a workbook with one cell and no defaults map. The step
        // to 9 writes the middle alignment its cells drew (`TRAME-328`).
        8 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 8_i64);
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert("0000000000000001_00000000:0000000000000001_00000001", "3.5")
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 9: one cell under a style record with no grouping byte,
        // as a version-9 build writes it. The step to 10 rewrites none of it,
        // and the reader takes the record as no grouping (`TRAME-334`).
        9 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            let key = "0000000000000001_00000000:0000000000000001_00000001";
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 9_i64);
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert(key, "1234.5")
                .expect("a cell");
            let mut record = postcard::to_allocvec(&StyleRecord {
                style: CellStyle {
                    format: CellFormat::Currency,
                    ..CellStyle::default()
                },
                ..StyleRecord::default()
            })
            .expect("encodes");
            // No currency byte and no grouping byte either.
            record.truncate(record.len() - 2);
            doc.get_map(SheetContainer::of(SheetRoot::CellStyle, &sheet).as_str())
                .insert(key, record)
                .expect("a style");
            doc.commit();
            doc
        }
        // Version 10: one currency cell under a style record with no
        // currency byte, in an `en-GB` workbook. The step to 11 writes the
        // code of the pound into it (`TRAME-339`).
        10 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            let key = "0000000000000001_00000000:0000000000000001_00000001";
            let meta = doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str());
            let _ = meta.insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 10_i64);
            let _ = meta.insert(ambre_core::schema::MetaKey::Locale.as_str(), "en-GB");
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert(key, "1234.5")
                .expect("a cell");
            let mut record = postcard::to_allocvec(&StyleRecord {
                style: CellStyle {
                    format: CellFormat::Currency,
                    ..CellStyle::default()
                },
                ..StyleRecord::default()
            })
            .expect("encodes");
            record.pop();
            doc.get_map(SheetContainer::of(SheetRoot::CellStyle, &sheet).as_str())
                .insert(key, record)
                .expect("a style");
            doc.commit();
            doc
        }
        // Version 11: one sheet whose cells hold a text that opens with an
        // apostrophe, and a plain text. The step to 12 doubles the apostrophe,
        // so the cell shows what it showed (`TRAME-IO-110`).
        11 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 11_i64)
                .expect("version 11");
            doc.get_map(crate::logic::document::schema::Root::Sheets.as_str())
                .insert(sheet.as_str(), "Sheet1")
                .expect("a sheet");
            let cells = doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str());
            cells
                .insert(
                    "0000000000000001_00000000:0000000000000001_00000001",
                    "'quoted",
                )
                .expect("a cell");
            cells
                .insert(
                    "0000000000000001_00000001:0000000000000001_00000001",
                    "plain",
                )
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 12: a workbook with one cell and no comment. The step to 13
        // rewrites none of it (`TRAME-351`).
        12 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 12_i64)
                .expect("version 12");
            doc.get_map(crate::logic::document::schema::Root::Sheets.as_str())
                .insert(sheet.as_str(), "Sheet1")
                .expect("a sheet");
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert(
                    "0000000000000001_00000000:0000000000000001_00000001",
                    "plain",
                )
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 13: a workbook with one cell and no link. The step to 14
        // rewrites none of it (`TRAME-353`).
        13 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 13_i64)
                .expect("version 13");
            doc.get_map(crate::logic::document::schema::Root::Sheets.as_str())
                .insert(sheet.as_str(), "Sheet1")
                .expect("a sheet");
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert(
                    "0000000000000001_00000000:0000000000000001_00000001",
                    "https://example.com",
                )
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 14: a workbook with one cell, no validation and no
        // conditional format. The step to 15 rewrites none of it
        // (`TRAME-355`, `TRAME-362`).
        14 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 14_i64)
                .expect("version 14");
            doc.get_map(crate::logic::document::schema::Root::Sheets.as_str())
                .insert(sheet.as_str(), "Sheet1")
                .expect("a sheet");
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert(
                    "0000000000000001_00000000:0000000000000001_00000001",
                    "plain",
                )
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 15: a workbook with one cell and no saved view, which
        // lived in a session then. The step to 16 rewrites none of it
        // (`TRAME-364`).
        15 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 15_i64)
                .expect("version 15");
            doc.get_map(crate::logic::document::schema::Root::Sheets.as_str())
                .insert(sheet.as_str(), "Sheet1")
                .expect("a sheet");
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert(
                    "0000000000000001_00000000:0000000000000001_00000001",
                    "plain",
                )
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 16: a workbook with one cell and no anchored reference,
        // which no build of that version read. The step to 17 rewrites none
        // of it (`TRAME-371`).
        16 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 16_i64)
                .expect("version 16");
            doc.get_map(crate::logic::document::schema::Root::Sheets.as_str())
                .insert(sheet.as_str(), "Sheet1")
                .expect("a sheet");
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert(
                    "0000000000000001_00000000:0000000000000001_00000001",
                    "=1+1",
                )
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 17: a workbook of two rows and one column, under a name and
        // two rules. The name held positions, and each rule a first cell and an
        // extent. The step to 18 writes the lines there (`TRAME-404`,
        // `TRAME-409`).
        17 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 17_i64)
                .expect("version 17");
            doc.get_map(crate::logic::document::schema::Root::Sheets.as_str())
                .insert(sheet.as_str(), "Sheet1")
                .expect("a sheet");
            for (root, lines) in [
                (
                    SheetRoot::Rows,
                    &["0000000000000001_00000000", "0000000000000001_00000001"][..],
                ),
                (SheetRoot::Cols, &["0000000000000001_00000002"]),
            ] {
                let list = doc.get_movable_list(SheetContainer::of(root, &sheet).as_str());
                for line in lines {
                    list.push(*line).expect("a line");
                }
            }
            doc.get_map(crate::logic::document::schema::Root::NamedRanges.as_str())
                .insert("TOTAL", "A1:A2")
                .expect("a name");
            let first = "0000000000000001_00000000:0000000000000001_00000002";
            // The records of version 17, byte by byte: two rows, one column, a
            // list of "v" that rejects, and no message.
            let rule: &[u8] = &[2, 1, 0, 1, 1, b'v', 0, 0];
            doc.get_map(SheetContainer::of(SheetRoot::Validations, &sheet).as_str())
                .insert(first, loro::LoroValue::Binary(rule.to_vec().into()))
                .expect("a validation");
            // The first cell, two rows, one column, priority 0, the blank cells,
            // and a style that is bold alone.
            let mut format = vec![51];
            format.extend(first.as_bytes());
            format.extend([2, 1, 0, 7, 0, 0, 1]);
            doc.get_map(SheetContainer::of(SheetRoot::CondFormats, &sheet).as_str())
                .insert("rule", loro::LoroValue::Binary(format.into()))
                .expect("a conditional format");
            doc.commit();
            doc
        }
        // Version 18: a workbook with one cell and no object over it. The step
        // to 19 rewrites none of it (`TRAME-415`).
        18 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 18_i64)
                .expect("version 18");
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert("0000000000000001_00000000:0000000000000001_00000001", "3.5")
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 19: a workbook with one cell and no reply corrected. The step
        // to 20 rewrites none of it (`TRAME-428`).
        19 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 19_i64)
                .expect("version 19");
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert("0000000000000001_00000000:0000000000000001_00000001", "3.5")
                .expect("a cell");
            doc.commit();
            doc
        }
        // Version 20: a workbook with one cell and no pivot table. The step to
        // 21 rewrites none of it (`TRAME-438`).
        20 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let sheet = default_sheet();
            doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 20_i64)
                .expect("version 20");
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert("0000000000000001_00000000:0000000000000001_00000001", "3.5")
                .expect("a cell");
            doc.commit();
            doc
        }
        _ => panic!("the step from version {from} has no canonical workbook: write one here"),
    }
}

/// Each step of the registry, run as the gate runs it on its canonical
/// workbook. One line per step: `from -> to` and what it wrote.
fn steps_written() -> Vec<String> {
    MIGRATIONS
        .iter()
        .map(|step| {
            let stored = canonical(step.from)
                .export(ExportMode::Snapshot)
                .expect("a snapshot");
            let scratch = LoroDoc::new();
            scratch.import(&stored).expect("the snapshot imports");
            let heads = scratch.oplog_frontiers();
            scratch
                .set_peer_id(
                    migration_peer(heads.iter().map(|id| {
                        (
                            ambre_core::PeerId::new(id.peer),
                            ambre_core::OpCounter::new(id.counter),
                        )
                    }))
                    .get(),
                )
                .expect("the migration identity");
            let before = scratch.oplog_vv();
            (step.apply)(&scratch).expect("the step runs on its canonical workbook");
            let written = scratch
                .export(ExportMode::updates(&before))
                .expect("the step's writes export");
            format!(
                "{} -> {} {}",
                step.from,
                step.to,
                step_fingerprint(&written)
            )
        })
        .collect()
}

/// Every build of one version runs each migration step alike (`AUTHOR-024`).
/// A step stamps the version it reaches, so a raised version moves every line
/// and freezes a section of its own.
#[test]
fn each_migration_step_writes_what_its_version_froze() {
    let listed: String = steps_written()
        .iter()
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(
        section_of(STEPS, SCHEMA_VERSION).as_deref(),
        Some(listed.as_str()),
        "a migration step this build runs writes other operations than the \
         ones frozen for SCHEMA_VERSION {SCHEMA_VERSION} in \
         `schema/migrations.txt`. A peer on another build of that version \
         migrates the same workbook another way. Restore the step, or raise \
         SCHEMA_VERSION and append a section."
    );
}
