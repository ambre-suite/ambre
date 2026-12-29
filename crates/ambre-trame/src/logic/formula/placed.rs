//! The cells a table works out, beside the stored ones.
//!
//! A pivot table covers a block of cells and stores none of them. Its block
//! stands here, by position, and a read of a cell with nothing stored comes
//! to it (`PIVOT-012`). The document never holds such a value.

use std::collections::BTreeMap;
use std::rc::Rc;

use ambre_bus::{CellPos, CellRect, Col, Row};
use ambre_core::id::{Id, Pivot};
use ambre_core::index::{Len, Pos};

use super::engine::FormulaEngine;
use super::types::{ACTIVE_SHEET, AxisId, CellId, CellValue, EngineSheet};
use crate::logic::document::SheetIndex;
use crate::logic::hash::{HashMap, HashSet};

/// The values of a block, each worked out when a reader asks for it.
pub(in crate::logic) trait WorkedOut {
    /// The value `down` rows and `right` columns from the corner.
    fn value(&self, down: Len<Row>, right: Len<Col>) -> CellValue;
}

/// The cells one table covers.
#[derive(Clone)]
pub(in crate::logic) struct Block {
    pub(in crate::logic) sheet: Pos<EngineSheet>,
    pub(in crate::logic) rect: CellRect,
    pub(in crate::logic) cells: Rc<dyn WorkedOut>,
}

/// The blocks of every table. Where two share a cell, the smaller id has it.
#[derive(Default)]
pub(in crate::logic) struct Placed {
    blocks: BTreeMap<Id<Pivot>, Block>,
}

impl Placed {
    /// The value worked out for the cell `at`, `None` when no table covers it.
    pub(in crate::logic) fn at(&self, sheet: Pos<EngineSheet>, at: CellPos) -> Option<CellValue> {
        let block = self
            .blocks
            .values()
            .find(|block| block.sheet == sheet && block.rect.contains(at))?;
        let corner = block.rect.top_left;
        Some(
            block
                .cells
                .value(at.row.len_from(corner.row), at.col.len_from(corner.col)),
        )
    }

    /// The cells each table of `sheet` gives a value.
    pub(in crate::logic) fn rects(
        &self,
        sheet: Pos<EngineSheet>,
    ) -> impl Iterator<Item = CellRect> {
        let blocks = self.blocks.values();
        blocks
            .filter(move |block| block.sheet == sheet)
            .map(|block| block.rect)
    }

    /// `last`, or the last cell a table covers past it. A range of whole
    /// lines reads the used part of a sheet, and a table is part of it.
    pub(super) fn reach(&self, sheet: Pos<EngineSheet>, last: CellPos) -> CellPos {
        self.blocks
            .values()
            .filter(|block| block.sheet == sheet)
            .fold(last, |last, block| {
                CellRect::spanning(last, block.rect.bottom_right).bottom_right
            })
    }

    /// `used` with the cells the tables of `sheet` cover.
    pub(in crate::logic) fn around(
        &self,
        sheet: Pos<EngineSheet>,
        used: Option<CellRect>,
    ) -> Option<CellRect> {
        self.blocks
            .values()
            .filter(|block| block.sheet == sheet)
            .fold(used, |used, block| {
                Some(used.map_or(block.rect, |used| used.union(block.rect)))
            })
    }

    /// The finite numbers the tables work out in `rect`.
    pub(in crate::logic) fn numbers_in(
        &self,
        sheet: Pos<EngineSheet>,
        rect: CellRect,
    ) -> impl Iterator<Item = f64> {
        self.blocks
            .values()
            .filter(move |block| block.sheet == sheet && block.rect.overlaps(rect))
            .flat_map(move |block| block.rect.cells().filter(move |at| rect.contains(*at)))
            .filter_map(move |at| match self.at(sheet, at) {
                Some(CellValue::Number(n)) if n.is_finite() => Some(n),
                _ => None,
            })
    }

    /// Put `block` as the one of `id`, and answer the one it replaces.
    fn put(&mut self, id: &Id<Pivot>, block: Option<Block>) -> Option<Block> {
        match block {
            Some(block) => self.blocks.insert(id.clone(), block),
            None => self.blocks.remove(id),
        }
    }

    fn clear(&mut self) {
        self.blocks.clear();
    }
}

/// What a cell changed since the tables last looked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::logic) enum Touch {
    /// Its formula gives another value.
    Value,
    /// Its text. The cell may be filled now, or empty.
    Text,
}

/// The cells that changed since the tables last looked.
#[derive(Debug, Default, PartialEq, Eq)]
pub(in crate::logic) enum Touched {
    /// No table stands anywhere, so nobody asks.
    #[default]
    Unwatched,
    Cells(HashMap<CellId, Touch>),
    /// The engine started again.
    All,
}

impl Touched {
    /// Whether no cell changed.
    pub(in crate::logic) fn is_empty(&self) -> bool {
        matches!(self, Self::Cells(cells) if cells.is_empty())
    }

    pub(super) fn note(&mut self, cell: CellId, touch: Touch) {
        if let Self::Cells(cells) = self {
            let held = cells.entry(cell).or_insert(touch);
            if touch == Touch::Text {
                *held = touch;
            }
        }
    }
}

