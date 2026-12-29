//! The cells of a move: their texts, their styles, their links, and the
//! formulas that read either place.

use loro::LoroValue;

use super::super::cells::{SheetLines, cell_value, text_at};
use super::super::*;
use super::writes::{Step, Writes};
use crate::logic::document::CellKey;
use crate::logic::formula::relocate::{Reader, Relocation, relocate};
use crate::logic::formula::{SheetQualifier, render};

impl TrameState {
    /// What each cell of `rect` holds in the map `root` of `sheet`, row by
    /// row.
    pub(super) fn held_in(
        &self,
        root: SheetRoot,
        sheet: &Id<Sheet>,
        index: &SheetIndex,
        rect: CellRect,
    ) -> Vec<(CellPos, LoroValue)> {
        let map = self.sheet_map(root, sheet);
        let mut held = Vec::new();
        if !map.is_empty() {
            for at in used_cells(index, rect) {
                if let Some(value) = cell_value(&map, index, at) {
                    held.push((at, value));
                }
            }
        }
        held
    }

    /// `text`, a stored formula `reader` places, rewritten for the move `by`.
    /// `None` when the move leaves it as it is, or when it is no formula.
    pub(super) fn relocated(
        &self,
        text: &str,
        by: &Relocation<'_>,
        reader: Reader<'_>,
        lines: &SheetLines<'_>,
    ) -> Option<String> {
        let expr = parse_formula(text.strip_prefix('=')?).ok()?;
        let after = self.relocated_expr(expr, by, reader, lines)?;
        Some(format!("={}", render::render(&after)))
    }

    /// [`relocated`](Self::relocated) for a parsed text.
    pub(super) fn relocated_expr(
        &self,
        expr: Expr,
        by: &Relocation<'_>,
        reader: Reader<'_>,
        lines: &SheetLines<'_>,
    ) -> Option<Expr> {
        relocate(expr, by, reader, &|q: Option<&SheetQualifier>| {
            let sheet = match q {
                None => self.sheet_named(reader.before?)?,
                Some(SheetQualifier::Id(id)) => self.sheet_named(id)?,
                Some(SheetQualifier::Name(name)) => {
                    let idx = self.engine_sheet_by_name.get(&name.key())?;
                    self.sheets_by_idx.get(idx.to_usize())?
                }
            };
            Some((sheet, lines.of(sheet, None)?))
        })
    }

    /// The live sheet `id` names, as this state holds it.
    fn sheet_named(&self, id: &Id<Sheet>) -> Option<&Id<Sheet>> {
        let idx = self.engine_sheet_by_id.get(id)?;
        self.sheets_by_idx.get(idx.to_usize())
    }

    /// Read what the formulas outside both rectangles become (`TRAME-384`).
    ///
    /// The engine names the formulas that read a cell of either rectangle,
    /// and those that read positions, a range among them. So the walk costs
    /// the readers and never the workbook. A formula of a
    /// removed line is one the engine does not hold: it is read too, since an
    /// undo may bring the line back. An engine that left a cell out names
    /// too few, and every formula is read.
    pub(super) fn move_readers(
        &self,
        by: &Relocation<'_>,
        from_index: &SheetIndex,
        lines: &SheetLines<'_>,
        writes: &mut Writes,
    ) {
        #[cfg(test)]
        let narrowed = self.structural_path == structural::StructuralPath::Carry;
        #[cfg(not(test))]
        let narrowed = true;
        let narrowed = narrowed && !self.engine_holds_a_skip();
        let mut reach = Vec::new();
        if narrowed {
            let mut cells: HashSet<CellId> = HashSet::default();
            for (sheet, index, rect) in [
                (by.from_sheet, from_index, by.from),
                (by.to_sheet, by.to_index, by.to),
            ] {
                let Some(&at_sheet) = self.engine_sheet_by_id.get(sheet) else {
                    continue;
                };
                for at in used_cells(index, rect) {
                    if let Some((row, col)) = index.resolve(at) {
                        cells.insert(CellId::bound(at_sheet, row, col));
                    }
                }
            }
            reach = self.engine.structural_reach(&cells);
        }
        for (n, sheet) in self.sheets_by_idx.iter().enumerate() {
            let Some(index) = lines.of(sheet, None) else {
                continue;
            };
            let map = self.sheet_map(SheetRoot::Cells, sheet);
            let mut keys: Vec<CellKey> = Vec::new();
            if narrowed {
                for cell in reach.iter().filter(|cell| cell.sheet.to_usize() == n) {
                    keys.extend(self.fed_text(*cell, sheet, index).map(|(key, _)| key));
                }
                keys.extend(self.unplaced.get(sheet).into_iter().flatten().cloned());
                for axis in [document::schema::Axis::Row, document::schema::Axis::Col] {
                    let held = index.held_elements(axis);
                    if !held.is_empty() {
                        let by_line = line_cells::read(&self.lines);
                        keys.extend(by_line.keys_on(SheetRoot::Cells, sheet, axis, &held));
                    }
                }
            } else {
                keys.extend(map.keys().filter_map(|key| CellKey::read(&key)));
            }
            // The reach comes out of a hash set. In key order, one move writes
            // the same operations on every run.
            keys.sort_unstable();
            let reader = Reader::cell(sheet, sheet);
            for key in keys {
                // A cell of either rectangle is the move's own to write.
                if key.place_in(index).is_some_and(|(at, _)| {
                    (sheet == by.from_sheet && by.from.contains(at))
                        || (sheet == by.to_sheet && by.to.contains(at))
                }) {
                    continue;
                }
                let after =
                    text_at(&map, &key).and_then(|text| self.relocated(&text, by, reader, lines));
                if let Some(after) = after {
                    writes.add(Step::Put, &map, key.as_str(), after.into());
                }
            }
        }
    }

