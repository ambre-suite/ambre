//! The cells of the active sheet a remote batch moved, removed or added, read
//! from the layout change of the batch (`TRAME-282`).

use crate::logic::document::{AxisChange, CellKey, Element, LayoutChange};
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::formula::text::{CellText, StoredForm};
use crate::logic::hash::HashSet;
use crate::logic::line_cells::{self};
use crate::logic::*;
use ambre_core::index::{Axis, Len};

/// The cells a layout change moved. A row edit moves the rows from the first
/// one it reached to the last row of the longer layout. It moves them across
/// the columns either layout used. A column edit moves the columns the same
/// way. A cell past both layouts is empty before and after.
pub(super) fn moved_cells(change: &LayoutChange, index: &SheetIndex) -> Vec<CellRect> {
    // The longer of the two layouts of one axis.
    fn longest<L: Axis>(now: Len<L>, axis: &AxisChange<L>) -> Len<L> {
        now.max(now.saturating_sub(Len::<L>::of(axis.added.len())) + Len::<L>::of(axis.gone.len()))
    }
    let (Some(last_row), Some(last_col)) = (
        longest(index.row_len(), &change.rows).last(),
        longest(index.col_len(), &change.cols).last(),
    ) else {
        return Vec::new();
    };
    let corner = CellPos::new(last_row, last_col);
    let from_row = change
        .rows
        .first
        .filter(|row| *row <= last_row)
        .map(|row| CellRect::spanning(CellPos::new(row, Pos::<Col>::ZERO), corner));
    let from_col = change
        .cols
        .first
        .filter(|col| *col <= last_col)
        .map(|col| CellRect::spanning(CellPos::new(Pos::<Row>::ZERO, col), corner));
    from_row.into_iter().chain(from_col).collect()
}

/// What a batch did to the active sheet's lines.
pub(super) enum BatchLayout {
    /// The batch left them as they were.
    Kept,
    /// The batch moved them, and each line it removed and added again kept
    /// its element.
    Moved(LayoutChange),
    /// The layout was read from the lists, and only a reseed carries the
    /// engine across it.
    Read,
}

/// The engine cells of the active sheet on the lines `change` removed. Each
/// gone line is crossed with every line of the other axis before the batch.
/// That axis held what `index` shows, less what the batch added, plus what it
/// removed.
pub(super) fn gone_cells(change: &LayoutChange, index: &SheetIndex) -> HashSet<CellId> {
    fn before<L: Axis>(now: &[Uid], axis: &AxisChange<L>) -> Vec<Uid> {
        let added: HashSet<&Uid> = axis.added.iter().collect();
        now.iter()
            .filter(|uid| !added.contains(uid))
            .chain(&axis.gone)
            .copied()
            .collect()
    }
    let mut cells = HashSet::default();
    if !change.rows.gone.is_empty() {
        let cols = before(index.cols().lines().as_slice(), &change.cols);
        for &row in &change.rows.gone {
            cells.extend(
                cols.iter()
                    .map(|&col| CellId::bound(ACTIVE_SHEET, row, col)),
            );
        }
    }
    if !change.cols.gone.is_empty() {
        let rows = before(index.rows().lines().as_slice(), &change.rows);
        for &col in &change.cols.gone {
            cells.extend(
                rows.iter()
                    .map(|&row| CellId::bound(ACTIVE_SHEET, row, col)),
            );
        }
    }
    cells
}

/// The engine cells of the active sheet that a line `change` added crosses.
/// Each added row meets every column `index` shows, and each added column
/// every other row.
pub(super) fn added_cells(change: &LayoutChange, index: &SheetIndex) -> Vec<CellId> {
    let rows = index.rows().lines();
    let cols = index.cols().lines();
    let mut cells = Vec::new();
    for &row in &change.rows.added {
        cells.extend(
            cols.iter()
                .map(|&col| CellId::bound(ACTIVE_SHEET, row, col)),
        );
    }
    let added_rows: HashSet<&Uid> = change.rows.added.iter().collect();
    for &col in &change.cols.added {
        cells.extend(
            rows.iter()
                .filter(|row| !added_rows.contains(row))
                .map(|&row| CellId::bound(ACTIVE_SHEET, row, col)),
        );
    }
    cells
}

