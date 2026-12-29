// ambre-trame/src/logic/document/schema_steps.rs
// ============================================================================
// The steps of the migration registry of `schema` (`SCHEMA-010`), one per
// bump, newest first. `schema::MIGRATIONS` names each; nothing else calls
// them.
// ============================================================================

use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Len;
use loro::{LoroDoc, LoroValue};

use super::SheetIndex;
use super::axis::Axes;
use super::tabs::tab_order;
use crate::logic::cond_formats::{CondFormatRecord, StoredCondRule};
use crate::logic::following::FollowingRange;
use crate::logic::formula::parser::parse_formula;
use crate::logic::formula::types::{Expr, SheetQualifier};
use crate::logic::formula::{identity, render};
use crate::logic::validations::{StoredOnInvalid, StoredRule, ValidationRecord};
use crate::message::CondStyle;
use crate::{Col, MergeSpan, Row};

use super::schema::{DefaultsKey, Root, SheetContainer, SheetRoot, stamp};

/// Version 20 to 21: each sheet may hold pivot tables in `pivots_{sheet}`
/// (`ambre-spec-trame-schema.md section 7`).
///
/// No version-20 workbook holds one, so the step stamps the version alone. A
/// peer of version 20 would show an empty sheet and export it so. The raised
/// version keeps such a peer from opening the workbook.
pub(super) fn pivots_v21(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    Ok(())
}

/// Version 19 to 20: a reply of a comment may say when its author corrected
/// it, under `edited_at` (`ambre-spec-trame-schema.md section 7`).
///
/// No version-19 workbook holds that key, so the step stamps the version
/// alone. A peer of version 19 would show the new text with no word that it
/// changed. The raised version keeps such a peer from opening the workbook.
pub(super) fn edited_reply_v20(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    Ok(())
}

/// Version 18 to 19: each sheet may hold charts and pictures in
/// `floating_{sheet}` (`ambre-spec-trame-schema.md section 7`).
///
/// No version-18 workbook holds one, so the step stamps the version alone. A
/// peer of version 18 would delete a line a chart reads without a word to the
/// chart. The raised version keeps such a peer from opening the workbook.
pub(super) fn floating_v19(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    Ok(())
}

