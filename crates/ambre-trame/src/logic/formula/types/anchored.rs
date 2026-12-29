//! The uid-anchored identities a compiled reference binds to.
//!
//! The parser produces positional `CellRef` / `RangeDep` (a typed `A1`). The
//! compiler resolves those against the current `SheetIndex` into the forms
//! below. Those forms are what the bytecode, dependency graph, bytecode cache
//! and VM are keyed by. Binding to the row/column `Uid` is what makes a
//! reference follow the data through inserts, deletes and sorts
//! (`trame-formula-engine`).

use crate::logic::document::{Line, SheetIndex, Uid};
use crate::logic::formula::EngineSheet;
use ambre_bus::{CellRect, Col, Row};
use ambre_core::index::{Pos, Span};

/// Engine-side identity of one axis (a row or a column) inside a compiled
/// reference.
///
/// Within the used range a reference binds to the row/column `Uid`, so it tracks
/// the physical line through any reorder. Beyond the used range lies a
/// *virtual* row/column that has no list element yet
/// (`trame-rows-and-columns`), and no `Uid` to bind. The reference therefore
/// keeps the grid position it was typed at, and evaluates `Empty` until that
/// line is materialized. A re-edit then re-binds it to the new `Uid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AxisId<P> {
    /// Bound to a materialized row/column `Uid`. `#REF!` once that id is deleted.
    Bound(Uid),
    /// A virtual position beyond the used range; stays positional, reads `Empty`.
    Virtual(P),
}

impl<L: Line> AxisId<Pos<L>> {
    /// The bound `Uid`, or `None` when the axis is virtual.
    pub fn uid(self) -> Option<Uid> {
        match self {
            Self::Bound(u) => Some(u),
            Self::Virtual(_) => None,
        }
    }

    /// What tells this axis from another. A line gives its session and its
    /// counter, a virtual one its position, and the last word says which.
    fn words(self) -> (u64, u32, u64) {
        match self {
            Self::Bound(line) => (line.peer.get(), line.counter.get(), 0),
            Self::Virtual(pos) => (0, pos.get(), 1),
        }
    }

    /// The axis's position under `index`, or `None` for a deleted line.
    pub fn pos(self, index: &SheetIndex) -> Option<Pos<L>> {
        match self {
            Self::Bound(u) => L::pos(index, &u),
            Self::Virtual(p) => Some(p),
        }
    }
}

/// Engine-side cell identity: a sheet plus a row and column [`AxisId`]. This is
/// the compiled, uid-anchored counterpart of the positional AST [`CellRef`](super::CellRef).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellId {
    pub sheet: Pos<EngineSheet>,
    pub row: AxisId<Pos<Row>>,
    pub col: AxisId<Pos<Col>>,
}

/// Every table of the engine is keyed by a cell, and a pass over a range reads
/// one per cell. The derive feeds the hasher seven words, and this one packs
/// the same fields into four.
impl std::hash::Hash for CellId {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let (row_peer, row, row_kind) = self.row.words();
        let (col_peer, col, col_kind) = self.col.words();
        state.write_u64(row_peer);
        state.write_u64(col_peer);
        state.write_u64(u64::from(row) << 32 | u64::from(col));
        state.write_u64(u64::from(self.sheet.get()) << 2 | row_kind << 1 | col_kind);
    }
}

impl CellId {
    pub const fn new(
        sheet: Pos<EngineSheet>,
        row: AxisId<Pos<Row>>,
        col: AxisId<Pos<Col>>,
    ) -> Self {
        Self { sheet, row, col }
    }

    /// Convenience constructor for a fully bound cell `(row_uid, col_uid)`.
    pub const fn bound(sheet: Pos<EngineSheet>, row: Uid, col: Uid) -> Self {
        Self {
            sheet,
            row: AxisId::Bound(row),
            col: AxisId::Bound(col),
        }
    }

    /// The bound row `Uid`, or `None` when the row axis is virtual.
    pub fn row_uid(&self) -> Option<Uid> {
        self.row.uid()
    }
    /// The bound column `Uid`, or `None` when the column axis is virtual.
    pub fn col_uid(&self) -> Option<Uid> {
        self.col.uid()
    }

    /// Whether one axis of the cell is a position past the used range.
    pub fn reads_a_virtual_axis(&self) -> bool {
        self.row.uid().is_none() || self.col.uid().is_none()
    }

    /// Whether `index`, the layout of this cell's sheet, now holds a line at
    /// a virtual axis of the cell. A compile against `index` then binds that
    /// axis to the line (`TRAME-289`).
    pub fn binds_in(&self, index: &SheetIndex) -> bool {
        let row = matches!(self.row, AxisId::Virtual(pos) if Row::uid(index, pos).is_some());
        let col = matches!(self.col, AxisId::Virtual(pos) if Col::uid(index, pos).is_some());
        row || col
    }
}

