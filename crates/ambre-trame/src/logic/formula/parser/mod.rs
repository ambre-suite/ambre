//! nom-based formula parser (Excel-compatible syntax).
//!
//! Produces an [`Expr`](crate::logic::formula::types::Expr) AST from a raw formula string (without the
//! leading `=`). Uses nom 8.0 with the `Parser::parse` trait method.

/// The entry point of the parser and the size bounds it enforces.
mod entry;
/// The expression grammar, from a function call to the comparison.
mod grammar;
/// The whitespace wrapper and the literal parsers.
mod literals;
/// The cell, range, sheet and name reference parsers.
mod references;
/// The pass that resolves sheet names and defined names in a parsed tree.
mod resolve;

pub use entry::{
    FormulaNesting, MAX_FORMULA_CHARS, MAX_FORMULA_NESTING, MAX_FORMULA_OPERATORS, Operators,
    parse_formula,
};
pub use resolve::resolve_refs;

/// The unit tests of the parser.
#[cfg(test)]
mod tests;
