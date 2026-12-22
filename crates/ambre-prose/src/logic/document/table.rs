//! The two table attributes: the column widths and the merged regions
//! (`features/ambre-spec-prose-tables.md`).

use super::FieldValues;
use super::containers::map_read;
use super::keys::{AttrKey, RegionKey};
use super::tree::attrs_read;
use ambre_bus::app::grid::Row;
use ambre_core::index::Len;
use ambre_core::{PrintLength, Pt, StoredAsI64};

use crate::message::TablePlace;
use loro::{LoroMap, LoroMovableList, LoroTree, LoroValue, TreeID};

/// The width a column takes when the command that makes it names none
/// (`PROSE-FEAT-232`): one inch.
pub const DEFAULT_COLUMN_WIDTH: PrintLength<Pt> = PrintLength::<Pt>::new(72.0);

/// A table's column widths list, or `None` when the table carries none.
#[must_use]
pub(crate) fn col_widths_read(tree: &LoroTree, table: &TreeID) -> Option<LoroMovableList> {
    attrs_read(tree, table)?
        .get(AttrKey::ColWidths)
        .and_then(|value| value.into_container().ok())
        .and_then(|container| container.into_movable_list().ok())
}

/// A table's column widths, in points, in column order. A stored width that
/// is not a finite number reads as absent, and takes the default width.
#[must_use]
pub(crate) fn col_widths(tree: &LoroTree, table: &TreeID) -> Vec<PrintLength<Pt>> {
    let Some(list) = col_widths_read(tree, table) else {
        return Vec::new();
    };
    (0..list.len())
        .map(|index| {
            let stored = match list.get(index).and_then(|v| v.into_value().ok()) {
                Some(LoroValue::Double(n)) => Some(PrintLength::<Pt>::new(n as f32)),
                Some(LoroValue::I64(n)) => Some(PrintLength::<Pt>::new(n as f32)),
                _ => None,
            };
            stored
                .filter(|width| width.is_finite())
                .unwrap_or(DEFAULT_COLUMN_WIDTH)
        })
        .collect()
}

/// A table's region map, or `None` when the table carries none.
#[must_use]
pub(crate) fn merged_read(tree: &LoroTree, table: &TreeID) -> Option<LoroMap> {
    map_read(&attrs_read(tree, table)?, AttrKey::Merged)
}

/// One merged region as the document holds it: two corners and a stamp,
/// never a span (`PROSE-009`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Region {
    pub anchor: TreeID,
    pub extent: TreeID,
    pub stamp: ambre_core::LamportStamp,
}

/// Every region a table's map holds, in anchor order. An entry whose record
/// does not read is left out: it names no rectangle.
#[must_use]
pub(crate) fn regions(tree: &LoroTree, table: &TreeID) -> Vec<Region> {
    let Some(map) = merged_read(tree, table) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    map.for_each(|key, value| {
        let Ok(LoroValue::Map(record)) = value.into_value() else {
            return;
        };
        let Ok(anchor) = TreeID::try_from(key) else {
            return;
        };
        let record = FieldValues::<RegionKey>::new(&record);
        let extent = match record.get(RegionKey::Extent) {
            Some(LoroValue::String(text)) => TreeID::try_from(text.as_str()).ok(),
            _ => None,
        };
        let stamp = match record.get(RegionKey::Stamp) {
            Some(LoroValue::I64(n)) => ambre_core::LamportStamp::from_i64(*n),
            _ => ambre_core::LamportStamp::default(),
        };
        if let Some(extent) = extent {
            out.push(Region {
                anchor,
                extent,
                stamp,
            });
        }
    });
    out.sort_by_key(|region| region.anchor);
    out
}

/// A small count or code a table attribute holds, whichever number shape it
/// was written in.
fn small_number(tree: &LoroTree, table: &TreeID, key: AttrKey) -> Option<i64> {
    match attrs_read(tree, table)?.get(key)?.into_value().ok()? {
        LoroValue::I64(n) => Some(n),
        LoroValue::Double(n) if n.is_finite() => Some(n as i64),
        _ => None,
    }
}

/// Where a table sits in the text column. An absent or unknown code reads
/// left (`PROSE-FEAT-421`).
#[must_use]
pub(crate) fn table_place(tree: &LoroTree, table: &TreeID) -> TablePlace {
    small_number(tree, table, AttrKey::TablePlace)
        .and_then(|code| u8::try_from(code).ok())
        .and_then(TablePlace::from_code)
        .unwrap_or(TablePlace::Left)
}

/// How many rows at the top of a table repeat on each page. An absent or
/// negative count reads none (`PROSE-FEAT-416`).
#[must_use]
pub(crate) fn header_rows(tree: &LoroTree, table: &TreeID) -> Len<Row> {
    small_number(tree, table, AttrKey::HeaderRows)
        .and_then(|count| u32::try_from(count).ok())
        .map_or(Len::<Row>::ZERO, Len::<Row>::new)
}
