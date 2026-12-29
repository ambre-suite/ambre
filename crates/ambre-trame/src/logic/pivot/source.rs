//! The cells a pivot table reads, and where they end.

use std::borrow::Cow;
use std::cell::Ref;

use ambre_bus::{CellPos, CellRect, Col, Row};
use ambre_core::index::{Len, Pos, Span};

use super::pass::Source;
use super::settings::{Settings, SourceCol, SourceRow};
use super::total::is_empty;
use crate::logic::document::columns::col_to_alpha;
use crate::logic::document::{SheetIndex, Uid};
use crate::logic::formula::engine::FormulaEngine;
use crate::logic::formula::types::{CellBytecode, CellId, CellValue, EngineSheet};
use crate::logic::hash::HashMap;
pub(in crate::logic) use crate::message::SourceGrows as Grows;

/// The range a pivot table reads, its titles in the first row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::logic) struct Range {
    pub(in crate::logic) sheet: Pos<EngineSheet>,
    pub(in crate::logic) rect: CellRect,
    pub(in crate::logic) grows: Grows,
}

impl Range {
    /// The columns of the sheet the settings read.
    pub(super) fn used(self, settings: &Settings) -> Vec<Pos<Col>> {
        let fields = settings.rows.iter().chain(settings.columns.iter());
        fields
            .map(|field| field.column)
            .chain(settings.measures.iter().map(|measure| measure.column))
            .chain(settings.filters.iter().map(|filter| filter.column))
            .map(|column| self.column(column))
            .collect()
    }

    fn column(self, column: Pos<SourceCol>) -> Pos<Col> {
        self.rect.top_left.col + Len::new(column.get())
    }

    /// The last row that counts (`PIVOT-015`). A source that grows takes each
    /// row filled under it, up to the first empty one or the first total.
    /// Only a stored cell fills a row: a table right under its source would
    /// else count itself.
    pub(super) fn last_row(self, engine: &FormulaEngine, index: &SheetIndex) -> Pos<Row> {
        let mut last = self.rect.bottom_right.row;
        if self.grows == Grows::No {
            return last;
        }
        while last.next() < index.row_len().as_end() {
            let next = last.next();
            if self.is_blank(engine, index, next) || self.is_total(engine, index, next) {
                break;
            }
            last = next;
        }
        last
    }

    fn cells_of(self, index: &SheetIndex, row: Pos<Row>) -> impl Iterator<Item = CellId> {
        self.rect.cols().into_iter().filter_map(move |col| {
            let (row, col) = index.resolve(CellPos::new(row, col))?;
            Some(CellId::bound(self.sheet, row, col))
        })
    }

    pub(super) fn is_blank(
        self,
        engine: &FormulaEngine,
        index: &SheetIndex,
        row: Pos<Row>,
    ) -> bool {
        !self.cells_of(index, row).any(|cell| engine.is_filled(cell))
    }

    /// Whether `row` totals the rows of the source over it (`PIVOT-016`). A
    /// formula in it then reads two of them or more, and nothing of its own
    /// row.
    pub(in crate::logic) fn is_total(
        self,
        engine: &FormulaEngine,
        index: &SheetIndex,
        row: Pos<Row>,
    ) -> bool {
        self.cells_of(index, row)
            .filter_map(|cell| engine.bytecode.get(&cell))
            .any(|code| self.totals(code, index, row))
    }

    fn totals(self, code: &CellBytecode, index: &SheetIndex, own: Pos<Row>) -> bool {
        let above = Span::new(self.rect.top_left.row.next(), own);
        let columns = self.rect.cols();
        let mut read: Vec<Pos<Row>> = Vec::new();
        for cell in code
            .cell_deps
            .iter()
            .filter(|cell| cell.sheet == self.sheet)
        {
            let (Some(row), Some(col)) = (cell.row.pos(index), cell.col.pos(index)) else {
                continue;
            };
            if row == own {
                return false;
            }
            if above.contains(row) && columns.contains(col) && !read.contains(&row) {
                read.push(row);
            }
        }
        let mut spans_two = false;
        for range in code.range_deps.iter().filter(|r| r.sheet == self.sheet) {
            let (Some((first, last)), Some((left, right))) =
                (range.row_range(index), range.col_range(index))
            else {
                continue;
            };
            // `B:B` takes every row, its own among them, and is a total all
            // the same.
            let own_named = !range.takes_every_row() && first <= own && own <= last;
            if own_named {
                return false;
            }
            if left >= columns.end || right < columns.start {
                continue;
            }
            let rows = Span::new(first.max(above.start), last.next().min(above.end));
            spans_two |= rows.len() > Len::new(1);
            if let Some(row) = rows.last().filter(|row| !read.contains(row)) {
                read.push(row);
            }
        }
        spans_two || read.len() > 1
    }
}

