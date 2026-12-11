//! The positional references the parser produces: the engine's local sheet
//! index, a cell, a range, and a span of whole rows or columns.

use crate::logic::document::columns::col_to_alpha;
use ambre_bus::{CellPos, Col, Row};
use ambre_core::index::{Axis, Numbered, Pos};
use ambre_core::{Ordinal, OrdinalKind};
use std::fmt;

/// The engine's local sheet indexes: a [`Pos<EngineSheet>`] names a sheet
/// inside the formula engine.
///
/// The engine interns each sheet of the workbook when it is fed: the active
/// sheet is [`ACTIVE_SHEET`], the others follow by id. The index is **not**
/// the CRDT sheet id, and it holds only until the next reseed. A new sheet
/// whose id sorts among the others moves their indices, so a compiled
/// reference is valid only within the epoch that compiled it.
#[derive(PartialEq, Eq)]
pub enum EngineSheet {}

impl Axis for EngineSheet {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("EngineSheet");
}

/// A reader sees an engine sheet counted from one, as a defined name's
/// target prints it.
impl OrdinalKind for EngineSheet {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("EngineSheetNumber");
}

impl Numbered for EngineSheet {
    type Number = Ordinal<EngineSheet>;

    fn number_of(pos: Pos<EngineSheet>) -> Ordinal<EngineSheet> {
        Ordinal::<EngineSheet>::of_index(pos)
    }
}

/// The active sheet, always index 0.
pub const ACTIVE_SHEET: Pos<EngineSheet> = Pos::ZERO;

/// Identifies a cell by its sheet plus zero-based row and column index.
///
/// `sheet` is a local sheet index ([`Pos<EngineSheet>`]) interned by the engine for the
/// duration of a recomputation; it is **not** the CRDT sheet id. A formula's
/// own sheet is the default for unqualified references (`A1`); a qualified
/// reference (`Sheet2!A1`) carries the resolved index. Single-sheet code uses
/// [`CellRef::new`], which defaults `sheet` to 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellRef {
    pub sheet: Pos<EngineSheet>,
    pub row: Pos<Row>,
    pub col: Pos<Col>,
}

impl CellRef {
    /// Cell on the default sheet (index 0). Used by single-sheet call sites.
    pub const fn new(row: Pos<Row>, col: Pos<Col>) -> Self {
        Self {
            sheet: ACTIVE_SHEET,
            row,
            col,
        }
    }

    /// The cell at `at` on the default sheet.
    pub const fn at(at: CellPos) -> Self {
        Self::new(at.row, at.col)
    }

    /// Cell on an explicit sheet index.
    pub const fn with_sheet(sheet: Pos<EngineSheet>, row: Pos<Row>, col: Pos<Col>) -> Self {
        Self { sheet, row, col }
    }

    /// The grid position of the cell, its sheet left out.
    pub const fn pos(self) -> CellPos {
        CellPos::new(self.row, self.col)
    }
}

impl fmt::Display for CellRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Sheet is intentionally omitted: Display is used for in-cell error and
        // debug text, where the local sheet index carries no user meaning.
        write!(
            f,
            "{}{}",
            col_to_alpha(self.col),
            u64::from(self.row.get()) + 1
        )
    }
}

/// Describes a rectangular range of cells.
///
/// Bounds are inclusive (`row_start..=row_end`, `col_start..=col_end`).
/// A range of whole lines is an [`AxisSpan`] instead.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RangeDep {
    /// Local sheet index (see [`CellRef::sheet`]). Defaults to 0 via
    /// [`RangeDep::new`]; a cross-sheet range carries the resolved index.
    pub sheet: Pos<EngineSheet>,
    pub row_start: Pos<Row>,
    pub row_end: Pos<Row>,
    pub col_start: Pos<Col>,
    pub col_end: Pos<Col>,
}

impl RangeDep {
    /// Range on the default sheet (index 0). Used by single-sheet call sites.
    pub fn new(
        row_start: Pos<Row>,
        row_end: Pos<Row>,
        col_start: Pos<Col>,
        col_end: Pos<Col>,
    ) -> Self {
        Self {
            sheet: ACTIVE_SHEET,
            row_start,
            row_end,
            col_start,
            col_end,
        }
    }

    /// Range on an explicit sheet index.
    pub fn with_sheet(
        sheet: Pos<EngineSheet>,
        row_start: Pos<Row>,
        row_end: Pos<Row>,
        col_start: Pos<Col>,
        col_end: Pos<Col>,
    ) -> Self {
        Self {
            sheet,
            row_start,
            row_end,
            col_start,
            col_end,
        }
    }

    /// Whether the given cell falls inside this range.
    pub fn contains(&self, cell: CellRef) -> bool {
        cell.row >= self.row_start
            && cell.row <= self.row_end
            && cell.col >= self.col_start
            && cell.col <= self.col_end
    }
}

/// The lines a range takes whole, on one axis. Both bounds are inclusive, and
/// the first never comes after the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpanLines {
    Rows { first: Pos<Row>, last: Pos<Row> },
    Cols { first: Pos<Col>, last: Pos<Col> },
}

/// A range of whole lines: `A:C` takes three whole columns, `2:5` four whole
/// rows (`TRAME-048`). On the other axis the range covers the used part of the
/// sheet when it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AxisSpan {
    /// Local sheet index (see [`CellRef::sheet`]).
    pub sheet: Pos<EngineSheet>,
    /// The lines the range takes whole.
    pub lines: SpanLines,
}

impl AxisSpan {
    /// The rows between `a` and `b` on the default sheet, in either order.
    pub fn rows(a: Pos<Row>, b: Pos<Row>) -> Self {
        Self {
            sheet: ACTIVE_SHEET,
            lines: SpanLines::Rows {
                first: a.min(b),
                last: a.max(b),
            },
        }
    }

    /// The columns between `a` and `b` on the default sheet, in either order.
    pub fn cols(a: Pos<Col>, b: Pos<Col>) -> Self {
        Self {
            sheet: ACTIVE_SHEET,
            lines: SpanLines::Cols {
                first: a.min(b),
                last: a.max(b),
            },
        }
    }
}
