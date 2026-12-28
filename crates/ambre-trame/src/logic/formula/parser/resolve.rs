//! The resolution pass over a parsed tree. It stamps the default sheet,
//! resolves a sheet name to its index and expands a defined name, so the
//! compiler meets concrete references alone.

use crate::logic::formula::types::{
    CellValue, EngineSheet, Expr, FormulaCtx, FormulaError, NameTarget, ParseError, SheetQualifier,
};
use ambre_core::index::Pos;

/// Rewrite the context-free AST into a fully resolved one: stamp `default_sheet`
/// onto every unqualified reference, resolve `Sheet2!ref` to a sheet index, and
/// expand named ranges. After this pass the AST contains no [`Expr::SheetRef`]
/// or [`Expr::Name`] nodes, so the compiler only deals with concrete refs.
///
/// `default_sheet` is the sheet the formula itself lives on (its unqualified
/// references resolve there). Returns an error string for an unknown sheet
/// name.
///
/// # Errors
///
/// A message for a sheet display name that resolves to nothing. A deleted sheet
/// is not an error here: it evaluates to `#REF!`, and an undefined name to
/// `#NAME?`.
pub fn resolve_refs(
    expr: Expr,
    default_sheet: Pos<EngineSheet>,
    ctx: &dyn FormulaCtx,
) -> Result<Expr, ParseError> {
    match expr {
        Expr::CellRef(mut r) => {
            r.sheet = default_sheet;
            Ok(Expr::CellRef(r))
        }
        Expr::Range(mut r) => {
            r.sheet = default_sheet;
            Ok(Expr::Range(r))
        }
        Expr::AxisSpan(mut s) => {
            s.sheet = default_sheet;
            Ok(Expr::AxisSpan(s))
        }
        Expr::SheetRef { sheet, inner } => {
            // A display name that does not resolve is a hard parse error (user
            // typo). A canonical id that does not resolve means the sheet was
            // deleted: the reference evaluates to `#REF!`, mirroring a deleted
            // row/column (`trame-sheets`, `trame-formula-engine`).
            let resolved = match &sheet {
                SheetQualifier::Name(name) => Some(
                    ctx.resolve_sheet(name)
                        .ok_or_else(|| ParseError::UnknownSheet(name.clone()))?,
                ),
                SheetQualifier::Id(id) => ctx.resolve_sheet_id(id),
            };
            let Some(sheet_idx) = resolved else {
                return Ok(Expr::Literal(CellValue::Error(FormulaError::BrokenRef)));
            };
            // `inner` is always a CellRef or Range straight from the parser.
            match *inner {
                Expr::CellRef(mut r) => {
                    r.sheet = sheet_idx;
                    Ok(Expr::CellRef(r))
                }
                Expr::Range(mut r) => {
                    r.sheet = sheet_idx;
                    Ok(Expr::Range(r))
                }
                Expr::AxisSpan(mut s) => {
                    s.sheet = sheet_idx;
                    Ok(Expr::AxisSpan(s))
                }
                other => resolve_refs(other, sheet_idx, ctx),
            }
        }
        Expr::Name(name) => match ctx.resolve_name(&name) {
            Some(NameTarget::Cell(r)) => Ok(Expr::CellRef(r)),
            Some(NameTarget::Range(r)) => Ok(Expr::Range(r)),
            Some(NameTarget::Lines(s)) => Ok(Expr::AxisSpan(s)),
            Some(NameTarget::Broken) => {
                Ok(Expr::Literal(CellValue::Error(FormulaError::BrokenRef)))
            }
            // An undefined name is a value, not a failure to parse. The cell
            // reads `#NAME?` until the name is defined; a reseed then
            // recompiles it (`TRAME-065`).
            None => Ok(Expr::Literal(CellValue::Error(FormulaError::NameError))),
        },
        Expr::BinOp { kind, lhs, rhs } => Ok(Expr::BinOp {
            kind,
            lhs: Box::new(resolve_refs(*lhs, default_sheet, ctx)?),
            rhs: Box::new(resolve_refs(*rhs, default_sheet, ctx)?),
        }),
        Expr::UnaryOp { kind, operand } => Ok(Expr::UnaryOp {
            kind,
            operand: Box::new(resolve_refs(*operand, default_sheet, ctx)?),
        }),
        Expr::FnCall { name, args } => {
            let args = args
                .into_iter()
                .map(|a| resolve_refs(a, default_sheet, ctx))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Expr::FnCall { name, args })
        }
        lit @ Expr::Literal(_) => Ok(lit),
        // `unbind` gives every stored reference a position before resolution.
        // One left here names a sheet the host has no index for.
        Expr::StoredCell(_) | Expr::StoredRange(..) => {
            Ok(Expr::Literal(CellValue::Error(FormulaError::BrokenRef)))
        }
    }
}
