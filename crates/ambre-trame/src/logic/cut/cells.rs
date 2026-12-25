//! The cells of a move: their texts, their styles, their links, and the
//! formulas that read either place.

use loro::LoroValue;

use super::super::cells::{SheetLines, cell_value};
use super::super::sheets::is_formula;
use super::super::*;
use crate::logic::document::CellKey;
use crate::logic::formula::relocate::{Reader, Relocation, relocate};
use crate::logic::formula::{SheetQualifier, render};

/// One stored formula to write: its sheet, its key and its new text.
type Rewritten = (Id<Sheet>, CellKey, String);

impl TrameState {
    /// The cells of `rect` that hold a text on `sheet`, each with its text,
    /// row by row.
    pub(super) fn texts_in(
        &self,
        sheet: &Id<Sheet>,
        index: &SheetIndex,
        rect: CellRect,
    ) -> Vec<(CellPos, String)> {
        self.held_in(SheetRoot::Cells, sheet, index, rect)
            .into_iter()
            .filter_map(|(at, value)| match value {
                LoroValue::String(text) => Some((at, text.to_string())),
                _ => None,
            })
            .collect()
    }

    /// What each cell of `rect` holds in the map `root` of `sheet`.
    fn held_in(
        &self,
        root: SheetRoot,
        sheet: &Id<Sheet>,
        index: &SheetIndex,
        rect: CellRect,
    ) -> Vec<(CellPos, LoroValue)> {
        let map = self.doc.get_map(SheetContainer::of(root, sheet).as_str());
        if map.is_empty() {
            return Vec::new();
        }
        let mut held = Vec::new();
        for at in used_cells(index, rect) {
            if let Some(value) = cell_value(&map, index, at) {
                held.push((at, value));
            }
        }
        held
    }

