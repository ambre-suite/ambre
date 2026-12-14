//! The entry point of the parser, and the size bounds it enforces before it
//! reads a formula.

use super::grammar::expr;
use crate::logic::formula::types::{Expr, ParseError};
use ambre_core::Count;
use ambre_core::index::Len;
use nom::Parser;

/// The longest formula the parser reads, in characters: Excel's own limit.
pub const MAX_FORMULA_CHARS: Len<ambre_core::Char> = Len::<ambre_core::Char>::new(8_192);

/// The deepest parenthesis or call nesting it reads: Excel's own limit.
pub const MAX_FORMULA_NESTING: Count<FormulaNesting> = Count::<FormulaNesting>::new(64);

/// The most operators it reads. Each one can add a level to the tree, and the
/// parser, the compiler and the drop all walk the tree by recursion. A release
/// build overflows a 1 MiB stack past about 256 nested levels and 2 048
/// operators, so both bounds keep a margin of four.
pub const MAX_FORMULA_OPERATORS: Count<Operators> = Count::<Operators>::new(512);

/// How deep the parentheses and calls of a formula nest.
pub enum FormulaNesting {}

impl ambre_core::NarrowCount for FormulaNesting {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("FormulaNesting");
}

/// How many operators a formula holds.
pub enum Operators {}

impl ambre_core::NarrowCount for Operators {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("OperatorCount");
}

/// Refuse, before any recursion, a formula that could nest deeper than the
/// stack holds (`TRAME-013`). One linear scan; text between double quotes is
/// skipped, and a quoted sheet name is counted, which can only over-estimate.
///
/// A stored reference between braces counts as no character: it renders as a
/// few-character `A1`, and the limit is on what the user typed. Nothing between
/// braces nests or adds an operator.
fn within_bounds(input: &str) -> Result<(), ParseError> {
    let (mut depth, mut deepest, mut operators) = (0_usize, 0_usize, 0_usize);
    let (mut quoted, mut braced, mut chars) = (false, false, 0_usize);
    for c in input.chars() {
        if !braced {
            chars += 1;
        }
        match c {
            '"' if !braced => quoted = !quoted,
            _ if quoted => {}
            '{' => braced = true,
            '}' => braced = false,
            _ if braced => {}
            '(' => {
                depth += 1;
                deepest = deepest.max(depth);
            }
            ')' => depth = depth.saturating_sub(1),
            '+' | '-' | '*' | '/' | '^' | '&' | '=' | '<' | '>' => operators += 1,
            _ => {}
        }
    }
    if Len::<ambre_core::Char>::of(chars) > MAX_FORMULA_CHARS {
        return Err(ParseError::TooLong);
    }
    if Count::<FormulaNesting>::of(deepest) > MAX_FORMULA_NESTING {
        return Err(ParseError::TooDeep);
    }
    if Count::<Operators>::of(operators) > MAX_FORMULA_OPERATORS {
        return Err(ParseError::TooManyOperators);
    }
    Ok(())
}

/// Parse a formula string (without the leading `=`) into an [`Expr`] AST.
///
/// # Errors
///
/// A message for an empty formula, and one for trailing input the grammar does
/// not take. A parse failure names the text it stopped near.
pub fn parse_formula(input: &str) -> Result<Expr, ParseError> {
    if input.trim().is_empty() {
        return Err(ParseError::Empty);
    }
    within_bounds(input)?;
    match expr.parse(input.trim()) {
        Ok(("", ast)) => Ok(ast),
        Ok((rest, _)) => Err(ParseError::TrailingInput(rest.to_owned())),
        Err(nom::Err::Error(e)) | Err(nom::Err::Failure(e)) => {
            // Point at the unparsed remainder. Slice by `chars()` so a
            // multi-byte codepoint at the failure site cannot split a UTF-8
            // boundary (a byte-range slice here panics on non-ASCII input).
            Err(ParseError::Near(e.input.chars().take(12).collect()))
        }
        Err(nom::Err::Incomplete(_)) => Err(ParseError::Incomplete),
    }
}
