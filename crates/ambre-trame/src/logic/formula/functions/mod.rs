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
use ambre_core::{Instant, Months, SheetDateTime, SheetDay, TimeSpan};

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
/// The sum of a set of numbers, rounded once.
mod exact_sum;
/// The value types and the fold helper several built-ins share.
mod shared;

use builtins_a::{
    abs, and, arg, average, ceil_floor, concat_fn, count, counta, countblank, first_num,
    flatten_all, flatten_numeric, flatten_total, if_fn, int_fn, is_blank, is_number, is_truthy,
    left, len, lower, max, median, mid, min, mod_fn, not, one, or, power, product, rest_from,
    right, round, round_to, sqrt, subtotal, sum, sumproduct, trim, upper, xor,
};
use builtins_b::{
    averageif, averageifs, compare_cells, countif, countifs, date, day, find_fn, iferror, index,
    keys_ascending, log_checked, log_fn, match_fn, month, proper, push_display, rept, sign,
    substitute, sumif, sumifs, sumsq, text, unary_math, value_fn, vlookup, year,
};
/// The exact total `SUM` takes, for the status band (`TRAME-FEAT-029`).
pub(crate) use exact_sum::{ExactSum, exact_sum};
// A list from a range reads its values, and matches a value, as a lookup does.
pub(crate) use builtins_b::{range_cells, values_equal_ci};
use builtins_c::{
    TimePart, char_fn, choose, code_fn, edate, eomonth, exact, fv, hlookup, ifna, ifs, irr,
    is_error, is_even, is_na, is_odd, is_text, large_small, mode, nper, npv, pmt, pv, range_dims,
    rank, rate, replace_fn, row_col, search_fn, stdev, switch_fn, textjoin, time_fn, time_part,
    variance, weekday,
};
pub use dispatch::{FnCtx, call_builtin, is_builtin};
use shared::{Criterion, NanDefault};
pub(crate) use shared::{Rank, Rounding};

/// The unit tests of the built-in functions.
#[cfg(test)]
mod tests;