    /// What each cell of `rect` stores, by the uids of its two lines.
    pub(super) fn texts_by_line(
        &self,
        sheet: &Id<Sheet>,
        index: &SheetIndex,
        rect: CellRect,
    ) -> Vec<(Uid, Uid, LoroValue)> {
        self.held_in(SheetRoot::Cells, sheet, index, rect)
            .into_iter()
            .filter_map(|(at, value)| {
                let (row, col) = index.resolve(at)?;
                Some((row, col, value))
            })
            .collect()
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

    /// Every formula outside both rectangles whose text the move changes,
    /// with its new text (`TRAME-384`).
    ///
    /// The engine names the formulas that read a cell of either rectangle,
    /// and those that read positions, a range among them. So the walk costs
    /// the readers and never the workbook. A formula of a
    /// removed line is one the engine does not hold: it is read too, since an
    /// undo may bring the line back. An engine that left a cell out names
    /// too few, and every formula is read.
    pub(super) fn relocated_readers(
        &self,
        by: &Relocation<'_>,
        from_index: &SheetIndex,
        lines: &SheetLines<'_>,
    ) -> Vec<Rewritten> {
        let mut texts: Vec<Rewritten> = Vec::new();
        #[cfg(test)]
        let narrowed = self.structural_path == structural::StructuralPath::Carry;
        #[cfg(not(test))]
        let narrowed = true;
        if !narrowed || self.engine_holds_a_skip() {
            for sheet in &self.sheets_by_idx {
                texts.extend(self.formulas_of(sheet));
            }
        } else {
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
            texts.extend(
                self.engine
                    .structural_reach(&cells)
                    .into_iter()
                    .filter_map(|cell| self.engine_cell_text(cell, lines)),
            );
            for sheet in &self.sheets_by_idx {
                let mut keys: Vec<CellKey> = self
                    .unplaced
                    .get(sheet)
                    .into_iter()
                    .flatten()
                    .cloned()
                    .collect();
                if let Some(index) = lines.of(sheet, None) {
                    for axis in [document::schema::Axis::Row, document::schema::Axis::Col] {
                        let held = index.held_elements(axis);
                        if !held.is_empty() {
                            let by_line = line_cells::read(&self.lines);
                            keys.extend(by_line.keys_on(SheetRoot::Cells, sheet, axis, &held));
                        }
                    }
                }
                if keys.is_empty() {
                    continue;
                }
                let map = self
                    .doc
                    .get_map(SheetContainer::of(SheetRoot::Cells, sheet).as_str());
                texts.extend(keys.into_iter().filter_map(|key| {
                    match map.get(key.as_str()).map(|v| v.get_deep_value()) {
                        Some(LoroValue::String(text)) => {
                            Some((sheet.clone(), key, text.to_string()))
                        }
                        _ => None,
                    }
                }));
            }
        }
        // A text met twice is rewritten twice from what it read before the
        // move, to the same end.
        texts
            .into_iter()
            .filter_map(|(sheet, key, text)| {
                // A cell of either rectangle is the move's own to write.
                let at = lines
                    .of(&sheet, None)
                    .and_then(|index| index.place(key.as_str()));
                if let Some((at, _)) = at
                    && ((sheet == *by.from_sheet && by.from.contains(at))
                        || (sheet == *by.to_sheet && by.to.contains(at)))
                {
                    return None;
                }
                let after = self.relocated(&text, by, Reader::cell(&sheet, &sheet), lines)?;
                Some((sheet, key, after))
            })
            .collect()
    }

    /// Every stored formula of `sheet`.
    fn formulas_of(&self, sheet: &Id<Sheet>) -> Vec<Rewritten> {
        let LoroValue::Map(cells) = self
            .doc
            .get_map(SheetContainer::of(SheetRoot::Cells, sheet).as_str())
            .get_value()
        else {
            return Vec::new();
        };
        cells
            .iter()
            .filter(|(_, value)| is_formula(value))
            .filter_map(|(key, value)| match value {
                LoroValue::String(text) => {
                    Some((sheet.clone(), CellKey::read(key)?, text.to_string()))
                }
                _ => None,
            })
            .collect()
    }

    /// Where the document holds the cell the engine names `cell`, and its
    /// text. Every reader takes the first key the map holds (`TRAME-279`).
    fn engine_cell_text(&self, cell: CellId, lines: &SheetLines<'_>) -> Option<Rewritten> {
        let sheet = self.sheets_by_idx.get(cell.sheet.to_usize())?;
        let index = lines.of(sheet, None)?;
        let at = index.pos_of(&cell.row_uid()?, &cell.col_uid()?)?;
        let map = self
            .doc
            .get_map(SheetContainer::of(SheetRoot::Cells, sheet).as_str());
        index.keys_at(at).into_iter().find_map(|key| {
            match map.get(key.as_str()).map(|v| v.get_deep_value()) {
                Some(LoroValue::String(text)) => Some((sheet.clone(), key, text.to_string())),
                _ => None,
            }
        })
    }

    /// Write the cells of the block at the target and clear the source.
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
    ) {
        let reader = Reader::cell(by.from_sheet, by.to_sheet);
        let texts: Vec<(CellPos, String)> = self
            .texts_in(by.from_sheet, from_index, by.from)
            .into_iter()
            .filter_map(|(at, text)| {
                let after = self.relocated(&text, by, reader, lines).unwrap_or(text);
                Some((by.landing(at)?, after))
            })
            .collect();
        // Row by row, as `held_in` reads them, so a search finds each one.
        let styles: Vec<(CellPos, LoroValue)> = self
            .held_in(SheetRoot::CellStyle, by.from_sheet, from_index, by.from)
            .into_iter()
            .filter_map(|(at, style)| Some((by.landing(at)?, style)))
            .collect();
        let links: Vec<(CellPos, LoroValue)> = self
            .held_in(SheetRoot::Links, by.from_sheet, from_index, by.from)
            .into_iter()
            .filter_map(|(at, link)| Some((by.landing(at)?, link)))
            .collect();

        for root in [SheetRoot::Cells, SheetRoot::Links] {
            self.clear_cells(root, by.from_sheet, from_index, by.from);
            self.clear_cells(root, by.to_sheet, by.to_index, by.to);
        }
        let target = |root| {
            self.doc
                .get_map(SheetContainer::of(root, by.to_sheet).as_str())
        };
        let (cells, styled) = (target(SheetRoot::Cells), target(SheetRoot::CellStyle));
        for (at, text) in texts {
            let Some(key) = by.to_index.key_at(at) else {
                continue;
            };
            let _ = cells.insert(key.as_str(), text.as_str());
            self.clear_cells(
                SheetRoot::CellStyle,
                by.to_sheet,
                by.to_index,
                CellRect::cell(at),
            );
            if let Ok(n) =
                styles.binary_search_by_key(&(at.row, at.col), |(at, _)| (at.row, at.col))
            {
                let _ = styled.insert(key.as_str(), styles[n].1.clone());
            }
        }
        for (at, link) in links {
            if let Some(key) = by.to_index.key_at(at) {
                let _ = target(SheetRoot::Links).insert(key.as_str(), link);
            }
        }
    }

    /// Take every key of `rect` out of the map `root` of `sheet`, under each
    /// live element of its lines (`TRAME-279`).
    fn clear_cells(&self, root: SheetRoot, sheet: &Id<Sheet>, index: &SheetIndex, rect: CellRect) {
        let map = self.doc.get_map(SheetContainer::of(root, sheet).as_str());
        if map.is_empty() {
            return;
        }
        for at in used_cells(index, rect) {
            for key in index.keys_at(at) {
                if map.get(key.as_str()).is_some() {
                    let _ = map.delete(key.as_str());
                }
            }
        }
    }
}

/// The cells of [`used_part`], row by row.
fn used_cells(index: &SheetIndex, rect: CellRect) -> Vec<CellPos> {
    let mut cells = Vec::new();
    if let Some(part) = used_part(index, rect) {
        cells.extend(part.cells());
    }
    cells
}

/// The part of `rect` inside the used range of `index`, the only cells that
/// can hold anything.
pub(super) fn used_part(index: &SheetIndex, rect: CellRect) -> Option<CellRect> {
    let used = index.used_range()?;
    used.overlaps(rect).then(|| {
        CellRect::spanning(
            CellPos::new(
                rect.top_left.row.max(used.top_left.row),
                rect.top_left.col.max(used.top_left.col),
            ),
            CellPos::new(
                rect.bottom_right.row.min(used.bottom_right.row),
                rect.bottom_right.col.min(used.bottom_right.col),
            ),
        )
    })
}
