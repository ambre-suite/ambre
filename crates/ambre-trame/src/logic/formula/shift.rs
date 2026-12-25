//! Reference shifting for a paste and a fill (`trame-clipboard`,
//! `trame-autofill`). When a formula is copied elsewhere, each relative axis
//! of its references moves by the same offset as the carrying cell. An axis
//! behind a `$` anchor stays (`TRAME-367`).
//!
//! The shift is a parse -> rewrite -> render round-trip over the stored formula
//! text. [`parse_formula`] yields the AST, and `shift_expr` offsets every
//! [`CellRef`]/[`RangeDep`]. A reference driven off the grid resolves to
//! `#REF!`, and [`render`] serialises back to canonical formula text. The text
//! shifted here is the *display* form the UI cached; the Logic thread
//! re-canonicalises it on write, so cross-sheet qualifiers survive.

use crate::logic::formula::text::CellText;
use ambre_bus::{Col, Row};
use ambre_core::index::{Axis, Delta, Pos};

use super::parser::parse_formula;
use super::render::render;
use super::text::SourceForm;
use super::types::{Anchor, AxisSpan, CellRef, CellValue, Expr, FormulaError, RangeDep, SpanLines};

/// Re-index a formula's relative references by `(dr, dc)` rows/columns
/// and return the new formula text *with* its leading `=`. A formula that fails
/// to parse is returned verbatim (a paste must never silently drop user input).
pub fn shift_formula(
    raw: &CellText<SourceForm>,
    dr: Delta<Row>,
    dc: Delta<Col>,
) -> CellText<SourceForm> {
    if dr == Delta::<Row>::ZERO && dc == Delta::<Col>::ZERO {
        return raw.clone();
    }
    let body = raw.formula_body().unwrap_or(raw.as_str());
    match parse_formula(body) {
        Ok(expr) => CellText::<SourceForm>::new(format!("={}", render(&shift_expr(expr, dr, dc)))),
        Err(_) => raw.clone(),
    }
}

/// The `#REF!` a reference driven off the grid becomes.
fn off_grid() -> Expr {
    Expr::Literal(CellValue::Error(FormulaError::BrokenRef))
}

/// One axis of a reference after the move: an anchored one stays, a relative
/// one moves by `by`. `None` when it leaves the grid.
fn moved<L: Axis>(pos: Pos<L>, anchor: Anchor, by: Delta<L>) -> Option<Pos<L>> {
    match anchor {
        Anchor::Absolute => Some(pos),
        Anchor::Relative => pos.checked_offset(by),
    }
}

/// Offset a cell, or `None` when an axis leaves the grid.
fn shift_cell(r: CellRef, dr: Delta<Row>, dc: Delta<Col>) -> Option<CellRef> {
    Some(CellRef {
        row: moved(r.row, r.anchors.row, dr)?,
        col: moved(r.col, r.anchors.col, dc)?,
        ..r
    })
}

/// Offset each corner of a range by its own anchors. A corner that passes the
/// other one takes its place, so `$A$5:A5` filled up a row reads `$A4:A$5`
/// (`TRAME-368`).
fn shift_range(r: &RangeDep, dr: Delta<Row>, dc: Delta<Col>) -> Option<RangeDep> {
    let (start, end) = r.corners();
    Some(RangeDep::between(
        shift_cell(start, dr, dc)?,
        shift_cell(end, dr, dc)?,
    ))
}

/// Offset a range of whole lines along its own axis only: `A:A` pasted one row
/// down still reads `A:A`.
fn shift_span(s: AxisSpan, dr: Delta<Row>, dc: Delta<Col>) -> Option<AxisSpan> {
    let (on_first, on_last) = (s.first_anchor, s.last_anchor);
    let span = match s.lines {
        SpanLines::Rows { first, last } => AxisSpan::rows(
            (moved(first, on_first, dr)?, on_first),
            (moved(last, on_last, dr)?, on_last),
        ),
        SpanLines::Cols { first, last } => AxisSpan::cols(
            (moved(first, on_first, dc)?, on_first),
            (moved(last, on_last, dc)?, on_last),
        ),
    };
    Some(AxisSpan {
        sheet: s.sheet,
        ..span
    })
}

/// Recursively offset every reference in `expr`. Cross-sheet references
/// (`Sheet2!A1`) shift their inner cell/range too. A relative cross-sheet ref
/// tracks the paste like any other: `=Sheet2!A1` pasted one row down reads
/// `=Sheet2!A2`. Named ranges and literals are left intact.
pub(crate) fn shift_expr(expr: Expr, dr: Delta<Row>, dc: Delta<Col>) -> Expr {
    match expr {
        Expr::CellRef(r) => shift_cell(r, dr, dc).map_or_else(off_grid, Expr::CellRef),
        Expr::Range(r) => shift_range(&r, dr, dc).map_or_else(off_grid, Expr::Range),
        Expr::AxisSpan(s) => shift_span(s, dr, dc).map_or_else(off_grid, Expr::AxisSpan),
        Expr::SheetRef { sheet, inner } => Expr::SheetRef {
            sheet,
            inner: Box::new(shift_expr(*inner, dr, dc)),
        },
        Expr::BinOp { kind, lhs, rhs } => Expr::BinOp {
            kind,
            lhs: Box::new(shift_expr(*lhs, dr, dc)),
            rhs: Box::new(shift_expr(*rhs, dr, dc)),
        },
        Expr::UnaryOp { kind, operand } => Expr::UnaryOp {
            kind,
            operand: Box::new(shift_expr(*operand, dr, dc)),
        },
        Expr::FnCall { name, args } => Expr::FnCall {
            name,
            args: args.into_iter().map(|a| shift_expr(a, dr, dc)).collect(),
        },
        leaf => leaf,
    }
}

/// The unit tests of the shift module.
#[cfg(test)]
#[path = "shift_tests.rs"]
mod tests;