/// One bound of a compiled range, on a single axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RangeEndpoint<P> {
    /// A bounded endpoint, stable via the row/column [`AxisId`]. `#REF!` if a
    /// bound `Uid` is deleted.
    Specific(AxisId<P>),
    /// An unbounded endpoint: entire column (`A:A`) or entire row (`1:1`). It
    /// reads the used part of the axis (`TRAME-048`).
    EntireAxis,
}

/// Engine-side range identity: the uid-anchored counterpart of the positional
/// AST [`RangeDep`](super::RangeDep). Endpoints resolve to grid positions through the current
/// [`SheetIndex`] at evaluation time, so the spanned cells follow the data.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RangeId {
    pub sheet: Pos<EngineSheet>,
    pub row_start: RangeEndpoint<Pos<Row>>,
    pub row_end: RangeEndpoint<Pos<Row>>,
    pub col_start: RangeEndpoint<Pos<Col>>,
    pub col_end: RangeEndpoint<Pos<Col>>,
}

impl RangeId {
    /// Resolve the row endpoints to an inclusive `(start, end)` position pair, or
    /// `None` when a `Specific(Bound(_))` endpoint refers to a deleted row
    /// (`#REF!`). A `Virtual` endpoint keeps its typed position even beyond the
    /// used range (the caller clamps iteration to the materialized rows).
    pub fn row_range(&self, index: &SheetIndex) -> Option<(Pos<Row>, Pos<Row>)> {
        axis_range(&self.row_start, &self.row_end, index)
    }
    pub fn col_range(&self, index: &SheetIndex) -> Option<(Pos<Col>, Pos<Col>)> {
        axis_range(&self.col_start, &self.col_end, index)
    }

    /// Whether the bound cell `(row, col)` falls inside this range under the
    /// current `index`. Used by the dependency graph to dirty range formulas
    /// when one of their member cells changes.
    pub fn contains(&self, row: Uid, col: Uid, index: &SheetIndex) -> bool {
        let Some(at) = index.pos_of(&row, &col) else {
            return false;
        };
        matches!(self.row_range(index), Some((s, e)) if at.row >= s && at.row <= e)
            && matches!(self.col_range(index), Some((s, e)) if at.col >= s && at.col <= e)
    }

    /// Whether the range takes whole columns, so every row.
    pub fn takes_every_row(&self) -> bool {
        matches!(self.row_end, RangeEndpoint::EntireAxis)
    }

    /// Whether the range takes whole rows, so every column.
    pub fn takes_every_col(&self) -> bool {
        matches!(self.col_end, RangeEndpoint::EntireAxis)
    }

    /// Whether the range covers a cell of `rect`. A range of whole lines goes
    /// on past the used part of the sheet, where a table may stand.
    pub fn meets(&self, rect: CellRect, index: &SheetIndex) -> bool {
        axis_meets(&self.row_start, &self.row_end, rect.rows(), index)
            && axis_meets(&self.col_start, &self.col_end, rect.cols(), index)
    }
}

/// Resolve the two endpoints of one axis to an inclusive pair of positions. An
/// unbounded start reads the first line, an unbounded end the last one.
fn axis_range<L: Line>(
    start: &RangeEndpoint<Pos<L>>,
    end: &RangeEndpoint<Pos<L>>,
    index: &SheetIndex,
) -> Option<(Pos<L>, Pos<L>)> {
    let last = L::len(index).last().unwrap_or(Pos::ZERO);
    Some((
        endpoint_pos(start, Pos::ZERO, index)?,
        endpoint_pos(end, last, index)?,
    ))
}

fn axis_meets<L: Line>(
    start: &RangeEndpoint<Pos<L>>,
    end: &RangeEndpoint<Pos<L>>,
    lines: Span<L>,
    index: &SheetIndex,
) -> bool {
    let Some((first, last)) = axis_range(start, end, index) else {
        return false;
    };
    let unbounded = matches!(end, RangeEndpoint::EntireAxis);
    first < lines.end && (unbounded || last >= lines.start)
}

/// Resolve a single range endpoint to a grid position. `entire` is the position
/// used for an unbounded `EntireAxis` endpoint. Returns `None` only when a
/// bound `Uid` is missing from the index.
fn endpoint_pos<L: Line>(
    ep: &RangeEndpoint<Pos<L>>,
    entire: Pos<L>,
    index: &SheetIndex,
) -> Option<Pos<L>> {
    match ep {
        RangeEndpoint::EntireAxis => Some(entire),
        RangeEndpoint::Specific(axis) => axis.pos(index),
    }
}