/// Version 17 to 18: a defined name, a validation and a conditional format keep
/// the lines of their cells. Each sheet may hold protected ranges in
/// `protections_{sheet}`, and a rule may colour the lowest percent
/// (`ambre-spec-trame-schema.md section 7`).
///
/// A version-17 name holds positions. The step writes the line now at each
/// one, so the name reads the cells it read and follows them from there
/// (`TRAME-404`). A name with no sheet takes the first tab, where version 17
/// read it. A text that names no cells keeps its bytes.
///
/// A version-17 rule holds its first cell and an extent. The step writes the
/// range those cover now ([`rules_v18`]).
///
/// No version-17 workbook holds a protection or such a rule. A peer of version
/// 17 would write into a protected range without a word, and read each name as
/// undefined. The raised version keeps such a peer from opening the workbook
/// (`TRAME-405`).
pub(super) fn protected_ranges_v18(doc: &LoroDoc) -> Result<(), String> {
    let names = doc.get_map(Root::NamedRanges.as_str());
    let LoroValue::Map(held) = names.get_value() else {
        return Err("the names root is no map".to_owned());
    };
    let tabs = tab_order(doc);
    let layouts: Vec<_> = tabs.iter().map(|id| Axes::of(doc, id).index()).collect();
    for (sheet, index) in tabs.iter().zip(&layouts) {
        rules_v18(doc, sheet, index)?;
    }
    if !held.is_empty() {
        let index_of = |q: Option<&SheetQualifier>| {
            let Some(SheetQualifier::Id(id)) = q else {
                return None;
            };
            layouts.get(tabs.iter().position(|tab| tab == id)?)
        };
        // Every peer writes the same operations in the same order.
        let mut held: Vec<_> = held.iter().collect();
        held.sort_unstable_by_key(|(name, _)| *name);
        for (name, target) in held {
            let LoroValue::String(target) = target else {
                continue;
            };
            let qualified = match parse_formula(target) {
                Ok(bare @ (Expr::CellRef(_) | Expr::Range(_))) => match tabs.first() {
                    Some(first) => Expr::SheetRef {
                        sheet: SheetQualifier::Id(first.clone()),
                        inner: Box::new(bare),
                    },
                    None => continue,
                },
                Ok(qualified @ Expr::SheetRef { .. }) => qualified,
                _ => continue,
            };
            let bound = render::render(&identity::bind(qualified, &index_of));
            if bound != **target {
                names
                    .insert(name, bound.as_str())
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    stamp(doc);
    doc.commit();
    Ok(())
}

/// The rules of `sheet` in the layout of version 18.
///
/// A rule of version 17 counts its lines from its first cell, so it covers now
/// what the step writes (`TRAME-409`). One whose first cell went covers
/// nothing: version 17 shows it nowhere, and no line says where it stood. The
/// step drops it. Bytes no build of version 17 writes stay as they are. The
/// source of a list drops its `=`, the form every range takes.
fn rules_v18(doc: &LoroDoc, sheet: &Id<Sheet>, index: &SheetIndex) -> Result<(), String> {
    let range = |first: &str, rows: Len<Row>, cols: Len<Col>| {
        let (first, _) = index.place(first)?;
        let span = MergeSpan::new(rows.max(Len::ONE), cols.max(Len::ONE));
        Some(FollowingRange::over(span.block_at(first), index))
    };
    for root in [SheetRoot::Validations, SheetRoot::CondFormats] {
        let map = doc.get_map(SheetContainer::of(root, sheet).as_str());
        let LoroValue::Map(held) = map.get_value() else {
            continue;
        };
        // Every peer writes the same operations in the same order.
        let mut held: Vec<_> = held.iter().collect();
        held.sort_unstable_by_key(|(key, _)| *key);
        for (key, value) in held {
            let LoroValue::Binary(bytes) = value else {
                continue;
            };
            let after = if root == SheetRoot::Validations {
                let Ok((rows, cols, mut rule, on_invalid, message)) =
                    postcard::from_bytes::<ValidationV17>(bytes)
                else {
                    continue;
                };
                if let StoredRule::ListRange { source } = &mut rule {
                    *source = FollowingRange::read(source.as_str().trim_start_matches('='));
                }
                range(key, rows, cols).and_then(|range| {
                    let record = ValidationRecord {
                        range,
                        rule,
                        on_invalid,
                        message,
                    };
                    postcard::to_allocvec(&record).ok()
                })
            } else {
                let Ok((first, rows, cols, priority, rule, style)) =
                    postcard::from_bytes::<CondFormatV17>(bytes)
                else {
                    continue;
                };
                range(&first, rows, cols).and_then(|range| {
                    let record = CondFormatRecord {
                        range,
                        priority,
                        rule,
                        style,
                    };
                    postcard::to_allocvec(&record).ok()
                })
            };
            match after {
                Some(bytes) => map.insert(key, LoroValue::Binary(bytes.into())),
                None => map.delete(key),
            }
            .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// The register of a validation of version 17. It opens on the rows and the
/// columns the rule spans from the cell of its key.
type ValidationV17 = (Len<Row>, Len<Col>, StoredRule, StoredOnInvalid, String);

/// The register of a conditional format of version 17. It opens on the key of
/// its first cell and what the rule spans from there.
type CondFormatV17 = (String, Len<Row>, Len<Col>, i64, StoredCondRule, CondStyle);

/// Version 16 to 17: a stored formula may anchor an axis of a reference with
/// `$` (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. A version-16 build took no `$`,
/// so no formula it could read holds one, and each reads as it did
/// (`TRAME-371`). A peer of version 16 would show each anchored formula as an
/// error, and leave its ranges behind at the next line delete. The raised
/// version keeps such a peer from opening the workbook (`TRAME-372`).
pub(super) fn absolute_references_v17(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 15 to 16: each sheet may hold saved filter views in
/// `filter_views_{sheet}` (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. No version-15 workbook holds a
/// saved view: a view lived in one session, and an absent map holds none
/// (`TRAME-364`). A peer of version 15 would drop each view on its next
/// export. The raised version keeps such a peer from opening the workbook
/// (`TRAME-365`).
pub(super) fn filter_views_v16(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 14 to 15: each sheet may hold data validations in
/// `validations_{sheet}` and conditional formats in `cond_formats_{sheet}`
/// (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. No version-14 workbook holds a
/// validation or a conditional format, and an absent map holds none
/// (`TRAME-355`, `TRAME-362`). A peer of version 14 would take in a write
/// against each validation without a word, and draw each cell without its
/// format. It would drop each rule on its next export. The raised version
/// keeps such a peer from opening the workbook (`TRAME-356`, `TRAME-363`).
pub(super) fn data_tools_v15(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 13 to 14: each sheet may hold the links of its cells in
/// `links_{sheet}` (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. No version-13 workbook holds a
/// stored link, and an absent map holds none (`TRAME-353`). A peer of version
/// 13 would drop each link on its next export: the raised version keeps such
/// a peer from opening the workbook (`TRAME-354`).
pub(super) fn links_v14(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 12 to 13: each sheet may hold comment threads in
/// `comments_{sheet}` (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. No version-12 workbook holds a
/// comment, and an absent map holds none (`TRAME-351`). A peer of version 12
/// would drop each thread on its next export: the raised version keeps such a
/// peer from opening the workbook (`TRAME-352`).
pub(super) fn comments_v13(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 11 to 12: a plain text that opens with the quote prefix reads as
/// the text after it (`TRAME-IO-110`).
///
/// A version-11 text that opened with an apostrophe showed it. The step writes
/// a second one before it, so each cell shows what it showed. A formula, a
/// verbatim Excel formula and every other text keep their bytes. A peer of
/// version 11 would show the prefix: the raised version keeps such a peer from
/// opening the workbook.
pub(super) fn quote_prefix_v12(doc: &LoroDoc) -> Result<(), String> {
    let LoroValue::Map(sheets) = doc.get_map(Root::Sheets.as_str()).get_value() else {
        return Err("the sheets root is no map".to_owned());
    };
    // Every peer writes the same operations in the same order.
    let mut sheets: Vec<_> = sheets.keys().collect();
    sheets.sort_unstable();
    for sheet in sheets {
        let cells = doc.get_map(
            SheetContainer::of(SheetRoot::Cells, &Id::<Sheet>::from_text(sheet.clone())).as_str(),
        );
        let LoroValue::Map(held) = cells.get_value() else {
            continue;
        };
        let mut held: Vec<_> = held.iter().collect();
        held.sort_unstable_by_key(|(key, _)| *key);
        for (key, value) in held {
            if let LoroValue::String(text) = value
                && text.starts_with(ambre_xlsx::book::QUOTE_PREFIX)
            {
                cells
                    .insert(
                        key,
                        format!("{}{}", ambre_xlsx::book::QUOTE_PREFIX, text.as_str()),
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 10 to 11: a cell style may keep the code of its currency, its
/// last field (`TRAME-338`).
///
/// The step rewrites nothing but the register. A version-10 record reads
/// with no code, and shows the currency of the workbook's locale
/// (`TRAME-339`). A peer of version 10 would show that currency on every
/// cell. The raised version keeps such a peer from opening the workbook
/// (`TRAME-340`).
pub(super) fn currency_v11(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 9 to 10: a cell style may hold a grouping, its last field
/// (`TRAME-329`).
///
/// The step rewrites nothing but the register. A version-9 style lacks the
/// last byte, and the reader takes it as no grouping, the family default
/// that version 9 drew (`TRAME-334`). A peer of version 9 would draw a
/// grouped number ungrouped. The raised version keeps such a peer from
/// opening the workbook (`TRAME-335`).
pub(super) fn grouping_v10(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 8 to 9: a cell with no stored alignment sits at the bottom
/// (`TRAME-326`), where a version-8 build drew it in the middle.
///
/// The step writes the middle into the defaults map, so every cell of an
/// older workbook keeps the place it showed (`TRAME-328`). A cell that
/// stores an alignment keeps its byte. A peer of version 8 would draw a
/// stored bottom as the middle: the raised version keeps such a peer from
/// opening the workbook.
pub(super) fn middle_base_v9(doc: &LoroDoc) -> Result<(), String> {
    let defaults = doc.get_map(Root::Defaults.as_str());
    if defaults.get(DefaultsKey::VAlign.as_str()).is_none() {
        defaults
            .insert(DefaultsKey::VAlign.as_str(), 1_i64)
            .map_err(|e| e.to_string())?;
    }
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 7 to 8: a cell style may hold a clip, the third wrapping
/// (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. A version-7 style stores
/// overflow or wrap in the byte the wrapping keeps for them, so every cell
/// draws as it did (`TRAME-324`). A peer of version 7 cannot decode a clipped
/// style: the raised version keeps such a peer from opening the workbook
/// (`TRAME-325`).
pub(super) fn clip_v8(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 6 to 7: each sheet may store its frozen pane in `frozen_{sheet}`
/// (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. No version-6 workbook stores a
/// frozen pane, and an absent map freezes nothing, so every sheet scrolls as
/// it did (`TRAME-311`). A peer of version 6 would scroll the frozen rows away
/// and export them unfrozen. The raised version keeps such a
/// peer from opening the workbook (`TRAME-312`).
pub(super) fn frozen_v7(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 5 to 6: each sheet may store its page setup in
/// `page_setup_{sheet}` (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. No version-5 workbook stores a
/// page setup, and an absent map reads as the default format, so every sheet
/// prints as it did (`TRAME-309`). A peer of version 5 would print on A4
/// whatever a sheet stores: the raised version keeps such a peer from
/// opening the workbook (`TRAME-310`).
pub(super) fn page_setup_v6(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 4 to 5: a block delete hides its lines under one register of
/// `line_hidden_{sheet}` (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. No version-4 workbook hides a
/// line, so the map starts empty and every line stays shown. A peer of
/// version 4 would show each line a register hides: the raised version keeps
/// such a peer from opening the workbook (`TRAME-306`).
pub(super) fn hidden_lines_v5(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 3 to 4: the `hidden_sheets` map joins the roots
/// (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. No version-3 workbook hides a
/// sheet, so the map starts empty and every sheet stays shown. A peer of
/// version 3 would show a sheet a version-4 peer hides: the raised version
/// keeps such a peer from opening the workbook (`TRAME-IO-015`).
pub(super) fn hidden_sheets_v4(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 1 to 2: a line a write adds takes a derived uid
/// (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. A version-1 element is a bare
/// minted uid, and its element id is that uid. A version-1 reference carries
/// no element id, so it binds to that element, which no derived uid can equal.
/// `line_gen_{sheet}` starts empty: no line of a version-1 workbook was derived
/// (`TRAME-272`).
pub(super) fn line_elements_v2(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 2 to 3: `meta` carries the workbook's locale
/// (`ambre-spec-locale.md`).
///
/// The step rewrites nothing but the register. A version-2 workbook names no
/// locale, and an absent key reads as none (`LOCALE-013`), so no cell, date or
/// formula moves (`LOCALE-009`).
pub(super) fn document_locale_v3(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}
