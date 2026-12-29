//! The two formula dialects: Excel's, as a worksheet part stores it, and
//! Trame's, as a user types it.
//!
//! The two agree on most of the grammar. Both read A1 references,
//! `Sheet!A1` and `'My Sheet'!A1`, whole lines `A:C` and `2:5`, and the `$`
//! anchors of each. Both read strings, numbers, booleans, function calls and
//! the operators. They differ in five places, and the translation holds each
//! one:
//!
//! | Excel | Trame | Translation |
//! |---|---|---|
//! | no leading `=` | a leading `=` | added on import, removed on export |
//! | `_xlfn.IFS(`, a function newer than 2007 | `IFS(` | prefix removed on import, added on export |
//! | `#NULL!`, `#NAME?`, `#SPILL!`, `#CALC!`, `#GETTING_DATA` | none | the formula stays Excel's |
//! | `{1,2}`, `Table[Col]`, `[1]Sheet!A1`, `Sheet1:Sheet3!A1`, `A1 B1`, `(A1,B1)`, `10%`, `A1#`, `@A1` | none | the formula stays Excel's |
//! | a shared formula, stored once for a block | one formula per cell | expanded on import, each copy shifted |
//!
//! A formula that stays Excel's keeps its text byte for byte, and the export
//! writes it back unchanged.

/// The translation between the two dialects.
mod dialect;
/// The function names and the error values of the dialects.
mod functions;
/// The references of a formula and their shift.
mod reference;
/// The text of a formula, its bound and its error.
mod text;
/// The tokens of a formula.
mod tokens;
/// The references of a formula a person is typing.
mod typed;

pub(crate) use functions::{FUTURE_FUNCTIONS, WORKSHEET_FUNCTIONS};
pub(crate) use reference::reference_parts;
#[cfg(feature = "codec")]
pub(crate) use reference::{RefPart, parse_cell, parse_col, parse_row};
pub use reference::{cycle_anchors, shift};
pub use text::{AmbreFormula, ExcelFormula, Formula, FormulaError};
pub(crate) use tokens::{Kind, Token, tokenize, tokenize_start};
pub use typed::{Argument, TypedRef, open_call, reference_place, typed_references};

/// The tests of the two dialects and their translation.
#[cfg(test)]
mod tests;
