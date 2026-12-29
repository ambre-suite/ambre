//! The references of a formula whose block turns its rows into columns
//! (`TRAME-UI-393`).
//!
//! A relative reference keeps its distance, with the two axes exchanged: the
//! cell above becomes the cell on the left. A reference anchored on both axes
//! stays. One anchored on one axis keeps that mark on the other: `$A1` reads
//! `A$1`.

use ambre_bus::{CellPos, Col, Row};
use ambre_core::index::{Axis, Pos};

use super::identity::map_nodes;
use super::parser::parse_formula;
use super::render::render;
use super::text::{CellText, SourceForm};
use super::types::{
    Anchor, Anchors, AxisSpan, CellRef, CellValue, Expr, FormulaError, RangeDep, SpanLines,
};
use crate::{LAST_COL, LAST_ROW};

/// The move of one formula, from the cell it was copied at to the one it
/// lands on.
#[derive(Clone, Copy)]
struct Turn {
    from: CellPos,
    to: CellPos,
}

/// Rewrite the formula `raw` copied at `from` for the cell `to` of the turned
/// block. A text that does not parse is returned as it is.
pub fn turn_formula(
    raw: &CellText<SourceForm>,
    from: CellPos,
    to: CellPos,
) -> CellText<SourceForm> {
    let Some(Ok(expr)) = raw.formula_body().map(parse_formula) else {
        return raw.clone();
    };
    let turn = Turn { from, to };
    let turned = map_nodes(expr, &|sheet, node| match (sheet, turn.node(node)) {
        (Some(sheet), Some(node)) => Expr::SheetRef {
            sheet,
            inner: Box::new(node),
        },
        (None, Some(node)) => node,
        (_, None) => Expr::Literal(CellValue::Error(FormulaError::BrokenRef)),
    });
    CellText::<SourceForm>::new(format!("={}", render(&turned)))
}

impl Turn {
    /// A reference after the turn, or `None` when it leaves the grid.
    fn node(self, node: Expr) -> Option<Expr> {
        Some(match node {
            Expr::CellRef(cell) => Expr::CellRef(self.cell(cell)?),
            Expr::Range(range) => {
                let (start, end) = range.corners();
                Expr::Range(RangeDep::between(self.cell(start)?, self.cell(end)?))
            }
            Expr::AxisSpan(span) => Expr::AxisSpan(self.span(span)?),
            other => other,
        })
    }

    fn cell(self, cell: CellRef) -> Option<CellRef> {
        if cell.anchors.row == Anchor::Absolute && cell.anchors.col == Anchor::Absolute {
            return Some(cell);
        }
        Some(CellRef {
            row: self.row(cell.col, cell.anchors.col)?,
            col: self.col(cell.row, cell.anchors.row)?,
            anchors: Anchors {
                row: cell.anchors.col,
                col: cell.anchors.row,
            },
            ..cell
        })
    }

    /// Whole columns become whole rows, and the reverse. Two anchored ends
    /// stay.
    fn span(self, span: AxisSpan) -> Option<AxisSpan> {
        let (first_anchor, last_anchor) = (span.first_anchor, span.last_anchor);
        if first_anchor == Anchor::Absolute && last_anchor == Anchor::Absolute {
            return Some(span);
        }
        let turned = match span.lines {
            SpanLines::Cols { first, last } => AxisSpan::rows(
                (self.row(first, first_anchor)?, first_anchor),
                (self.row(last, last_anchor)?, last_anchor),
            ),
            SpanLines::Rows { first, last } => AxisSpan::cols(
                (self.col(first, first_anchor)?, first_anchor),
                (self.col(last, last_anchor)?, last_anchor),
            ),
        };
        Some(AxisSpan {
            sheet: span.sheet,
            ..turned
        })
    }

    /// The row a column becomes.
    fn row(self, col: Pos<Col>, anchor: Anchor) -> Option<Pos<Row>> {
        across(col, anchor, self.from.col, self.to.row).filter(|row| *row <= LAST_ROW)
    }

    /// The column a row becomes.
    fn col(self, row: Pos<Row>, anchor: Anchor) -> Option<Pos<Col>> {
        across(row, anchor, self.from.row, self.to.col).filter(|col| *col <= LAST_COL)
    }
}

/// The line of the other axis that stands for `line`. An anchored one keeps
/// its rank. Any other is as far from `to` as it was from `from`.
fn across<A: Axis, B: Axis>(
    line: Pos<A>,
    anchor: Anchor,
    from: Pos<A>,
    to: Pos<B>,
) -> Option<Pos<B>> {
    match anchor {
        Anchor::Absolute => Some(Pos::new(line.get())),
        Anchor::Relative => to.checked_offset(ambre_core::index::Delta::new((line - from).get())),
    }
}

/// The unit tests of the turn module.
#[cfg(test)]
#[path = "turn_tests.rs"]
mod tests;