/// The text of each cell a line `change` added crosses, read from `by`, the
/// index by line of the active sheet's cells. Each added row meets each
/// column it holds a key under, and each added column every other row. An
/// empty text is left out. `index` holds no hidden element, so each line sits
/// on one element and each cell under one key.
pub(super) fn restored_texts(
    change: &LayoutChange,
    index: &SheetIndex,
    by: Option<&line_cells::ByLine>,
) -> Vec<(CellId, CellText<StoredForm>)> {
    let Some(by) = by else {
        return Vec::new();
    };
    let text = |value: &LoroValue| match value {
        LoroValue::String(text) if !text.is_empty() => {
            Some(CellText::<StoredForm>::new(text.to_string()))
        }
        _ => None,
    };
    let mut cells = Vec::new();
    for &row in &change.rows.added {
        let Some(element) = index.row_pos(&row).and_then(|at| index.rows().element(at)) else {
            continue;
        };
        for (col, value) in by.row(&element) {
            let (Some(_), Some(text)) = (index.cols().pos_of_element(col), text(value)) else {
                continue;
            };
            cells.push((CellId::bound(ACTIVE_SHEET, row, col.uid), text));
        }
    }
    if change.cols.added.is_empty() {
        return cells;
    }
    let added_rows: HashSet<&Uid> = change.rows.added.iter().collect();
    for &col in &change.cols.added {
        let Some(element) = index.col_pos(&col).and_then(|at| index.cols().element(at)) else {
            continue;
        };
        for (at, row) in index.rows().lines().iter_enumerated() {
            if added_rows.contains(row) {
                continue;
            }
            let Some(row_element) = index.rows().element(at) else {
                continue;
            };
            if let Some(text) = by.get(&row_element, &element).and_then(text) {
                cells.push((CellId::bound(ACTIVE_SHEET, *row, col), text));
            }
        }
    }
    cells
}

/// The keys a cell under an element `change` removed may sit under. Each
/// removed element of one axis meets each element of the other, live or
/// removed by the same batch.
pub(super) fn left_under(change: &LayoutChange, index: &SheetIndex) -> Vec<CellKey> {
    let mut keys = Vec::new();
    // Each side is listed only when the other axis lost an element. A list
    // of every row costs one read per row of the sheet.
    if !change.rows.removed.is_empty() {
        let cols: Vec<Element> = index
            .cols()
            .lines()
            .iter_enumerated()
            .flat_map(|(pos, _)| index.cols().elements_at(pos))
            .chain(change.cols.removed.iter().copied())
            .collect();
        for &row in &change.rows.removed {
            keys.extend(cols.iter().map(|&col| CellKey::of(row, col)));
        }
    }
    if !change.cols.removed.is_empty() {
        let rows = index
            .rows()
            .lines()
            .iter_enumerated()
            .flat_map(|(pos, _)| index.rows().elements_at(pos));
        for row in rows {
            keys.extend(change.cols.removed.iter().map(|&col| CellKey::of(row, col)));
        }
    }
    keys
}

/// The text the cell at `at` shows: what its one stored key holds, or the
/// empty text when no key holds a string. `None` when two keys sit on the
/// cell, which a reseed leaves out of the engine (`TRAME-279`).
pub(super) fn shown_text(
    map: &loro::LoroMap,
    index: &SheetIndex,
    at: CellPos,
) -> Option<CellText<StoredForm>> {
    if !index.holds_hidden() {
        return Some(match index.key_at(at) {
            Some(key) => text_under(map, &key),
            None => CellText::<StoredForm>::new(String::new()),
        });
    }
    let mut held = index
        .keys_at(at)
        .into_iter()
        .filter_map(|key| map.get(key.as_str()));
    let first = held.next();
    if held.next().is_some() {
        return None;
    }
    let text = match first.map(|value| value.get_deep_value()) {
        Some(LoroValue::String(text)) => text.to_string(),
        _ => String::new(),
    };
    Some(CellText::<StoredForm>::new(text))
}

/// The text the key `key` holds, or the empty text when it holds no string.
pub(super) fn text_under(map: &loro::LoroMap, key: &CellKey) -> CellText<StoredForm> {
    let text = match map.get(key.as_str()).map(|value| value.get_deep_value()) {
        Some(LoroValue::String(text)) => text.to_string(),
        _ => String::new(),
    };
    CellText::<StoredForm>::new(text)
}
