//! The two formula dialects: Excel's, as a worksheet part stores it, and
//! Trame's, as a user types it.
//!
//! The two agree on most of the grammar. Both read A1 references,
//! `Sheet!A1` and `'My Sheet'!A1`, and whole lines `A:C` and `2:5`. Both read
//! strings, numbers, booleans, function calls and the operators. They differ in seven places, and the
//! translation holds each one:
//!
//! | Excel | Trame | Translation |
//! |---|---|---|
//! | no leading `=` | a leading `=` | added on import, removed on export |
//! | `$A$1`, an anchored reference | no anchor | dropped on import, reported |
//! | `_xlfn.IFS(`, a function newer than 2007 | `IFS(` | prefix removed on import, added on export |
//! | `#VALUE!` | `#TYPE!` | renamed both ways |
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

pub(crate) use functions::{FUTURE_FUNCTIONS, WORKSHEET_FUNCTIONS};
pub(crate) use reference::reference_parts;
pub use reference::shift;
#[cfg(feature = "codec")]
pub(crate) use reference::{RefPart, parse_cell, parse_col, parse_row};
pub use text::{AmbreFormula, ExcelFormula, Formula, FormulaError};
pub(crate) use tokens::{Kind, Token, tokenize};

/// The tests of the two dialects and their translation.
#[cfg(test)]
mod tests;
