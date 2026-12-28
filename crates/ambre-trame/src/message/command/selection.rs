//! The session token of a cell edit and the band kind of a selection.

use ambre_core::index::{Len, Pos, Span};

use crate::{CellPos, CellRect, Col, LAST_COL, LAST_ROW, Row};

/// The family of the tokens the UI knows an open cell-edit session by,
/// echoed in every event about it (`trame-cell-editing`). The view mints the
/// tokens, one per session, so an event about a closed session matches no
/// open editor.
pub enum EditSession {}

impl ambre_bus::token::TokenKind for EditSession {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("EditSessionId");
}

/// Shape of a Trame selection band (`trame-selection`), the bus-side mirror of
/// `ambre_trame`'s `SelKind`. `Cells` is the ordinary rectangle; `Cols`/`Rows`
/// are whole-axis bands the Logic thread resolves to the used range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectionKind {
    #[default]
    Cells,
    Cols,
    Rows,
}

/// What one rectangle of a selection takes: cells, or whole lines
/// (`TRAME-UI-336`).
///
/// Whole lines have no far end, so they are no rectangle. A reader that needs
/// one asks for it by name. [`every_cell`](Self::every_cell) covers the lines
/// to come. [`within`](Self::within) serves what reads or writes cell by cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selected {
    Cells(CellRect),
    /// Whole columns.
    Cols(Span<Col>),
    /// Whole rows.
    Rows(Span<Row>),
    /// Every cell of the sheet.
    Sheet,
}

impl Selected {
    /// What `rect` takes under the shape `kind`. A band ignores the other
    /// axis of `rect`, and a rectangle over every row or every column is a
    /// band whatever its shape.
    #[must_use]
    pub fn new(rect: CellRect, kind: SelectionKind) -> Self {
        let (first, last) = (rect.top_left, rect.bottom_right);
        let every_row =
            kind == SelectionKind::Cols || (first.row == Pos::ZERO && last.row >= LAST_ROW);
        let every_col =
            kind == SelectionKind::Rows || (first.col == Pos::ZERO && last.col >= LAST_COL);
        match (every_row, every_col) {
            (false, false) => Self::Cells(rect),
            (true, false) => Self::Cols(rect.cols()),
            (false, true) => Self::Rows(rect.rows()),
            (true, true) => Self::Sheet,
        }
    }

    /// Every cell it takes, the lines past the used range included: the
    /// extent of a rule, of a name, of a test of a position.
    #[must_use]
    pub fn every_cell(self) -> CellRect {
        self.up_to(CellPos::new(LAST_ROW, LAST_COL))
    }

    /// The cells it takes in a sheet that uses `rows` and `cols`, for what
    /// reads or writes cell by cell. A band holds one line at least.
    #[must_use]
    pub fn within(self, rows: Len<Row>, cols: Len<Col>) -> CellRect {
        self.up_to(CellPos::new(
            rows.last().unwrap_or(Pos::ZERO),
            cols.last().unwrap_or(Pos::ZERO),
        ))
    }

    /// Its cells, a band cut at the lines of `end`.
    fn up_to(self, end: CellPos) -> CellRect {
        let across = |first: CellPos, last: CellPos| CellRect::spanning(first, last);
        match self {
            Self::Cells(rect) => rect,
            Self::Cols(cols) => {
                let last = cols.last().unwrap_or(cols.start);
                across(
                    CellPos::new(Pos::ZERO, cols.start),
                    CellPos::new(end.row, last),
                )
            }
            Self::Rows(rows) => {
                let last = rows.last().unwrap_or(rows.start);
                across(
                    CellPos::new(rows.start, Pos::ZERO),
                    CellPos::new(last, end.col),
                )
            }
            Self::Sheet => across(CellPos::ORIGIN, end),
        }
    }

    /// Whether it takes whole lines.
    #[must_use]
    pub fn is_endless(self) -> bool {
        !matches!(self, Self::Cells(_))
    }
}

/// The cells one text fills (Ctrl+Enter).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filled {
    These(Vec<CellPos>),
    /// The used cells of the selection the Logic thread tracks. The view
    /// does not know how far whole lines are used (`TRAME-UI-033`).
    Selection,
}

impl From<Vec<CellPos>> for Filled {
    fn from(cells: Vec<CellPos>) -> Self {
        Self::These(cells)
    }
}

/// The lines an insert beside `selected` adds, from the first selected line
/// on. It adds as many as are selected (`TRAME-374`). A selection of the whole
/// axis, `grid`, counts one line, as a lone cell does. A band of columns
/// selects every row, and no one means to double the grid.
#[must_use]
pub fn inserted_lines<L: ambre_core::index::Axis>(selected: Span<L>, grid: Len<L>) -> Span<L> {
    if selected.len() >= grid {
        Span::from_len(selected.start, Len::ONE)
    } else {
        selected
    }
}