impl FormulaEngine {
    /// The cells that changed since the last call. The engine notes them from
    /// this call on.
    pub(in crate::logic) fn take_touched(&mut self) -> Touched {
        match std::mem::replace(&mut self.touched, Touched::Cells(HashMap::default())) {
            Touched::Unwatched => Touched::All,
            touched => touched,
        }
    }

    /// Whether nothing changed since the last call.
    pub(in crate::logic) fn is_quiet(&self) -> bool {
        self.touched.is_empty()
    }

    /// Whether the engine notes no change, since no call asked for one.
    pub(in crate::logic) fn is_unwatched(&self) -> bool {
        self.touched == Touched::Unwatched
    }

    /// Whether the engine started again since the last call.
    pub(in crate::logic) fn restarted(&self) -> bool {
        !matches!(self.touched, Touched::Cells(_))
    }

    /// The value of `at`: the stored one, or the one a table works out there.
    /// Every reader of a cell comes here (`PIVOT-012`).
    pub(in crate::logic) fn value_at(
        &self,
        sheet: Pos<EngineSheet>,
        index: &SheetIndex,
        at: CellPos,
    ) -> Option<CellValue> {
        index
            .resolve(at)
            .and_then(|(row, col)| self.evaluated_value(CellId::bound(sheet, row, col)))
            .or_else(|| self.placed.at(sheet, at))
    }

    /// Stop noting the cells that change: no table is left.
    pub(in crate::logic) fn stop_watching(&mut self) {
        self.touched = Touched::Unwatched;
        self.placed.clear();
    }

    /// Whether the document holds something in `cell`.
    pub(in crate::logic) fn is_filled(&self, cell: CellId) -> bool {
        self.formula_cache.borrow().contains_key(&cell) || self.bytecode.get(&cell).is_some()
    }

    /// The first filled cell of `rect`, row by row. The search reads the
    /// cells of the rectangle, or every stored cell when they are fewer.
    pub(in crate::logic) fn first_filled(
        &self,
        sheet: Pos<EngineSheet>,
        rect: CellRect,
        index: &SheetIndex,
    ) -> Option<CellPos> {
        let cache = self.formula_cache.borrow();
        let area = rect
            .row_count()
            .to_usize()
            .saturating_mul(rect.col_count().to_usize());
        if area <= cache.len() {
            return rect.cells().find(|at| {
                index
                    .resolve(*at)
                    .is_some_and(|(row, col)| self.is_filled(CellId::bound(sheet, row, col)))
            });
        }
        cache
            .keys()
            .chain(self.bytecode.cells())
            .filter(|cell| cell.sheet == sheet)
            .filter_map(|cell| Some(CellPos::new(cell.row.pos(index)?, cell.col.pos(index)?)))
            .filter(|at| rect.contains(*at))
            .min_by_key(|at| (at.row, at.col))
    }

    /// Give the table `id` its block, or take it away, and compute again each
    /// formula that reads a cell it covers or covered (`PIVOT-012`). `left`
    /// holds the cells whose lines stood under it.
    pub(in crate::logic) fn place(
        &mut self,
        id: &Id<Pivot>,
        block: Option<Block>,
        left: &[CellRect],
        indices: &HashMap<Pos<EngineSheet>, SheetIndex>,
    ) {
        let sheet = block.as_ref().map(|block| block.sheet);
        let sheet = sheet.or_else(|| Some(self.placed.blocks.get(id)?.sheet));
        let left = left.iter().filter_map(|rect| Some((sheet?, *rect)));
        let regions: Vec<(Pos<EngineSheet>, CellRect)> = block
            .iter()
            .map(|block| (block.sheet, block.rect))
            .chain(
                self.placed
                    .put(id, block.clone())
                    .map(|old| (old.sheet, old.rect)),
            )
            .chain(left)
            .collect();
        if regions.is_empty() {
            return;
        }
        self.moved();
        let mut readers: HashSet<CellId> = HashSet::default();
        for (sheet, rect) in regions {
            if sheet == ACTIVE_SHEET {
                // The two corners are enough: the view repaints the rectangle
                // around the cells that changed.
                for at in [rect.top_left, rect.bottom_right] {
                    self.changed.insert(CellId::new(
                        sheet,
                        AxisId::Virtual(at.row),
                        AxisId::Virtual(at.col),
                    ));
                }
            }
            readers.extend(self.readers_of(sheet, rect, indices));
        }
        if readers.is_empty() {
            return;
        }
        self.dirty.extend(readers);
        self.compute_dirty_closure(indices);
    }

    /// Every formula that reads a cell of `rect`, directly or through others.
    pub(in crate::logic) fn readers_of(
        &self,
        sheet: Pos<EngineSheet>,
        rect: CellRect,
        indices: &HashMap<Pos<EngineSheet>, SheetIndex>,
    ) -> HashSet<CellId> {
        let Some(index) = indices.get(&sheet) else {
            return HashSet::default();
        };
        let first = self.deps.readers_in(sheet, rect, index);
        let mut all = self.deps.collect_dirty_from(&first, indices);
        all.extend(first);
        all
    }
}