    /// Read what the cells of the block write at the target, and what both
    /// places lose.
    ///
    /// A moved formula keeps what it reads (`TRAME-391`). A blank of the
    /// block empties its target: a reference that follows it would otherwise
    /// read the value that stood there. A cell with a text brings its style,
    /// as a paste does, and the source keeps its own.
    pub(super) fn move_cells(
        &self,
        by: &Relocation<'_>,
        from_index: &SheetIndex,
        lines: &SheetLines<'_>,
        writes: &mut Writes,
    ) {
        let reader = Reader::cell(by.from_sheet, by.to_sheet);
        // The cells of the target that take a text.
        let mut texts: HashSet<CellPos> = HashSet::default();
        for root in [SheetRoot::Cells, SheetRoot::Links, SheetRoot::CellStyle] {
            let styles = root == SheetRoot::CellStyle;
            let map = self.sheet_map(root, by.to_sheet);
            for (at, mut value) in self.held_in(root, by.from_sheet, from_index, by.from) {
                let Some(at) = by.landing(at) else {
                    continue;
                };
                let Some(key) = by.to_index.key_at(at) else {
                    continue;
                };
                if root == SheetRoot::Cells {
                    texts.insert(at);
                    if let LoroValue::String(text) = &value
                        && let Some(after) = self.relocated(text, by, reader, lines)
                    {
                        value = after.into();
                    }
                } else if styles && !texts.contains(&at) {
                    continue;
                }
                writes.add(Step::Land, &map, key.as_str(), value);
            }
            for (sheet, index, rect) in [
                (by.to_sheet, by.to_index, by.to),
                (by.from_sheet, from_index, by.from),
            ] {
                let map = self.sheet_map(root, sheet);
                if map.is_empty() {
                    continue;
                }
                for at in used_cells(index, rect) {
                    if styles && !texts.contains(&at) {
                        continue;
                    }
                    for key in index.keys_at(at) {
                        if map.get(key.as_str()).is_some() {
                            writes.add(Step::Clear, &map, key.as_str(), LoroValue::Null);
                        }
                    }
                }
                if styles {
                    break;
                }
            }
        }
    }
}

/// The cells of [`used_part`], row by row.
fn used_cells(index: &SheetIndex, rect: CellRect) -> impl Iterator<Item = CellPos> {
    used_part(index, rect)
        .into_iter()
        .flat_map(|part| part.cells())
}

/// The part of `rect` inside the used range of `index`, the only cells that
/// can hold anything. The used range opens on the first cell of the sheet.
pub(in crate::logic) fn used_part(index: &SheetIndex, rect: CellRect) -> Option<CellRect> {
    let used = index.used_range()?;
    used.contains(rect.top_left).then(|| {
        CellRect::spanning(
            rect.top_left,
            CellPos::new(
                rect.bottom_right.row.min(used.bottom_right.row),
                rect.bottom_right.col.min(used.bottom_right.col),
            ),
        )
    })
}
