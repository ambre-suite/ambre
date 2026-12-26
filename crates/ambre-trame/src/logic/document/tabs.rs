//! The sheets a workbook holds, and the order of their tabs.

use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Id, Sheet};
use loro::{LoroDoc, LoroValue};

use super::schema::{Root, default_sheet};

/// Every live sheet id, unordered. It is each id the `sheets` CRDT map
/// holds. A map with none reads the default sheet, so the workbook always
/// has one (`TRAME-022`).
pub(in crate::logic) fn live_sheets(doc: &LoroDoc) -> Vec<Id<Sheet>> {
    let stored = stored_sheets(doc);
    if stored.is_empty() {
        return vec![default_sheet()];
    }
    stored
}

/// Every sheet id the `sheets` CRDT map holds, unordered.
pub(in crate::logic) fn stored_sheets(doc: &LoroDoc) -> Vec<Id<Sheet>> {
    match doc.get_map(Root::Sheets.as_str()).get_value() {
        LoroValue::Map(sheets) => sheets.keys().cloned().map(Id::<Sheet>::from_text).collect(),
        _ => Vec::new(),
    }
}

/// Canonical tab-strip order, deterministic on every peer. The implicit
/// default sheet comes first. Then any sheet not yet present in
/// `sheet_order`, sorted by id -- which covers a create whose order op has
/// not merged. Then the explicit `sheet_order` entries that still correspond
/// to a live sheet.
pub(in crate::logic) fn tab_order(doc: &LoroDoc) -> Vec<Id<Sheet>> {
    let mut live = live_sheets(doc);
    let mut listed: Vec<Id<Sheet>> = Vec::new();
    if let LoroValue::List(items) = doc.get_movable_list(Root::SheetOrder.as_str()).get_value() {
        for item in items.iter() {
            let LoroValue::String(id) = item else {
                continue;
            };
            let id = Id::<Sheet>::from_text(id.to_string());
            // Two peers materializing the order at once can both list one id:
            // the first occurrence is its position, every later one is ignored.
            if let Some(at) = live.iter().position(|sheet| *sheet == id) {
                live.swap_remove(at);
                listed.push(id);
            }
        }
    }
    // Default sheet first, the rest by id for a stable, peer-independent order.
    let default = default_sheet();
    live.sort_by(|a, b| (*b == default).cmp(&(*a == default)).then_with(|| a.cmp(b)));
    live.extend(listed);
    live
}
