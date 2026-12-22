//! Relative-reference shifting for clipboard paste (`trame-clipboard`). When a
//! range is copied and pasted elsewhere, every reference in a pasted formula
//! moves by the same offset as the carrying cell. That is the standard
//! "relative reference" behaviour. AMBRE has no absolute (`$A$1`) syntax, so
//! every cell/range reference is relative and shifts.
//!
//! The shift is a parse -> rewrite -> render round-trip over the stored formula
//! text. [`parse_formula`] yields the AST, and `shift_expr` offsets every
//! [`CellRef`]/[`RangeDep`]. A reference driven off the grid resolves to
//! `#REF!`, and [`render`] serialises back to canonical formula text. The text
//! shifted here is the *display* form the UI cached; the Logic thread
//! re-canonicalises it on write, so cross-sheet qualifiers survive.

use crate::logic::formula::text::CellText;
use ambre_bus::{Col, Row};
use ambre_core::index::Delta;

use super::parser::parse_formula;
use super::render::render;
use super::text::SourceForm;
use super::types::{AxisSpan, CellRef, CellValue, Expr, FormulaError, RangeDep, SpanLines};

/// Re-index a stored formula's relative references by `(dr, dc)` rows/columns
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

/// Offset a single cell reference; a reference pushed off the grid becomes a
/// `#REF!` error literal (matching Excel/Sheets).
fn shift_cell(mut r: CellRef, dr: Delta<Row>, dc: Delta<Col>) -> Expr {
    match (r.row.checked_offset(dr), r.col.checked_offset(dc)) {
        (Some(row), Some(col)) => {
            r.row = row;
            r.col = col;
            Expr::CellRef(r)
        }
        _ => off_grid(),
    }
}

/// Offset a range reference; if any endpoint leaves the grid the whole range
/// resolves to `#REF!`.
fn shift_range(mut r: RangeDep, dr: Delta<Row>, dc: Delta<Col>) -> Expr {
    match (
        r.row_start.checked_offset(dr),
        r.row_end.checked_offset(dr),
        r.col_start.checked_offset(dc),
        r.col_end.checked_offset(dc),
    ) {
        (Some(rs), Some(re), Some(cs), Some(ce)) => {
            r.row_start = rs;
            r.row_end = re;
            r.col_start = cs;
            r.col_end = ce;
            Expr::Range(r)
        }
        _ => off_grid(),
    }
}

/// Offset a range of whole lines along its own axis only: `A:A` pasted one row
/// down still reads `A:A`. A line driven off the grid makes it `#REF!`.
fn shift_span(mut s: AxisSpan, dr: Delta<Row>, dc: Delta<Col>) -> Expr {
    let lines = match s.lines {
        SpanLines::Rows { first, last } => first
            .checked_offset(dr)
            .zip(last.checked_offset(dr))
            .map(|(first, last)| SpanLines::Rows { first, last }),
        SpanLines::Cols { first, last } => first
            .checked_offset(dc)
            .zip(last.checked_offset(dc))
            .map(|(first, last)| SpanLines::Cols { first, last }),
    };
    match lines {
        Some(lines) => {
            s.lines = lines;
            Expr::AxisSpan(s)
        }
        None => off_grid(),
    }
}

/// Recursively offset every reference in `expr`. Cross-sheet references
/// (`Sheet2!A1`) shift their inner cell/range too. A relative cross-sheet ref
/// tracks the paste like any other: `=Sheet2!A1` pasted one row down reads
/// `=Sheet2!A2`. Named ranges and literals are left intact.
pub(crate) fn shift_expr(expr: Expr, dr: Delta<Row>, dc: Delta<Col>) -> Expr {
    match expr {
        Expr::CellRef(r) => shift_cell(r, dr, dc),
        Expr::Range(r) => shift_range(r, dr, dc),
        Expr::AxisSpan(s) => shift_span(s, dr, dc),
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
