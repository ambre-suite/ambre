//! Built-in spreadsheet functions.
//!
//! Each function receives a slice of already-evaluated [`CellValue`] arguments
//! and returns a single result. Functions that expect numeric arguments flatten
//! `Range` values transparently (so `SUM(A1:A10)` works with the range as a
//! single argument containing 10 values).

use ambre_bus::{Col, Row};

use super::types::{CellValue, FormulaError, finite_number, nearly_equal};
use crate::message::{DateParts, DayOfMonth};
use ambre_core::Year;
use ambre_core::{Day, Instant, Months, SheetDateTime, SheetDay, TimeSpan};

// The ~120 builtins are split across sibling modules. All are re-globbed for
// transparent cross-reference.
/// The argument helpers, and the math, logical and basic text built-ins.
mod builtins_a;
/// The text, conditional aggregate, lookup and date built-ins.
mod builtins_b;
/// The statistical, financial, information, lookup and time built-ins.
mod builtins_c;
/// The dispatch of a call by name, and the context it reads.
mod dispatch;
/// The value types and the fold helper several built-ins share.
mod shared;

/// The exact total `SUM` takes, for the status band (`TRAME-FEAT-029`).
pub(crate) use builtins_a::exact_sum;
use builtins_a::*;
use builtins_b::*;
use builtins_c::*;
pub use dispatch::{FnCtx, call_builtin, is_builtin};
use shared::{Criterion, NanDefault};
pub(crate) use shared::{Rank, Rounding};

/// The unit tests of the built-in functions.
#[cfg(test)]
mod tests;
