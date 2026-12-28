//! What a cell of an Excel file becomes in the workbook, and back
//! (`trame-import-export`).

use ambre_core::Validated;
use ambre_core::id::{Id, Sheet};
use ambre_xlsx::book::BookContent;
use ambre_xlsx::formula::{AmbreFormula, ExcelFormula};

use super::hash::HashSet;
use super::*;
use crate::logic::formula::functions::is_builtin;
use crate::logic::formula::text::CellText;
use crate::logic::formula::types::FormulaError;

/// The character an Excel formula Trame cannot run is stored behind, before
/// its `=` (`TRAME-IO-011`). The null byte: no user types it, so the export
/// finds the formula again, with no second container to hold a flag.
pub(crate) const VERBATIM_MARKER: char = '\0';

/// What an imported Excel cell becomes (`TRAME-IO-010`). `UnsupportedFormula`
/// and `Literal` are never mixed: they re-export differently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImportedCellKind {
    /// Parsed, and executable by the engine: the source text, `=` first.
    Formula(CellText<SourceForm>),
    /// A formula the engine cannot run, held verbatim in Excel's dialect,
    /// without its `=`. Stored behind [`VERBATIM_MARKER`].
    UnsupportedFormula(Validated<ExcelFormula>),
    /// A value: text, number or boolean.
    Literal(CellText<SourceForm>),
}

impl ImportedCellKind {
    /// The text the cell is written with.
    pub(crate) fn source(&self) -> CellText<SourceForm> {
        match self {
            Self::Formula(text) | Self::Literal(text) => text.clone(),
            Self::UnsupportedFormula(excel) => {
                CellText::new(format!("{VERBATIM_MARKER}={}", excel.as_str()))
            }
        }
    }
}

/// The Excel formula a stored raw text holds verbatim, if it holds one.
pub(crate) fn verbatim_formula(raw: &CellText<StoredForm>) -> Option<&str> {
    raw.as_str()
        .strip_prefix(VERBATIM_MARKER)?
        .strip_prefix('=')
}

/// Sort one Excel cell into its state (`TRAME-IO-010`). `None` for a cell
/// that writes nothing: an empty value or an error value. `runs` answers
/// the source a Trame text stores when the engine parses it and runs it.
pub(crate) fn classify(
    content: &BookContent,
    runs: &impl Fn(&Validated<AmbreFormula>) -> Option<CellText<SourceForm>>,
) -> Option<ImportedCellKind> {
    match content {
        BookContent::Literal(text) if text.is_empty() => None,
        BookContent::Literal(text) => Some(ImportedCellKind::Literal(CellText::new(text.clone()))),
        BookContent::Formula { trame, excel, .. } => match (trame.as_ref().and_then(runs), excel) {
            (Some(source), _) => Some(ImportedCellKind::Formula(source)),
            (None, Some(excel)) => Some(ImportedCellKind::UnsupportedFormula(excel.clone())),
            (None, None) => trame.as_ref().and_then(|t| {
                Validated::parse(t.as_str().trim_start_matches('=').to_owned())
                    .ok()
                    .map(ImportedCellKind::UnsupportedFormula)
            }),
        },
    }
}

/// Whether every function `expr` calls is a built-in of the engine.
pub(super) fn calls_builtins(expr: &Expr) -> bool {
    match expr {
        Expr::FnCall { name, args } => is_builtin(name) && args.iter().all(calls_builtins),
        Expr::BinOp { lhs, rhs, .. } => calls_builtins(lhs) && calls_builtins(rhs),
        Expr::UnaryOp { operand, .. } => calls_builtins(operand),
        Expr::SheetRef { inner, .. } => calls_builtins(inner),
        _ => true,
    }
}

/// Rewrite each sheet qualifier of `expr` that names no live sheet as `#REF!`:
/// a reference to a deleted sheet (`TRAME-IO-018`).
pub(super) fn break_dangling(expr: Expr, live: &HashSet<Id<Sheet>>) -> Expr {
    let again = |e: Box<Expr>| Box::new(break_dangling(*e, live));
    match expr {
        Expr::SheetRef {
            sheet: crate::logic::formula::types::SheetQualifier::Id(id),
            ..
        } if !live.contains(&id) => Expr::Literal(CellValue::Error(FormulaError::BrokenRef)),
        Expr::BinOp { kind, lhs, rhs } => Expr::BinOp {
            kind,
            lhs: again(lhs),
            rhs: again(rhs),
        },
        Expr::UnaryOp { kind, operand } => Expr::UnaryOp {
            kind,
            operand: again(operand),
        },
        Expr::FnCall { name, args } => Expr::FnCall {
            name,
            args: args.into_iter().map(|a| break_dangling(a, live)).collect(),
        },
        other => other,
    }
}