/// The lines a pivot table was worked out over, so a move is seen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Lines {
    rows: Vec<Option<Uid>>,
    cols: Vec<Option<Uid>>,
}

impl Lines {
    pub(super) fn of(rect: CellRect, index: &SheetIndex) -> Self {
        Self {
            rows: rect
                .rows()
                .into_iter()
                .map(|row| index.row_id(row))
                .collect(),
            cols: rect
                .cols()
                .into_iter()
                .map(|col| index.col_id(col))
                .collect(),
        }
    }
}

impl Lines {
    /// The row `down` rows under the first one.
    pub(super) fn row(&self, down: Len<Row>) -> Option<Uid> {
        *self.rows.get(down.to_usize())?
    }

    /// Where the lines of `rect` stand in `index`, one block for each row,
    /// when they left it.
    pub(super) fn moved_to(&self, index: &SheetIndex, rect: Option<CellRect>) -> Vec<CellRect> {
        let Some(rect) = rect.filter(|rect| *self != Self::of(*rect, index)) else {
            return Vec::new();
        };
        let columns = self
            .cols
            .iter()
            .flatten()
            .filter_map(|uid| index.col_pos(uid));
        let columns: Vec<Pos<Col>> = columns.collect();
        let Some((first, last)) = columns.iter().min().zip(columns.iter().max()) else {
            return Vec::new();
        };
        self.rows
            .iter()
            .take(rect.row_count().to_usize())
            .flatten()
            .filter_map(|uid| index.row_pos(uid))
            .map(|row| CellRect::spanning(CellPos::new(row, *first), CellPos::new(row, *last)))
            .collect()
    }
}

/// The values of the source, read where the engine holds them.
pub(super) struct Cells<'a> {
    engine: &'a FormulaEngine,
    values: Ref<'a, HashMap<CellId, CellValue>>,
    index: &'a SheetIndex,
    range: Range,
    last: Pos<Row>,
    cols: Vec<Option<Uid>>,
    /// The columns the settings read.
    used: Vec<Pos<Col>>,
}

impl<'a> Cells<'a> {
    pub(super) fn new(
        engine: &'a FormulaEngine,
        index: &'a SheetIndex,
        range: Range,
        last: Pos<Row>,
        settings: &Settings,
    ) -> Self {
        Self {
            used: range.used(settings),
            engine,
            values: engine.formula_cache.borrow(),
            index,
            range,
            last,
            cols: range
                .rect
                .cols()
                .into_iter()
                .map(|col| index.col_id(col))
                .collect(),
        }
    }

    /// The titles of the columns, as their cells show them. A column with
    /// none answers its letters.
    pub(super) fn titles(&self) -> Vec<String> {
        let row = self.range.rect.top_left.row;
        self.range
            .rect
            .cols()
            .into_iter()
            .zip(&self.cols)
            .map(|(col, uid)| {
                self.read(row, col, *uid)
                    .map(|value| value.to_display())
                    .filter(|title| !title.is_empty())
                    .unwrap_or_else(|| col_to_alpha(col))
            })
            .collect()
    }

    /// The stored value of a cell, or the one a table works out there.
    fn read(&self, row: Pos<Row>, col: Pos<Col>, uid: Option<Uid>) -> Option<Cow<'_, CellValue>> {
        if let Some(value) = self.stored(row, uid) {
            return Some(Cow::Borrowed(value));
        }
        let worked = self
            .engine
            .placed
            .at(self.range.sheet, CellPos::new(row, col))?;
        (!is_empty(&worked)).then_some(Cow::Owned(worked))
    }

    fn stored(&self, row: Pos<Row>, uid: Option<Uid>) -> Option<&CellValue> {
        let row = self.index.row_id(row)?;
        self.values.get(&CellId::bound(self.range.sheet, row, uid?))
    }

    fn row(&self, row: Pos<SourceRow>) -> Pos<Row> {
        self.range.rect.top_left.row.next() + Len::new(row.get())
    }
}

impl Source for Cells<'_> {
    fn rows(&self) -> Len<SourceRow> {
        Len::new(self.last.len_from(self.range.rect.top_left.row).get())
    }

    /// A cell another table works out fills its row in a column the settings
    /// read, and in no other. A table never depends on a column it does not
    /// use.
    fn is_filled(&self, row: Pos<SourceRow>) -> bool {
        let row = self.row(row);
        let cols = self.range.rect.cols();
        self.cols.iter().any(|uid| self.stored(row, *uid).is_some())
            || cols
                .into_iter()
                .zip(&self.cols)
                .filter(|(col, _)| self.used.contains(col))
                .any(|(col, uid)| self.read(row, col, *uid).is_some())
    }

    fn value(&self, row: Pos<SourceRow>, column: Pos<SourceCol>) -> Option<Cow<'_, CellValue>> {
        let uid = *self.cols.get(column.to_usize())?;
        self.read(self.row(row), self.range.column(column), uid)
    }
}
